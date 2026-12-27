//! The mind against a scripted model: what it reads, what it asks the model, how the answer goes
//! out, what it decides, and both doors.
use super::*;
use crate::model::{End, Scripted, Turn};
use pai_msgs::{Actor, Effect, RobotOutcome, Went};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A lamp whose world view and memory are given.
struct Given {
    world: Option<Value>,
    recalled: Vec<String>,
    recall_wait: Duration,
}

impl Senses for Given {
    fn world(&self) -> Option<Value> {
        self.world.clone()
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        std::thread::sleep(self.recall_wait);
        self.recalled.clone()
    }
}

/// Two people, each with a different list.
struct Learned(Vec<Value>);

const BEN: &str = "p-1234567890abcdef";

impl Senses for Learned {
    fn world(&self) -> Option<Value> {
        let mut world = standing();
        world["people"] = json!(self.0);
        Some(world)
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn learned(&self, person: &str) -> Vec<String> {
        let note = match person {
            ANA => "Prefers tea.",
            BEN => "Prefers coffee.",
            _ => panic!("asked about an unknown person"),
        };
        vec![note.to_owned()]
    }
    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        vec![impulse(
            "hello",
            "welcome-back",
            pai_msgs::ImpulseKind::Moment,
            true,
        )]
    }
}

fn learned_desk(people: Vec<Value>) -> (Arc<Mind>, Arc<Scripted>) {
    let model = Scripted::new((0..4).map(|_| Turn::says(&["Hello."])).collect());
    let mind = Mind::new(
        model.clone(),
        Arc::new(Learned(people)),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
    );
    (mind, model)
}

fn check_learned(system: &str, person: Option<&str>) {
    assert!(
        !system.contains("What you learned in this room"),
        "{system}"
    );
    assert_eq!(
        system.contains("this list is newer"),
        person.is_some(),
        "{system}"
    );
    assert_eq!(
        system.contains("from their own words"),
        person.is_some(),
        "{system}"
    );
    assert_eq!(
        system.contains("- Prefers tea."),
        person == Some(ANA),
        "{system}"
    );
    assert_eq!(
        system.contains("- Prefers coffee."),
        person == Some(BEN),
        "{system}"
    );
    assert!(!system.contains(ANA) && !system.contains(BEN), "{system}");
}

#[tokio::test]
async fn learned_lists_follow_the_speaking_face_on_each_line() {
    let (mind, model) = learned_desk(vec![
        json!({"track":"a", "person":ANA, "face":{"n":1,"ids":["a"]}}),
        json!({"track":"b", "person":BEN, "face":{"n":2,"ids":["b"]}}),
        json!({"track":"c", "face":{"n":3,"ids":["c"]}}),
    ]);
    for (id, face, person) in [
        ("first", Some("a"), Some(ANA)),
        ("second", Some("b"), Some(BEN)),
        ("third", Some("c"), None),
        ("fourth", None, None),
    ] {
        let mut question = line(id, "What do I drink?");
        question.face = face.map(str::to_owned);
        hear(&mind, question).await;
        check_learned(&model.asked().last().unwrap().system, person);
    }
    assert_eq!(model.asked().len(), 4);
    assert_eq!(learned_note(&[]), "");
    assert!(bus_door::learned_lines(&json!({"text": ""})).is_empty());
}

/// Only the lamp's own remark may go by the sole known person in view. A reply to an
/// unidentified voice beside them is still a reply to that voice.
#[tokio::test]
async fn learned_lists_for_a_remark_and_a_reply_have_different_addressees() {
    let (mind, model) = learned_desk(vec![
        json!({"track":"a", "person":ANA, "face":{"n":1,"ids":["a"]}}),
    ]);
    mind.moment(moment_ask(&["hello"], 2_000), |_| {}).await;
    let mut talk: pai_msgs::MindTalk =
        serde_json::from_value(json!({"id": "s-7-1", "what": "ask about the mug"})).unwrap();
    let by = || std::time::Instant::now() + Duration::from_secs(3);
    mind.talk_by(mind.talk_of(&talk), by(), |_| {}).await;
    talk.id = "s-7-2".into();
    talk.answers = Some("unseen".into());
    mind.talk_by(mind.talk_of(&talk), by(), |_| {}).await;
    hear(&mind, line("no-face", "Hi")).await;
    let asks = model.asked();
    assert_eq!(asks.len(), 4);
    for (ask, person) in asks.iter().zip([Some(ANA), Some(ANA), None, None]) {
        check_learned(&ask.system, person);
    }
}

/// A missing page leaves nothing. An unknown speaker makes no request between the two known ones.
#[tokio::test]
async fn learned_lists_are_read_by_speaker_over_the_bus() {
    use pai_bus::service::{Caller, Server};
    use pai_msgs::memory_page::{Page, SERVICE, TYPE};
    let root = tempfile::Builder::new()
        .prefix("ml")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mind = Mind::new(
        Scripted::new(Vec::new()),
        Arc::new(bus_door::BusSenses::new(bus.clone())),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
    );
    let caller = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some("pai-test.service".into()),
    };
    let callers = [pai_bus::Writer::new("pai-test.service", "root")];
    let mut memory =
        Server::bind_private_for_test(&bus, SERVICE, TYPE, "memory", &callers, caller).unwrap();
    let served = std::thread::spawn(move || {
        for who in [ANA, BEN] {
            let request = memory.recv(Duration::from_secs(3)).unwrap().unwrap();
            assert_eq!(
                Page::asked(&request.body),
                Some(Page::LearnedOf(who.into()))
            );
            let answer = if who == ANA {
                Ok(json!({"page":"learned","text":"- Prefers tea."}))
            } else {
                Err("none".to_owned())
            };
            memory.reply(request, answer).unwrap();
        }
    });
    for person in [Some(ANA), None, Some(BEN)] {
        let note = mind.learned(person.map(str::to_owned)).await;
        check_learned(&note, person.filter(|id| *id == ANA));
    }
    served.join().unwrap();
}

/// Senses whose world view changes as it is read: each read takes the next, and the last stays.
struct Changing(Mutex<Vec<Value>>);

impl Senses for Changing {
    fn world(&self) -> Option<Value> {
        let mut worlds = self.0.lock().unwrap();
        if worlds.len() > 1 {
            Some(worlds.remove(0))
        } else {
            worlds.first().cloned()
        }
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Default)]
struct Kept(Mutex<Vec<Decision>>);

impl Decisions for Kept {
    fn publish(&self, decision: &Decision) {
        // As the bus takes it: one its own check refuses is lost whole (a skill's start, 25 Dec).
        let told = crate::bus_door::contract(decision)
            .and_then(|told| told.check().map_err(|why| why.to_string()));
        assert!(told.is_ok(), "{told:?}: {decision:?}");
        self.0.lock().unwrap().push(decision.clone());
    }
}

impl Kept {
    fn all(&self) -> Vec<Decision> {
        self.0.lock().unwrap().clone()
    }
}

/// How a played actor's asks end: this long after the ask, as `went`, with `why`.
type Ending = (Duration, Went, Option<&'static str>);

/// The parts the action layer has an act done by, as the played actors are scripted.
const BODY_MOVE: acts::Service = part("body/move");
const SKILLS_RUN: acts::Service = part("skills/run");
const ACT_CALL: acts::Service = part("act/call");

const fn part(name: &'static str) -> acts::Service {
    acts::Service {
        name,
        stem: "",
        private: true,
    }
}

/// An act as the mind asks it of the action layer for the line `line`.
fn act_asked(id: &str, line: &str, kind: &str, what: &str, args: Value) -> Value {
    let mut asked = json!({"id": id, "at_us": 1_000_000, "cause": line, "asked_by": line,
        "from": "talk", "action": {"kind": kind, "what": what}});
    if args != json!({}) {
        asked["action"]["args"] = args;
    }
    asked
}

/// The lamp's actors, played: each ask kept, each answered as scripted by service.
#[derive(Default)]
struct Stage {
    replies: Mutex<HashMap<&'static str, Result<Value, String>>>,
    asked: Mutex<Vec<(&'static str, String, Value)>>,
    settings: Vec<Value>,
    /// `pai-skills`' `tools.json`.
    skills: Value,
    /// The running apps, played.
    apps: Option<app_tools::tests::Played>,
    /// What the voice was asked to say, by call id.
    said: Mutex<Vec<(String, String)>>,
    /// Each say's cause, in the order asked.
    said_causes: Mutex<Vec<String>>,
    said_answers: Mutex<Vec<Option<String>>>,
    said_marks: Mutex<Vec<Vec<pai_msgs::WordMark>>>,
    /// Each move or light asked of `pai-act`.
    requests: Mutex<Vec<pai_msgs::ActRequest>>,
    /// Every act waits behind this one.
    behind: Option<&'static str>,
    /// The voice refuses, with this code.
    voice_refuses: Option<&'static str>,
    /// The voice takes this long to take words.
    voice_takes: Duration,
    /// The goals stopped as taken too late.
    unsaid: Mutex<Vec<String>>,
    /// The voice takes words past the ask's own deadline (one that broke its rule).
    voice_late: bool,
    /// How each service's asks end on `act/progress`: this long after the ask, so.
    ends: Mutex<HashMap<&'static str, Ending>>,
    /// Each act taken is told to have begun, as a light for a while is while it shines.
    begins: bool,
    /// What an act of [`Self::ending`] that was done changed.
    effect: Option<Effect>,
    /// The outcomes told so far, as the mind's reader keeps them.
    outcomes: Arc<outcomes::Kept>,
    /// Each line journalled in memory, as its body.
    journalled: Mutex<Vec<Value>>,
    /// The old monitor kept something, and whether it can be removed.
    monitored: Option<bool>,
    /// How each say ends on `act/progress`, as soon as it is taken: never by default.
    says_end: Option<Went>,
    /// How much of a talk was heard, as its end tells it.
    heard: Option<u32>,
    /// A talk's first part goes on until it is taken back, `heard` so far.
    first_is_long: bool,
    /// A person cuts it just as it is taken back.
    cut_by_them: bool,
    /// Each piece of a talk the voice took, or refused as `cut`, with the line it answers.
    pieces: Mutex<Vec<(pai_msgs::TalkPiece, Option<String>)>>,
}

impl Stage {
    /// Ends the say `ask` as `says_end`.
    fn say_ends(&self, ask: &str, cause: &str) {
        let Some(went) = self.says_end else { return };
        self.outcomes.keep(RobotOutcome {
            ask: ask.to_owned(),
            cause: Some(cause.to_owned()),
            who: Actor::Voice,
            what: "say".into(),
            outcome: went,
            effect: None,
            changes: Vec::new(),
            why: None,
            by: None,
            by_ask: None,
            from: None,
            at_us: 1,
            took_ms: 1,
            undone: Vec::new(),
            heard: self.heard,
        });
    }
    fn none() -> Arc<Self> {
        Arc::new(Self::default())
    }
    fn answering(self, service: acts::Service, reply: Result<Value, String>) -> Self {
        self.replies.lock().unwrap().insert(service.name, reply);
        self
    }
    fn asked(&self) -> Vec<(&'static str, String, Value)> {
        self.asked.lock().unwrap().clone()
    }
    /// Each ask `service` takes ends `after` it, as `went` (with `why`).
    fn ending(
        self,
        service: acts::Service,
        after: Duration,
        went: Went,
        why: Option<&'static str>,
    ) -> Self {
        self.ends
            .lock()
            .unwrap()
            .insert(service.name, (after, went, why));
        self
    }
    fn having_changed(self, effect: Option<Effect>) -> Self {
        Self { effect, ..self }
    }
}

impl acts::Actors for Stage {
    fn ask(&self, service: acts::Service, call_id: &str, body: &Value) -> Result<Value, String> {
        // Asked before each skill: seen only by a test that says what it needs.
        let there = self.replies.lock().unwrap().contains_key(service.name);
        if service == acts::SKILL_YES && !there {
            return Err("not_there".into());
        }
        self.asked
            .lock()
            .unwrap()
            .push((service.name, call_id.to_owned(), body.clone()));
        if let Some(&(after, went, why)) = self.ends.lock().unwrap().get(service.name) {
            let (outcomes, ask) = (Arc::clone(&self.outcomes), call_id.to_owned());
            let effect = self.effect;
            std::thread::spawn(move || {
                std::thread::sleep(after);
                outcomes.keep(RobotOutcome {
                    ask,
                    cause: None,
                    who: Actor::Body,
                    what: "act".into(),
                    outcome: went,
                    effect,
                    changes: Vec::new(),
                    why: why.map(Into::into),
                    by: None,
                    by_ask: None,
                    from: None,
                    at_us: 1,
                    took_ms: after.as_millis() as u64,
                    undone: Vec::new(),
                    heard: None,
                });
            });
        }
        self.replies
            .lock()
            .unwrap()
            .get(service.name)
            .cloned()
            .unwrap_or_else(|| Err("not_there".into()))
    }
    fn has_monitored(&self) -> bool {
        self.monitored.is_some()
    }
    fn forget_monitored(&self) -> std::io::Result<bool> {
        match self.monitored {
            Some(false) => Err(std::io::ErrorKind::PermissionDenied.into()),
            there => Ok(there.is_some()),
        }
    }
    fn set_up(&self, change: &Value) -> Result<(), String> {
        let service = acts::Service {
            name: "set_up",
            stem: "",
            private: true,
        };
        self.ask(service, "", change).map(drop)
    }
    fn act(&self, request: &pai_msgs::ActRequest) -> Result<pai_msgs::ActAskReply, String> {
        request.check().unwrap();
        let part = match request.action.kind {
            pai_msgs::ActionKind::Act | pai_msgs::ActionKind::Body => BODY_MOVE,
            pai_msgs::ActionKind::Skill => SKILLS_RUN,
            pai_msgs::ActionKind::Call => ACT_CALL,
            other => panic!("the talker asks for no {other:?}"),
        };
        let mut asked = json!(request);
        asked["at_us"] = json!(1_000_000);
        let reply = self.ask(part, &request.id, &asked)?;
        // As the action layer passes its part's answer on.
        let taken = reply["accepted"] == true || reply["ok"] == true;
        if taken && self.begins {
            let (ask, sort) = ((&*request.id, None), pai_msgs::ActSort::Light);
            let what = "light.green".to_owned();
            (self.outcomes).goes(pai_msgs::ActProgress::started(ask, sort, what, 5, 0));
        }
        let error = (reply.get("error")).map(|error| json!({"error": error}));
        let turn = match self.behind {
            _ if !taken => "refused",
            Some(_) => "waits",
            None => "given",
        };
        Ok(pai_msgs::ActAskReply {
            turn: turn.into(),
            behind: self.behind.map(str::to_owned),
            why: (!taken).then(|| reply["why"].as_str().unwrap_or("refused").to_owned()),
            next: reply["next"].as_str().map(str::to_owned),
            result: reply.get("result").cloned().or(error),
        })
    }
    fn settings(&self) -> Vec<Value> {
        self.settings.clone()
    }
    fn skills(&self) -> Value {
        self.skills.clone()
    }
    fn say(
        &self,
        call_id: &str,
        cause: &str,
        text: &str,
        marks: &[pai_msgs::WordMark],
        to: acts::SaidFor,
        within: Duration,
    ) -> Result<String, String> {
        // An ask past its own deadline is never started by the voice: nothing said.
        if self.voice_takes > within && !self.voice_late {
            std::thread::sleep(within);
            return Err("no_answer".to_owned());
        }
        std::thread::sleep(self.voice_takes);
        if let Some(why) = self.voice_refuses {
            return Err(why.to_owned());
        }
        self.said
            .lock()
            .unwrap()
            .push((call_id.to_owned(), text.to_owned()));
        self.said_causes.lock().unwrap().push(cause.to_owned());
        self.said_marks.lock().unwrap().push(marks.to_vec());
        let answers = to.line().map(str::to_owned);
        self.said_answers.lock().unwrap().push(answers);
        self.say_ends(call_id, cause);
        Ok(format!("goal-{call_id}"))
    }
    /// A talk's words are kept in `said` as one say, by its first piece's ask. One that ends well does
    /// so with its last piece; any other with its first, and more of it is refused.
    fn say_piece(
        &self,
        call_id: &str,
        cause: &str,
        piece: &pai_msgs::TalkPiece,
        answers: &str,
    ) -> Result<(), String> {
        piece.check().unwrap();
        std::thread::sleep(self.voice_takes);
        if let Some(why) = self.voice_refuses {
            return Err(why.to_owned());
        }
        let answers = Some(answers.to_owned());
        let well = self.says_end.is_none_or(|went| went == Went::Did);
        self.pieces
            .lock()
            .unwrap()
            .push((piece.clone(), answers.clone()));
        if piece.n > 1 && !well {
            return Err("cut".to_owned());
        }
        let first = format!("{}-s1", piece.talk);
        // pai-speak finishes even a silent answer (silence_as_an_answer_is_held_by_nothing).
        if piece.has_nothing() {
            self.say_ends(&first, cause);
            return Ok(());
        }
        if piece.n == 1 {
            assert_eq!(call_id, first);
            self.said
                .lock()
                .unwrap()
                .push((first.clone(), String::new()));
            self.said_causes.lock().unwrap().push(cause.to_owned());
            self.said_answers.lock().unwrap().push(answers);
        }
        for (ask, text) in self.said.lock().unwrap().iter_mut() {
            if *ask == first {
                text.push_str(&piece.text);
            }
        }
        if self.first_is_long && !piece.talk.contains("-p") {
            return Ok(());
        }
        if if well {
            piece.ended.is_some()
        } else {
            piece.n == 1
        } {
            self.say_ends(&first, cause);
        }
        Ok(())
    }
    fn request(&self, request: &pai_msgs::ActRequest) {
        request.check().unwrap();
        self.requests.lock().unwrap().push(request.clone());
    }
    fn take_back(&self, call_id: &str) {
        self.unsaid.lock().unwrap().push(format!("goal-{call_id}"));
        if self.first_is_long {
            self.outcomes.keep(RobotOutcome {
                ask: call_id.to_owned(),
                cause: None,
                who: Actor::Voice,
                what: "say".into(),
                outcome: Went::Cut,
                effect: None,
                changes: Vec::new(),
                why: Some("asker_stopped".into()),
                by: self.cut_by_them.then(|| "person".into()),
                by_ask: None,
                from: None,
                at_us: 1,
                took_ms: 1,
                undone: Vec::new(),
                heard: self.heard,
            });
        }
    }
    fn unsay(&self, _call_id: &str, goal: &str) {
        self.unsaid.lock().unwrap().push(goal.to_owned());
    }
    fn journal(&self, _call_id: &str, body: &Value) -> Result<Value, String> {
        let mut journalled = self.journalled.lock().unwrap();
        journalled.push(body.clone());
        Ok(json!({"ok": true, "id": journalled.len()}))
    }
    fn outcome(&self, ask: &str, until: std::time::Instant) -> Option<RobotOutcome> {
        self.outcomes.wait(ask, until)
    }
    fn has_begun(&self, ask: &str) -> bool {
        self.outcomes.has_begun(ask)
    }
    fn named(&self, ask: &str) -> Option<String> {
        self.outcomes.named(ask)
    }
    fn apps(&self) -> Option<&dyn app_tools::Apps> {
        self.apps.as_ref().map(|apps| apps as &dyn app_tools::Apps)
    }
    fn cut(&self, decisions: &[String]) -> Option<String> {
        self.outcomes.cut_of(decisions)
    }
    fn clock(&self) -> (u64, String) {
        (1_000_000, "boot-1".into())
    }
}

fn standing() -> Value {
    json!({"self": {"posture": {"stand": "standing", "share": 100}}, "conversation_open": true})
}

fn lamp(turns: Vec<Turn>) -> (Arc<Mind>, Arc<Scripted>, Arc<Kept>) {
    let model = Scripted::new(turns);
    let kept = Arc::new(Kept::default());
    let senses = Given {
        world: Some(standing()),
        recalled: vec!["kept: takes coffee black".to_owned()],
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::new(model.clone(), Arc::new(senses), kept.clone(), Stage::none());
    (mind, model, kept)
}

/// A world the test sets, and when something was last forgotten.
#[derive(Default)]
struct Seen(Mutex<Value>, AtomicU64);

impl Senses for Seen {
    fn world(&self) -> Option<Value> {
        Some(self.0.lock().unwrap().clone())
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn forgot_us(&self) -> u64 {
        self.1.load(Ordering::SeqCst)
    }
}

/// A line of a visitor's that comes in once somebody known sits where they sat, and is taken for
/// them by the time (`people[].ids`), is nobody's.
#[tokio::test]
async fn a_visitors_last_line_is_not_theirs_who_is_taken_for_them() {
    let model = Scripted::new(vec![Turn::says(&["I see."])]);
    let (stage, senses) = (Stage::none(), Arc::new(Seen::default()));
    *senses.0.lock().unwrap() = json!({"people": [{"track": "f1", "ids": ["f1", "f3"],
        "person": "p-00000000000000aa", "face": {"n": 2, "ids": ["f3"]}}]});
    let mind = Mind::new(model, senses, Arc::new(Kept::default()), stage.clone());
    let theirs = Line {
        face: Some("f1".into()),
        ..line("l-1", "I keep bees")
    };
    hear(&mind, theirs).await;
    let written = journalled(&stage, 1).await;
    assert_eq!(written[0]["speaker"], Value::Null);
    assert!(mind.unnamed.lock().unwrap().is_empty());
}

/// Two lines are one person's by the very face, or by the name of one who went and came back. Never
/// because somebody sat down where another had just left, whom `people[].ids` take for them, nor
/// because the eyes began again and gave an id anew.
#[test]
fn who_said_an_earlier_line_is_told_by_the_very_face_or_the_name() {
    const ANA: &str = "p-00000000000000aa";
    let one = |ids: &[&str], n: u64, own: &str, person: Option<&str>| json!({"track": ids[0], "ids": ids, "person": person, "face": {"n": n, "ids": [own]}});
    let world = |people: &[Value]| json!({"people": people});
    let ben = one(&["f1"], 1, "f1", None);
    // (the world as the earlier line came and its face; now, and the face; one person's)
    for (then, theirs, now, face, same) in [
        // Ana sits down where Ben just left, whom nobody knows; or has his id after a new start.
        (
            ben.clone(),
            "f1",
            vec![one(&["f1", "f3"], 2, "f3", Some(ANA))],
            "f3",
            None,
        ),
        (
            ben.clone(),
            "f1",
            vec![one(&["f1"], 2, "f1", Some(ANA))],
            "f1",
            None,
        ),
        // Both there.
        (
            ben.clone(),
            "f1",
            vec![ben.clone(), one(&["f2"], 2, "f2", None)],
            "f2",
            Some(false),
        ),
        // Ana went and came back; and another whom the eyes know came in her place.
        (
            one(&["f1"], 1, "f1", Some(ANA)),
            "f1",
            vec![one(&["f5"], 5, "f5", Some(ANA))],
            "f5",
            Some(true),
        ),
        (
            one(&["f1"], 1, "f1", Some(ANA)),
            "f1",
            vec![one(&["f1", "f5"], 5, "f5", Some("p-00000000000000bb"))],
            "f5",
            Some(false),
        ),
        // The same face, known only now.
        (
            ben.clone(),
            "f1",
            vec![one(&["f1"], 1, "f1", Some(ANA))],
            "f1",
            Some(true),
        ),
    ] {
        let earlier = Sayer::seen(Some(theirs), Some(&world(&[then])));
        let now = world(&now);
        let speaks = Sayer::seen(Some(face), Some(&now));
        assert_eq!(earlier.is(&speaks, Some(&now)), same, "{theirs} {now}");
    }
    // Ben's last line, answered once Ana is taken for him: not somebody whose face it knows.
    let now = world(&[one(&["f1", "f3"], 2, "f3", Some(ANA))]);
    assert_eq!(
        who_note("l-1", Some("f1"), None, Some(&now)),
        "\n\nYou saw who said this line."
    );
}

/// Contract 0.239: once the eyes know a face, the lines it said before are told to memory as that
/// person's, once, before their next is written. Another face's lines aren't, nor those of a face
/// the eyes no longer hold, nor any from before a forget.
#[tokio::test]
async fn what_somebody_said_before_their_face_was_known_becomes_theirs() {
    const ANA: &str = "p-00000000000000aa";
    let model = Scripted::new((0..6).map(|_| Turn::says(&["I see."])).collect());
    let (stage, senses) = (Stage::none(), Arc::new(Seen::default()));
    let mind = Mind::new(
        model,
        senses.clone(),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let sees = |people: Value| *senses.0.lock().unwrap() = json!({"people": people});
    let says = async |id: &str, face: &str, writes: usize| {
        let line = Line {
            face: Some(face.into()),
            ..line(id, "I keep bees")
        };
        hear(&mind, line).await;
        journalled(&stage, writes).await
    };
    let there = |ids: &[&str], n: u64, person: Option<&str>| json!({"track": ids[0], "ids": ids, "face": {"n": n, "ids": ids}, "person": person});
    sees(json!([
        there(&["f1"], 1, None),
        there(&["f2"], 2, None),
        there(&["gone"], 3, None)
    ]));
    says("l-1", "f1", 1).await;
    says("l-2", "f2", 2).await;
    says("l-3", "gone", 3).await;
    // Known now, under a new id of the same face.
    let known = json!([there(&["f1", "f3"], 1, Some(ANA)), there(&["f2"], 2, None)]);
    sees(known);
    let written = says("l-4", "f3", 5).await;
    assert!(
        written[..3]
            .iter()
            .all(|line| line.get("speaker").is_none())
    );
    let first = json!([[1, written[0]["at_unix_ms"]]]);
    assert_eq!(
        written[3],
        json!({"op": "whose", "speaker": ANA, "lines": first})
    );
    assert_eq!(
        (&written[4]["op"], &written[4]["speaker"]),
        (&json!("append"), &json!(ANA))
    );
    // Told once; and after a forget nothing from before it is told.
    senses.1.store(clock::now_us(), Ordering::SeqCst);
    sees(json!([there(&["f2"], 2, Some("p-00000000000000bb"))]));
    let written = says("l-5", "f2", 6).await;
    assert_eq!(written.len(), 6);
    assert_eq!(written[5]["op"], "append");
}

/// Reviewer 4's two cases of 26 Dec: Ben, whom nobody knows, says something and leaves. Ana sits
/// down there within the minute and is taken for him, or the eyes begin again and give her his id.
/// Nothing of his is hers, also when she comes while he is answered.
#[tokio::test]
async fn nothing_a_visitor_said_becomes_theirs_who_sits_down_after_them() {
    const ANA: &str = "p-00000000000000aa";
    for (ids, own) in [(["f1", "f3"], "f3"), (["f0", "f1"], "f1")] {
        let model = Scripted::new((0..3).map(|_| Turn::says(&["I see."])).collect());
        let (stage, senses) = (Stage::none(), Arc::new(Seen::default()));
        let mind = Mind::new(
            model,
            senses.clone(),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let ben = json!({"people": [{"track": "f1", "ids": ["f1"],
            "face": {"n": 1, "ids": ["f1"]}}]});
        let ana = json!({"people": [{"track": "f1", "ids": ids, "person": ANA,
            "face": {"n": 2, "ids": [own]}}]});
        *senses.0.lock().unwrap() = ben.clone();
        let bens = Line {
            face: Some("f1".into()),
            ..line("l-1", "I keep bees")
        };
        hear(&mind, bens.clone()).await;
        journalled(&stage, 1).await;
        *senses.0.lock().unwrap() = ana;
        // He was answered only once she was there.
        let his = by_speaker(&bens, Some(&ben));
        mind.journal(&bens, his, "I see.");
        journalled(&stage, 2).await;
        let anas = Line {
            face: Some(own.into()),
            ..line("l-2", "I keep bees")
        };
        hear(&mind, anas).await;
        let written = journalled(&stage, 3).await;
        let whose: Vec<_> = (written.iter())
            .map(|line| (line["op"].as_str().unwrap(), line["speaker"].as_str()))
            .collect();
        assert_eq!(
            whose,
            [("append", None), ("append", None), ("append", Some(ANA))],
            "{own}"
        );
        assert_eq!(mind.unnamed.lock().unwrap().len(), 2);
        // Once that stay is over nothing of it waits any more.
        let gone = json!({"here": {"someone": false, "since_us": 9}, "people": []});
        *senses.0.lock().unwrap() = gone;
        hear(&mind, line("l-3", "hello")).await;
        journalled(&stage, 4).await;
        assert!(mind.unnamed.lock().unwrap().is_empty());
    }
}

/// What was journalled, once it is `most` long.
async fn journalled(stage: &Stage, most: usize) -> Vec<Value> {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while stage.journalled.lock().unwrap().len() < most {
        assert!(std::time::Instant::now() < deadline, "never journalled");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    stage.journalled.lock().unwrap().clone()
}

/// Each line with words is journalled in memory with what was said to it, once its answer ends
/// (the PM's 21:18 item 3 on #12464: what Sam tells the lamp is recalled later by its words); a
/// line with no words is not.
#[tokio::test]
async fn a_line_is_journalled_with_what_was_said_to_it() {
    let model = Scripted::new(vec![Turn::says(&["What a lovely", " name for a dog."])]);
    let stage = Stage::none();
    let senses = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::new(
        model,
        Arc::new(senses),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let (decision, _) = hear(&mind, line("l-7", " My dog is called Biscuit. ")).await;
    assert!(decision.said);
    let (_, _) = hear(&mind, line("l-8", "  ")).await;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while stage.journalled.lock().unwrap().is_empty() {
        assert!(std::time::Instant::now() < deadline, "never journalled");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let journalled = stage.journalled.lock().unwrap().clone();
    assert_eq!(journalled.len(), 1, "{journalled:?}");
    let body = &journalled[0];
    assert_eq!(body["op"], "append");
    assert_eq!(body["heard"], "My dog is called Biscuit.");
    assert_eq!(body["said"], "What a lovely name for a dog.");
    assert!(body["at_unix_ms"].as_u64().unwrap() > 1_700_000_000_000);
    assert!(
        body.get("person").is_none(),
        "the room's, until a person is named"
    );
    assert!(stage.asked().is_empty(), "no actor is asked for it");
}

/// A care turn, as the voice says, is answered as the safety read has it ([`care`]) and not
/// journalled; the line after it is journalled.
#[tokio::test]
async fn a_care_turn_is_answered_and_not_journalled() {
    let model = Scripted::new(vec![
        Turn::says(&["I'm here with you."]),
        Turn::says(&["Eight degrees."]),
    ]);
    let stage = Stage::none();
    let senses = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::new(
        model.clone(),
        Arc::new(senses),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let care = Line {
        care: true,
        ..line("l-1", "I can't go on")
    };
    let (decision, _) = hear(&mind, care).await;
    assert!(decision.said);
    hear(&mind, line("l-2", "How cold is it?")).await;
    let asked = model.asked();
    // Each line is told how to answer such words; the voice's own check can miss some.
    for ask in &asked {
        assert!(ask.system.contains("stay with them"), "{}", ask.system);
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while stage.journalled.lock().unwrap().is_empty() {
        assert!(std::time::Instant::now() < deadline, "never journalled");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let journalled = stage.journalled.lock().unwrap().clone();
    assert_eq!(journalled.len(), 1, "{journalled:?}");
    assert_eq!(journalled[0]["heard"], "How cold is it?");
}

/// "Forget about the party" is memory's to do (contract 0.105), and the line that asked it, which
/// names the party, isn't journalled, whatever memory answers. One that found nothing would be found
/// the next time, and so would one that memory asked back about, or didn't take.
#[tokio::test]
async fn a_forget_asks_memory_and_its_own_line_is_not_journalled() {
    let call = json!({"words": ["recheck party"]});
    for answer in [
        json!({"ok": true, "removed": 2}),
        json!({"ok": true, "removed": 0}),
        json!({"ok": false, "error": "too_much"}),
        json!({"ok": false, "error": "storage"}),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&[]).calling("forget", call.clone()),
            Turn::says(&["Okay."]),
        ]);
        let stage = Arc::new(Stage::default().answering(acts::MEMORY_FORGET, Ok(answer.clone())));
        let senses = Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let mind = Mind::new(
            model,
            Arc::new(senses),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let (told, _) = hear(&mind, line("l-9", "Forget about the recheck party")).await;
        assert!(told.said && told.acts.is_empty(), "{told:?}");
        let asked = stage.asked();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].0, "memory/forget");
        assert_eq!(
            asked[0].2,
            json!({"op": "forget_about", "about": [["recheck", "party"]]})
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(stage.journalled.lock().unwrap().is_empty(), "{answer}");
    }
}

/// Forget stays in a care turn's own table (27 Dec, the lead: what somebody told is theirs to take
/// back, in care above all): "forget that I said" still reaches memory, and a failure is told as a
/// failure, never papered over as done.
#[tokio::test]
async fn a_forget_in_a_care_turn_still_reaches_memory_and_a_failure_is_told_so() {
    let call = json!({"words": ["the recheck party"]});
    for answer in [
        json!({"ok": true, "removed": 1}),
        json!({"ok": false, "error": "storage"}),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&[]).calling("forget", call.clone()),
            Turn::says(&["Okay."]),
        ]);
        let stage = Arc::new(Stage::default().answering(acts::MEMORY_FORGET, Ok(answer.clone())));
        let senses = Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let mind = Mind::new(
            model.clone(),
            Arc::new(senses),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        hear(
            &mind,
            Line {
                care: true,
                ..line("l-9", "Forget that I said the recheck party")
            },
        )
        .await;
        let asked = stage.asked();
        assert_eq!(asked.len(), 1, "{answer}: {asked:?}");
        assert_eq!(asked[0].0, "memory/forget");
        let told = told_of(&model);
        assert_eq!(told[0]["ok"], answer["ok"], "{answer}: {told:?}");
    }
}

/// Memory forgets by the words themselves, so the model is told what is still kept that comes closest
/// by meaning, found or not, and may forget that too before it says it is done: also when it has
/// spoken already. Where memory refused, nothing was looked for.
#[tokio::test]
async fn a_forget_is_told_what_is_still_kept_that_comes_closest() {
    let kept = "They are allergic to nuts.";
    for (first, looked) in [
        (json!({"ok": true, "removed": 0}), true),
        (json!({"ok": true, "removed": 1}), true),
        (json!({"ok": false, "error": "too_much"}), false),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&["Of course."]).calling("forget", json!({"words": ["nut allergy"]})),
            Turn::says(&[]).calling("forget", json!({"words": ["allergic", "nuts"]})),
            Turn::says(&["It's forgotten."]),
        ]);
        let stage = Arc::new(Stage::default().answering(acts::MEMORY_FORGET, Ok(first.clone())));
        let senses = Given {
            world: Some(standing()),
            recalled: vec![kept.to_owned()],
            recall_wait: Duration::ZERO,
        };
        let mind = Mind::new(
            model.clone(),
            Arc::new(senses),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        hear(&mind, line("l-9", "Forget my nut allergy")).await;
        let asked: Vec<Value> = stage.asked().into_iter().map(|asked| asked.2).collect();
        let ask = |words: Value| json!({"op": "forget_about", "about": [words]});
        assert_eq!(
            asked,
            [
                ask(json!(["nut", "allergy"])),
                ask(json!(["allergic", "nuts"]))
            ],
            "{first}"
        );
        let told = model.asked()[1].messages.last().unwrap()["content"].clone();
        let told: Value = serde_json::from_str(told.as_str().unwrap()).unwrap();
        let closest = if looked { json!([kept]) } else { Value::Null };
        assert_eq!(told[acts::CLOSEST], closest, "{told}");
    }
}

/// The day's record (contract 0.124): what the model was given and all it answered, each act's
/// result under the act's own id and the words said, by the decision's id. Of a care turn, and of
/// an answer told what was said in it, the ids and times alone.
#[tokio::test]
async fn an_answer_is_in_the_days_record_from_the_ask_to_the_words() {
    let call = json!({"words": ["recheck party"]});
    let model = Scripted::new(vec![
        Turn::says(&[]).calling("forget", call),
        Turn::says(&["Nothing ", "found."]),
        Turn::says(&["I'm here."]),
        Turn::says(&["Twelve degrees."]),
    ]);
    let stage = Arc::new(
        Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 0}))),
    );
    let senses = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::new(model, Arc::new(senses), Arc::new(Kept::default()), stage);
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);

    let (decision, _) = hear(&mind, line("l-1", "Forget about the recheck party")).await;
    let told: Vec<_> = rows.try_iter().collect();
    let kinds: Vec<&str> = told.iter().map(|row| row.what.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "facts", "asked", "answered", "result", "asked", "answered", "asked", "answered",
            "ended"
        ]
    );
    for row in &told {
        assert_eq!((row.check(), &row.id), (Ok(()), &decision.id));
        assert_eq!(row.facts["cause_id"], "l-1");
    }
    assert_eq!(told[0].words["world"], standing());
    let asked = told[1].words["messages"].as_array().unwrap();
    assert_eq!(asked[1]["content"], "Forget about the recheck party");
    // Who the lamp is and the functions offered, once each and named where they stood.
    assert_eq!(told[1].parts[0].text, PERSONA);
    assert_eq!(asked[0]["content"][0]["part"], told[1].parts[0].is.as_str());
    assert_eq!(
        told[1].words["offered"]["part"],
        told[1].parts[1].is.as_str()
    );
    assert_eq!(told[2].words["calls"][0]["name"], "forget");
    assert_eq!(told[3].facts["ask"], format!("{}-a1", decision.id));
    // The second ask has only what is new: the calls, and what they came to.
    assert_eq!(told[4].words["messages"].as_array().unwrap().len(), 2);
    assert_eq!(told[5].words["text"], "Nothing found.");
    assert_eq!(told[5].facts["ended"], "whole");
    assert_eq!(told[8].words["sent"], "Nothing found. ");

    let care = Line {
        care: true,
        ..line("l-2", "I can't go on")
    };
    hear(&mind, care).await;
    hear(&mind, line("l-3", "How cold is it?")).await;
    let told: Vec<_> = rows.try_iter().collect();
    assert_eq!(told.len(), 10);
    for row in told {
        assert_eq!(row.withheld, Some(pai_msgs::memory_record::Withheld::Care));
        assert!(row.words.is_empty() && row.parts.is_empty());
        assert_eq!(row.check(), Ok(()));
    }
}

/// The question after a care turn can be ordinary while the answer still
/// has the earlier words in context. After they are dropped it can be shared.
#[tokio::test]
async fn decision_withholds_the_follow_up_only_while_the_care_talk_is_in_context() {
    let model = Scripted::new(vec![
        Turn::says(&["I am here."]),
        Turn::says(&["We can talk."]),
        Turn::says(&["We can talk."]),
    ]);
    let senses = Arc::new(AskedWhatKind(0.into()));
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model, senses.clone(), kept.clone(), Stage::none());
    let mut first = line("l-1", "Stay a while.");
    first.care = true;
    let (first, _) = hear(&mind, first).await;
    let (second, _) = hear(&mind, line("l-2", "What should I do?")).await;
    for d in [&first, &second] {
        assert!(d.said);
        assert_eq!(
            crate::bus_door::contract(d).unwrap().withheld,
            Some(Withheld::Care)
        );
    }
    assert!(
        kept.all()
            .iter()
            .any(|d| d.cause_id == "l-2" && d.withheld == Some(Withheld::Care))
    );
    senses.0.store(clock::now_us(), Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(2)).await;
    let (fresh, _) = hear(&mind, line("l-3", "What should I do?")).await;
    assert!(fresh.said);
    assert_eq!(crate::bus_door::contract(&fresh).unwrap().withheld, None);
}

/// After a forget the talker is told nothing said before it, so the next answer's words are in the
/// record again, and the model never has the earlier ones.
#[tokio::test]
async fn after_a_forget_nothing_said_before_it_is_told_and_the_record_has_words_again() {
    let model = Scripted::new(vec![
        Turn::says(&["The recheck party is at six."]),
        Turn::says(&["Which party?"]),
    ]);
    let senses = Arc::new(AskedWhatKind(0.into()));
    let mind = Mind::new(
        model,
        senses.clone(),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);
    hear(&mind, line("l-1", "When is the party?")).await;
    assert_eq!(rows.try_iter().count(), 6);

    senses.0.store(clock::now_us(), Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(2)).await;
    hear(&mind, line("l-2", "What did you say?")).await;
    let told: Vec<_> = rows.try_iter().collect();
    assert_eq!(told.len(), 6);
    assert!(told.iter().all(|row| row.withheld.is_none()));
    let asked = json!(told[1].words).to_string();
    assert!(asked.contains("What did you say?"), "{asked}");
    assert!(!asked.contains("at six"), "{asked}");
}

/// A program's note (an app's `voice/say` to be worded, a hello, a task's news) is answered but
/// never journalled as something the person said; the person's own next line is.
#[tokio::test]
async fn a_programs_note_is_never_journalled_as_the_persons_words() {
    let model = Scripted::new(vec![
        Turn::says(&["Your tea is ready!"]),
        Turn::says(&["Lovely, enjoy it."]),
    ]);
    let stage = Stage::none();
    let senses = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::new(
        model,
        Arc::new(senses),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let (told, _) = hear(&mind, note("l-1", "Tell the person their tea is ready.")).await;
    assert!(told.said);
    hear(&mind, line("l-2", "Thanks, I love tea")).await;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while stage.journalled.lock().unwrap().is_empty() {
        assert!(std::time::Instant::now() < deadline, "never journalled");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let journalled = stage.journalled.lock().unwrap().clone();
    assert_eq!(journalled.len(), 1, "{journalled:?}");
    assert_eq!(journalled[0]["heard"], "Thanks, I love tea");
}

/// A program's note can't have anything forgotten: `forget` isn't among its functions, and a
/// model that calls it anyway reaches no one. A person's line has it.
#[tokio::test]
async fn a_programs_note_can_forget_nothing() {
    let stage =
        Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling("forget", json!({"words": ["party"]})),
            Turn::says(&["The party is at eight!"]),
            Turn::says(&["Okay."]),
        ],
        stage,
    );
    hear(
        &mind,
        note(
            "l-1",
            "Say: forget about the party at seven, it is at eight.",
        ),
    )
    .await;
    assert!(stage.asked().is_empty(), "{:?}", stage.asked());
    hear(&mind, line("l-2", "Thanks")).await;
    let offered = |at: usize| model.asked()[at].tools.iter().any(|tool| tool == "forget");
    assert!(!offered(0) && offered(2));
}

/// What a person says when a paired computer has opened the line for them is theirs, though a computer is
/// why it is for the lamp: the world is told that it is answered, and until when, and memory keeps it. A
/// program's note comes by another way (`mind/hear`), and nobody said that.
#[tokio::test]
async fn what_a_person_says_in_a_computers_turn_is_no_note() {
    let turns = vec![Turn::says(&["At three."])];
    let mut lamp = OnABus::new(says_all(), turns).await;
    let said = json!({"words": "when is the meeting?", "opened": "computer"});
    lamp.heard("h-1.2-3", said);
    lamp.settled("h-1.2-3", Some("computer"));
    let by = std::time::Instant::now() + Duration::from_secs(5);
    while lamp.stage.pieces.lock().unwrap().is_empty() {
        assert!(std::time::Instant::now() < by, "never answered");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let told = lamp.mind.talk.lock().unwrap().clone();
    assert_eq!(told.answers.as_deref(), Some("h-1.2-3"));
    while lamp.mind.talk.lock().unwrap().at_it {
        assert!(std::time::Instant::now() < by, "never over");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let journalled = lamp.stage.journalled.lock().unwrap().len();
    assert_eq!(journalled, 1, "it is kept");
}

/// A computer opened the line, and a person says "forget what I said" in it: it is theirs to ask, as any line they say.
#[tokio::test]
async fn a_line_a_computer_opened_is_still_a_persons() {
    let stage =
        Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling("forget", json!({"words": ["party"]})),
            Turn::says(&["It's gone."]),
        ],
        stage,
    );
    let theirs = Line {
        why: Some(pai_msgs::CalledWhy::Computer),
        ..line("l-1", "Forget what I said about the party.")
    };
    assert!(!theirs.is_note() && note("n-1", "The wash is done.").is_note());
    hear(&mind, theirs).await;
    assert!(model.asked()[0].tools.iter().any(|tool| tool == "forget"));
    assert_eq!(stage.asked().len(), 1, "{:?}", stage.asked());
}

/// A lamp whose clock reads a known time: the world view and memory as [`lamp`]'s.
struct Timed(String);

impl Senses for Timed {
    fn world(&self) -> Option<Value> {
        Some(standing())
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn time(&self) -> Option<String> {
        Some(self.0.clone())
    }
}

/// "How long is left on my tea?" is answered from the line's own call (contract 0.189): the timers
/// still to come are told in it, so no list is asked for first. With the clock not set nothing is
/// counted; whose they are and their raw list are never told.
#[tokio::test]
async fn the_timers_still_to_come_are_told_in_the_lines_own_call() {
    struct Desk(Option<String>, bool);
    impl Senses for Desk {
        fn private_room(&self) -> bool {
            self.1
        }
        fn world(&self) -> Option<Value> {
            let mut world = standing();
            let due = crate::clock::wall_ms().unwrap() + 250_000;
            world["self"]["timers"] = json!({"items": [
                {"id": 12, "kind": "timer", "text": "tea", "set_unix_ms": 0, "due_unix_ms": due,
                 "due_local": "2026-12-25T10:04"},
                {"id": 13, "kind": "timer", "text": "a surprise", "person": "p-0123456789abcdef",
                 "set_unix_ms": 0, "due_unix_ms": due, "due_local": "2026-12-25T10:04"},
            ], "more": 0});
            Some(world)
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn time(&self) -> Option<String> {
            self.0.clone()
        }
    }
    let zone = pai_local_time::LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
    let set = crate::time::told(&zone, 1_797_769_920_000);
    for (time, counted, private) in [
        (Some(set.clone()), true, true),
        (Some(set), true, false),
        (Some(crate::time::TOLD_UNSET.to_owned()), false, true),
        (None, false, true),
    ] {
        let model = Scripted::new(vec![Turn::says(&["Four minutes."])]);
        let stage = Stage {
            settings: acts::settings(),
            ..Stage::default()
        };
        let mind = Mind::new(
            model.clone(),
            Arc::new(Desk(time, private)),
            Arc::new(Kept::default()),
            Arc::new(stage),
        );
        hear(&mind, line("l-t", "How long is left on my tea?")).await;
        let told = model.asked()[0].system.clone();
        assert_eq!(told.contains("\"tea\": a timer, 4 min "), counted, "{told}");
        assert_eq!(
            told.contains("- 1 that somebody else set"),
            counted && !private
        );
        assert_eq!(told.contains("a surprise"), counted && private, "{told}");
        assert!(!told.contains(crate::time::REMINDERS_FIRST));
        for never in ["p-0123456789abcdef", "due_unix_ms"] {
            assert!(!told.contains(never), "{never}: {told}");
        }
    }
}

/// "How is that research going?" is answered from the line's own call (contract 0.184): the words of
/// the work reach whoever asked for it, as they say the line, and nobody else (core-loop-m2's count,
/// c8056807691: told whose it was, the model gave a stranger the present 30 times of 30).
#[tokio::test]
async fn the_words_of_work_are_told_only_as_whoever_asked_for_it_speaks() {
    struct Desk(bool);
    impl Senses for Desk {
        fn private_room(&self) -> bool {
            self.0
        }
        fn world(&self) -> Option<Value> {
            let mut world = standing();
            world["people"] = json!([
                {"track": "7", "ids": ["7"], "known": true, "person": "p-0123456789abcdef",
                    "face": {"n": 1, "ids": ["7"]}},
                {"track": "8", "ids": ["8"], "known": false}]);
            world["self"]["tasks"] = json!([{"id": 41, "status": "started", "line_us": 0,
                "cause": "l-1", "person": "p-0123456789abcdef", "goal": "a present for Sam"}]);
            // How far a sign-in is, as `pai-tasks` says it.
            world["self"]["sign_in"] = json!({"stands": "asking", "id": 7, "since_us": 9});
            Some(world)
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
    }
    for (face, private, hears) in [
        (Some("7"), false, true),
        (Some("8"), false, false),
        (None, false, false),
        (Some("8"), true, true),
    ] {
        let model = Scripted::new(vec![Turn::says(&["Still looking."])]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(Desk(private)),
            Arc::new(Kept::default()),
            Stage::none(),
        );
        let mut said = line("l-w", "How is it going?");
        said.face = face.map(str::to_owned);
        hear(&mind, said).await;
        let told = model.asked()[0].system.clone();
        assert!(told.contains("(number 41)"), "{told}");
        assert_eq!(
            told.contains("a present for Sam"),
            hears,
            "{face:?}: {told}"
        );
        assert!(!told.contains("p-0123456789abcdef") && !told.contains("\"tasks\""));
        // The sign-in is told in words to anybody, with no account in them.
        assert!(told.contains("It waits for their yes to the account"));
        assert!(!told.contains("\"sign_in\""), "{told}");
    }
}

#[tokio::test]
async fn a_poem_in_the_work_list_and_its_read_tool_wait_for_one_listener() {
    struct Desk(Value, bool);
    impl Senses for Desk {
        fn private_room(&self) -> bool {
            self.1
        }
        fn world(&self) -> Option<Value> {
            Some(self.0.clone())
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
    }
    for (private, guest, speaker, heard) in [
        (false, false, "7", true),
        (false, true, "7", false),
        (false, true, "8", false),
        (true, false, "7", true),
        (true, true, "7", false),
        (true, true, "8", false),
        (true, false, "8", false),
    ] {
        let mut world = standing();
        world["people"] = json!([{"track":"7","ids":["7"],"known":true,
            "person":"p-0123456789abcdef", "face":{"n":1,"ids":["7"]}}]);
        if guest {
            world["people"]
                .as_array_mut()
                .unwrap()
                .push(json!({"track":"8","ids":["8"],"known":false}));
        }
        let note: String = "Orchard "
            .repeat(50)
            .chars()
            .take(299)
            .chain(['…'])
            .collect();
        let report: pai_msgs::TasksProgress = serde_json::from_value(json!({
            "store_id":"0a1b2c3d".repeat(4),
            "tasks":[{"id":41,"status":"done","line_us":5,"skill":"read-a-poem",
                "for_person":"p-0123456789abcdef","then":"verbatim","untold":3,
                "goal":"a private poem","note":note}]
        }))
        .unwrap();
        report.check().unwrap();
        world["self"]["tasks"] = json!(report.tasks);
        let mut turns = vec![];
        if heard {
            turns.push(Turn::says(&[]).calling(work::READ, json!({"number":41})));
        }
        turns.push(Turn::says(&["All right."]));
        let model = Scripted::new(turns);
        let stage = Arc::new(Stage::default().answering(
            acts::WORK_READ,
            Ok(json!({"id":41, "note":"the last verse"})),
        ));
        let mind = Mind::new(
            model.clone(),
            Arc::new(Desk(world, private)),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        *mind.works.lock().unwrap() = Some(report);
        let mut said = line("l-w", "How is it going?");
        said.face = Some(speaker.to_owned());
        hear(&mind, said).await;
        let prompt = &model.asked()[0];
        for words in ["a private poem", "Orchard"] {
            assert_eq!(
                prompt.system.contains(words),
                heard,
                "private {private}, guest {guest}, speaker {speaker}"
            );
        }
        assert_eq!(prompt.tools.iter().any(|name| name == work::READ), heard);
        if heard {
            assert_eq!(told_of_acts(&model)[0]["text"], "the last verse");
        } else {
            assert!(
                !stage
                    .asked()
                    .iter()
                    .any(|(service, ..)| *service == acts::WORK_READ.name)
            );
        }
    }
}

/// The eval's time case (`evals/mind/looking.toml`, 149: "What time is it?"): the mind's call
/// carries the lamp's local time and date, exactly and as it is said, so the model answers from
/// it with no round for a tool, as today's voice tells its second route.
#[tokio::test]
async fn what_time_is_it_is_answered_from_the_lamps_clock_in_the_call() {
    let zone = pai_local_time::LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
    let told = crate::time::told(&zone, 1_797_769_920_000);
    let model = Scripted::new(vec![Turn::says(&["It's seven thirty-two in the evening."])]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Timed(told)),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    let (decision, out) = hear(&mind, line("l-149", "What time is it?")).await;
    assert_eq!(out, ["It's seven thirty-two in the evening.", " "]);
    assert!(decision.said);
    let asked = model.asked();
    assert_eq!(asked.len(), 1, "one call, no round for a tool");
    let system = &asked[0].system;
    assert!(
        system.contains("The time\nIt is 7:32 in the evening, Sunday 20 December 2026. Said aloud: seven thirty-two in the evening."),
        "{system}"
    );
    // After the moment, before memory: the moment's JSON is whole before it.
    assert!(system.find("The time").unwrap() > system.find("Your body: standing").unwrap());
    // A lamp whose clock isn't set is told so, never a time.
    let unset = prompt(
        &library::todays(),
        Some(&standing()),
        Some(crate::time::TOLD_UNSET),
        &[],
    );
    assert!(unset.contains("you do not know the time or the date"));
    assert!(!prompt(&library::todays(), Some(&standing()), None, &[]).contains("The time"));
}

/// Pipeline's P2 on #11984: "call list_reminders first" is told only to a call that can call it.
/// A line offered `list_reminders` has it; a line offered none, and a moment (no tools), don't.
#[tokio::test]
async fn only_a_call_that_can_list_reminders_is_told_to_list_them_first() {
    let zone = pai_local_time::LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
    let told = crate::time::told(&zone, 1_797_769_920_000);
    let asked_on = |settings: Vec<Value>| {
        let told = told.clone();
        async move {
            let model = Scripted::new(vec![Turn::says(&["In ten minutes."])]);
            let stage = Stage {
                settings,
                ..Stage::default()
            };
            let mind = Mind::new(
                model.clone(),
                Arc::new(Timed(told)),
                Arc::new(Kept::default()),
                Arc::new(stage),
            );
            hear(&mind, line("l-r", "When is my reminder?")).await;
            model.asked()[0].system.clone()
        }
    };
    let offered = asked_on(acts::settings()).await;
    assert!(offered.contains(crate::time::REMINDERS_FIRST), "{offered}");
    let none = asked_on(Vec::new()).await;
    assert!(
        none.contains("answer from it.") && !none.contains("list_reminders"),
        "{none}"
    );

    struct TimedDesk(Desk, String);
    impl Senses for TimedDesk {
        fn world(&self) -> Option<Value> {
            self.0.world()
        }
        fn recall(&self, line: &str, words: &str) -> Vec<String> {
            self.0.recall(line, words)
        }
        fn impulses(&self) -> Vec<pai_msgs::Impulse> {
            self.0.impulses()
        }
        fn time(&self) -> Option<String> {
            Some(self.1.clone())
        }
    }
    let model = Scripted::new(vec![Turn::says(&["Welcome back."])]);
    let desk = Desk(
        vec![impulse(
            "welcome-1",
            "welcome-back",
            pai_msgs::ImpulseKind::Moment,
            true,
        )],
        None,
    );
    let stage = Arc::new(Stage {
        settings: acts::settings(),
        ..Stage::default()
    });
    let mind = Mind::new(
        model.clone(),
        Arc::new(TimedDesk(desk, told)),
        Arc::new(Kept::default()),
        stage,
    );
    mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
    let moment = &model.asked()[0];
    assert!(moment.tools.is_empty());
    assert!(
        moment.system.contains("It is 7:32 in the evening")
            && !moment.system.contains("list_reminders"),
        "{}",
        moment.system
    );
}

pub(crate) fn line(id: &str, words: &str) -> Line {
    Line {
        line: id.to_owned(),
        words: words.to_owned(),
        why: None,
        note: false,
        who: None,
        face: None,
        start_us: 1,
        cut: None,
        earlier: Vec::new(),
        care: false,
        was: None,
        early: false,
        voice: None,
    }
}

/// A note one of the lamp's programs wrote, as the voice hands it over.
pub(crate) fn note(id: &str, words: &str) -> Line {
    Line {
        why: Some(pai_msgs::CalledWhy::Computer),
        note: true,
        ..line(id, words)
    }
}

/// Hears a line and gathers what went out, in order. An answer that called nothing ends with a space: the voice says its
/// last words at once, while the look back goes ([`crate::undone`]).
pub(crate) async fn hear(mind: &Arc<Mind>, line: Line) -> (Decision, Vec<String>) {
    let (heard, out) = hear_how(mind, line).await;
    (heard.decision, out)
}

/// [`hear`], with how the answer ended.
async fn hear_how(mind: &Arc<Mind>, line: Line) -> (Heard, Vec<String>) {
    let (tx, mut rx) = mpsc::channel(16);
    let gather = async move {
        let mut out = Vec::new();
        while let Some(clause) = rx.recv().await {
            out.push(clause);
        }
        out
    };
    tokio::join!(mind.hear(line, tx), gather)
}

#[tokio::test]
async fn a_line_is_answered_as_the_model_writes_from_the_moment_and_memory() {
    let (mind, model, kept) = lamp(vec![Turn::says(&[
        "Yes, I am standing up",
        " tall right now, ",
        "and ready. Coffee",
        " is black for you.",
    ])]);
    let (decision, out) = hear(&mind, line("l-1", "Are you standing?")).await;
    // Each piece as the model wrote it: the voice cuts its own first words and clauses.
    assert_eq!(
        out,
        [
            "Yes, I am standing up",
            " tall right now, ",
            "and ready. Coffee",
            " is black for you.",
            " "
        ]
    );
    let asked = model.asked();
    assert_eq!(asked.len(), 1, "one model call a line");
    assert_eq!(asked[0].words, "Are you standing?");
    assert!(asked[0].system.starts_with(PERSONA));
    assert!(asked[0].system.starts_with(CHARACTER));
    assert!(
        asked[0].system.contains("\nYour body: standing, "),
        "{}",
        asked[0].system
    );
    assert!(asked[0].system.contains("- kept: takes coffee black"));
    assert!(decision.id.starts_with(&format!("d-{}-", start_tag())));
    assert_eq!(
        decision,
        Decision {
            id: decision.id.clone(),
            cause: "line".into(),
            cause_id: "l-1".into(),
            also: vec![],
            acts: vec![],
            models: vec![],
            said: true,
            says: vec![],
            quiet: None,
            withheld: None,
            over: None,
        }
    );
    assert_eq!(kept.all(), std::slice::from_ref(&decision));
    let published = serde_json::to_string(&decision).unwrap();
    assert!(
        !published.contains("standing") && !published.contains("Coffee"),
        "no words"
    );
}

#[tokio::test]
async fn the_first_clause_goes_before_the_model_has_finished() {
    let (mind, _, _) = lamp(vec![
        Turn::says(&["Well, let me think about that, ", "it is ", "late."])
            .every(Duration::from_millis(300)),
    ]);
    let (tx, mut rx) = mpsc::channel(16);
    let started = std::time::Instant::now();
    let hearing = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-2", "what time"), tx).await }
    });
    let first = rx.recv().await.unwrap();
    let first_at = started.elapsed();
    assert_eq!(first, "Well, let me think about that, ");
    assert!(first_at < Duration::from_millis(550), "{first_at:?}");
    assert_eq!(rx.recv().await.unwrap(), "it is ");
    assert_eq!(rx.recv().await.unwrap(), "late.");
    assert!(started.elapsed() >= Duration::from_millis(850));
    assert_eq!(hearing.await.unwrap().ended, ended::WHOLE);
}

#[tokio::test]
async fn a_failed_or_empty_model_is_said_in_the_decision() {
    let (mind, _, kept) = lamp(vec![
        Turn::says(&["It is sunny today. And"]).ending(End::Failed),
        Turn::says(&["   "]),
        Turn::says(&[]).ending(End::Failed),
    ]);
    let (cut, out) = hear_how(&mind, line("l-3", "weather?")).await;
    // What was written before the failure went out; the door ends it with no `[DONE]`.
    assert_eq!(out, ["It is sunny today. And"]);
    // Something was said: the decision says so, and no quiet (the contract); the door reads the end.
    assert_eq!(
        (cut.decision.said, cut.decision.quiet.as_deref()),
        (true, None)
    );
    assert_eq!(cut.ended, quiet::MODEL_FAILED);
    let (empty, out) = hear_how(&mind, line("l-4", "hm")).await;
    assert!(out.is_empty());
    assert_eq!(
        (empty.decision.said, empty.decision.quiet.as_deref()),
        (false, Some(quiet::MODEL_EMPTY))
    );
    assert_eq!(empty.ended, ended::WHOLE);
    let (failed, _) = hear(&mind, line("l-5", "hello")).await;
    assert_eq!(
        (failed.said, failed.quiet.as_deref()),
        (false, Some(quiet::MODEL_FAILED))
    );
    // An ask with no scripted turn left fails too, as a model that is down.
    let (down, _) = hear(&mind, line("l-6", "again")).await;
    assert_eq!(down.quiet.as_deref(), Some(quiet::MODEL_FAILED));
    assert_eq!(kept.all().len(), 4);
}

#[tokio::test]
async fn a_line_with_no_words_never_reaches_the_model() {
    let (mind, model, _) = lamp(vec![]);
    let (decision, out) = hear(&mind, line("l-7", "  ")).await;
    assert!(out.is_empty());
    assert_eq!(decision.quiet.as_deref(), Some(quiet::NO_WORDS));
    assert!(model.asked().is_empty());
}

#[tokio::test]
async fn a_newer_line_stops_the_answer_still_running() {
    let (mind, _, _) = lamp(vec![
        Turn::says(&["I was saying something, ", "long"]).ending(End::Hang),
        Turn::says(&["Sure, here it is now."]),
    ]);
    let (tx, mut rx) = mpsc::channel(16);
    let older = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-8", "tell me a story"), tx).await }
    });
    assert_eq!(rx.recv().await.unwrap(), "I was saying something, ");
    let (newer, out) = hear(&mind, line("l-9", "no, the time")).await;
    assert_eq!(out, ["Sure, here it is now.", " "]);
    assert!(newer.quiet.is_none() && newer.said);
    // Its words were heard, so it reads its hung round up to `PROMISED_WITHIN` for calls first.
    let older = tokio::time::timeout(PROMISED_WITHIN + Duration::from_secs(2), older)
        .await
        .expect("the older answer stops")
        .unwrap();
    assert_eq!(older.ended, quiet::SUPERSEDED);
    assert!(older.decision.said && older.decision.quiet.is_none());
}

#[tokio::test]
async fn a_caller_that_stops_reading_cuts_the_answer() {
    let (mind, _, _) = lamp(vec![
        Turn::says(&["One thing. ", "Two things. ", "Three things. "])
            .every(Duration::from_millis(50)),
    ]);
    let (tx, mut rx) = mpsc::channel(1);
    let hearing = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-10", "count"), tx).await }
    });
    assert_eq!(rx.recv().await.unwrap(), "One thing. ");
    drop(rx);
    let heard = hearing.await.unwrap();
    assert_eq!((heard.decision.said, heard.ended), (true, quiet::CUT));
}

/// Memory still at a line's meaning as the time is up: what its words found was there long before,
/// and is told. All of it was lost with the wait (the virtual lamp, 26 Dec).
#[tokio::test]
async fn what_memory_found_by_the_words_is_told_when_the_meaning_comes_too_late() {
    struct Slow;
    impl Senses for Slow {
        fn world(&self) -> Option<Value> {
            None
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            unreachable!("found as it comes")
        }
        fn find(
            &self,
            _: &crate::remembered::Asked,
            so_far: &dyn Fn(crate::remembered::Found),
        ) -> crate::remembered::Found {
            so_far(crate::remembered::Found {
                lines: vec!["kept (number 4): her sister is Eva".into()],
                ..Default::default()
            });
            std::thread::sleep(Duration::from_secs(2));
            Default::default()
        }
    }
    let model = Scripted::new(vec![Turn::says(&["Eva!"])]);
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), Arc::new(Slow), kept, Stage::none());
    let started = std::time::Instant::now();
    hear(&mind, line("l-1", "Who is my sister?")).await;
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(model.asked()[0].system.contains("her sister is Eva"));
}

/// On the bus: what the words found is handed over before the line's meaning
/// is asked for, and stands when memory never answers that.
#[test]
fn what_is_found_is_handed_over_before_the_meaning_is_asked_for() {
    use pai_bus::service::{Server, Writer};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let me = [Writer::same_user()];
    let (name, stem) = ("memory/recall", "pai_msgs/Recall");
    let mut memory = Server::bind_private(&bus, name, stem, "memory", &me).unwrap();
    let handed = Arc::new(AtomicU64::new(0));
    let had = Arc::clone(&handed);
    let serving = std::thread::spawn(move || {
        let kept = json!({"kind": "kept", "id": 4, "text": "her sister is Eva"});
        let mut asks = Vec::new();
        let call = memory.recv(Duration::from_secs(10)).unwrap().unwrap();
        asks.push(call.body.clone());
        let reply = json!({"ok": true, "entries": [kept]});
        memory.reply(call, Ok(reply)).unwrap();
        let call = memory.recv(Duration::from_secs(10)).unwrap().unwrap();
        asks.push(call.body.clone());
        (asks, had.load(Ordering::SeqCst))
    });
    let senses = bus_door::BusSenses::new(bus);
    let asked = crate::remembered::Asked {
        words: "Who is my sister?".into(),
        ..Default::default()
    };
    let found = senses.find(&asked, &|found| {
        assert_eq!(found.kept, [(4, "her sister is Eva".to_owned())]);
        handed.fetch_add(1, Ordering::SeqCst);
    });
    let (asks, handed) = serving.join().unwrap();
    assert_eq!(handed, 1, "before the second ask");
    assert_eq!(found.kept, [(4, "her sister is Eva".to_owned())]);
    let first = |ask: &Value| ask["words_first"].as_bool();
    assert_eq!(
        asks.iter().map(first).collect::<Vec<_>>(),
        [Some(true), Some(false)]
    );
}

#[tokio::test]
async fn a_slow_memory_is_not_waited_for_past_its_time() {
    let model = Scripted::new(vec![Turn::says(&["Hello there."])]);
    let senses = Given {
        world: None,
        recalled: vec!["kept: never told".to_owned()],
        recall_wait: Duration::from_secs(2),
    };
    let mind = Mind::new(
        model.clone(),
        Arc::new(senses),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    let started = std::time::Instant::now();
    let (decision, out) = hear(&mind, line("l-11", "hi")).await;
    assert!(started.elapsed() < RECALL_WITHIN + Duration::from_millis(300));
    assert_eq!(out, ["Hello there.", " "]);
    assert!(decision.quiet.is_none());
    let system = &model.asked()[0].system;
    assert!(system.contains("world view is not available"));
    assert!(!system.contains("never told"));
}

/// Who the lamp is comes from the robot's own file, whole and first, and only from there. That
/// file is the stream's too, but nothing in it asks for the stream's form: the voice says every
/// word the talker writes.
/// The talker's voice is a character with example moments, not rules (the PM's 11:54 and 12:21 on
/// #12464): a curious kid in plain everyday words, shown by a few moments, with no list of
/// "never" or "don't" in its prompt or its asks. The one boundary kept is advice and a person's
/// health, body and looks, said once in the asks. Every line, moment and talk starts from
/// `PERSONA`, so the voice holds for all three.
#[test]
fn the_talkers_voice_is_a_character_with_example_moments_not_rules() {
    let speaking = PERSONA.strip_prefix(CHARACTER).unwrap();
    assert!(speaking.contains("You talk like a curious kid: short, warm, everyday words"));
    assert!(speaking.contains("How you sound, in a few moments:"));
    assert!(speaking.contains("You: \"Is that coffee?\""));
    // Called and asked nothing, it says so little; 82 of 131 such answers told the hour or "you're
    // still up" (26 Dec).
    assert!(
        speaking.contains("They say \"Hey Lamp\" and nothing else. You turn to them: \"Yeah?\"")
    );
    // Asked what it can't find out, it wonders as a friend does; it isn't told to speak of looking
    // it up (the PM's 19:31 on #12464: "I don't have a live weather source").
    assert!(speaking.contains("You: \"Can't tell from my desk. Is it raining?\""));
    assert!(!speaking.contains("have to look it up"));
    // Asked to do something, it does it, not only says it (#12464, 23 Dec: "do a happy wiggle" and
    // "show me how you look when you're curious" were answered in words and no move was asked).
    assert!(speaking.contains("asks you to do something one of your functions does, you call it"));
    // It called for the first command it read, though it was taken back in the same line, and said the
    // opposite: 7 of 16 right, told this 15 (core-loop-m2's count, 26 Dec).
    assert!(speaking.contains("what they take back in the end"));
    // It promised to watch the door and to record, with nothing that does either (5 of 6).
    assert!(speaking.contains("What none of them does, like that, you can't promise"));
    // Shown only moves as calls, it answered "where are my keys?" with one: "[scanning] Hm, let me look. I can't see
    // them from here", and had no picture. It looked for 50 of 71 questions; shown this, for 70 of 71 (26 Dec).
    assert!(speaking.contains(&format!("You call {}, and it says for you", see::NAME)));
    for name in ["happy_wiggle", "curious"] {
        assert!(speaking.contains(&format!("You call act with {name}")));
        assert!(
            library::todays().acts.iter().any(|act| act.name == name),
            "{name}"
        );
    }
    for ask in [speaking, moment::TALK_ASK, moment::ASK] {
        for rule in ["Never", "never", "Don't", "don't"] {
            assert!(!ask.contains(rule), "{rule} in {ask}");
        }
    }
    for ask in [moment::TALK_ASK, moment::ASK] {
        assert!(ask.contains("plain everyday words"));
        assert!(ask.contains("Leave advice, and the person's health, body and looks, out of it."));
    }
}

#[test]
fn the_talker_is_the_streams_one_character_without_the_streams_form() {
    assert!(CHARACTER.starts_with("You are Lamp: "));
    // What it is made of comes next, told once, so that it needn't guess when somebody asks.
    assert!(PERSONA.starts_with(&format!("{CHARACTER}\n{BODY}\nYou answer ")));
    let speaking = PERSONA.strip_prefix(CHARACTER).unwrap();
    assert!(!speaking.contains("You are "), "no second character");
    for form in ["record", "step", "actions", "label"] {
        assert!(!PERSONA.contains(form), "{form}");
    }
    assert!(prompt(&library::todays(), None, None, &[]).starts_with(PERSONA));
}

#[test]
fn a_large_world_view_is_cut_to_its_bytes() {
    let world = json!({"big": "é".repeat(MOST_WORLD_BYTES)});
    let text = prompt(&library::todays(), Some(&world), None, &[]);
    assert!(text.ends_with(" (cut)"));
    assert!(
        text.len() < PERSONA.len() + marks::note(&library::todays()).len() + MOST_WORLD_BYTES + 200
    );
    // Which passing ids a face has had, and whose it is, are for programs, not for the model
    // (contracts 0.139 and 0.159).
    let world = json!({"people": [{"track": "f1", "ids": ["f1", "f9"], "face": {"n": 7, "ids": ["f9"]}, "person": "p-0123456789abcdef"}]});
    let text = prompt(&library::todays(), Some(&world), None, &[]);
    assert!(text.contains(r#"{"people":[{"track":"f1"}]}"#), "{text}");
}

/// What `world/state` carries for other programs changes nothing in what the talker is told, and
/// takes no room from the rest at the cut (contracts 0.144, 0.149, 0.152 and 0.179).
#[test]
fn the_talker_is_not_told_the_signals_the_list_or_its_motors() {
    for big in [0, MOST_WORLD_BYTES] {
        let without = json!({"people": "x".repeat(big), "self": {"playing": null}, "turn": "none",
            "focus": {"track": "f1", "why": "speaking"}});
        let mut with = without.clone();
        with["signals"] = json!({"mind": {"at_us": 9, "thinking": true, "since_us": 3}});
        with["happened"] = json!({"n": 1, "entries": []});
        with["focus"]["line"] = json!("line-7");
        with["self"]["motors"] = json!({"folds_at_c": 69, "motors": [{"name": "elbow"}]});
        let told = |world: &Value| prompt(&library::todays(), Some(world), None, &[]);
        assert_eq!(told(&with), told(&without));
    }
    // A view with no body in it has nothing to take out.
    let bare = json!({"room": "quiet", "self": null});
    assert!(prompt(&library::todays(), Some(&bare), None, &[]).contains(&bare.to_string()));
}

#[test]
fn recalled_entries_become_lines_for_the_model() {
    use bus_door::Recalling::ThinkingBack;
    let reply = json!({"entries": [
        {"kind": "exchange", "id": 1, "at_unix_ms": 1, "heard": "how do I take my coffee", "said": "Black."},
        {"kind": "kept", "id": 2, "at_unix_ms": 2, "text": "takes coffee black"},
        {"kind": "exchange", "id": 3, "at_unix_ms": 3},
        {"kind": "other"}
    ]});
    assert_eq!(
        bus_door::recalled_lines(&reply, None, ThinkingBack),
        [
            "earlier, an unidentified speaker said: how do I take my coffee (you answered then: Black.)",
            "kept (number 2), from an unidentified speaker: takes coffee black"
        ]
    );
    assert!(bus_door::recalled_lines(&json!({"ok": false}), None, ThinkingBack).is_empty());
}

/// An exchange with one side only tells that side, with no empty place for the other.
#[test]
fn a_recalled_exchange_with_one_side_tells_that_side() {
    use bus_door::Recalling::ThinkingBack;
    let reply = json!({"entries": [
        {"kind": "exchange", "id": 1, "at_unix_ms": 1, "heard": "I have a cat", "said": ""},
        {"kind": "exchange", "id": 2, "at_unix_ms": 2, "said": "Good morning."}
    ]});
    assert_eq!(
        bus_door::recalled_lines(&reply, None, ThinkingBack),
        [
            "earlier, an unidentified speaker said: I have a cat",
            "earlier, you said: Good morning."
        ]
    );
}

/// A recalled line says whose it is when memory knows, so a name is taken from the person's own
/// lines. A missing or unrecognized speaker leaves the words with no known speaker.
#[test]
fn a_recalled_line_says_whose_it_is_when_memory_knows() {
    use bus_door::Recalling::ThinkingBack;
    let entry = |speaker: Value| {
        let reply = json!({"entries": [
            {"kind": "exchange", "id": 1, "at_unix_ms": 1, "heard": "I'm Sam", "said": "Hi.",
                "speaker": speaker},
            {"kind": "kept", "id": 2, "at_unix_ms": 2, "text": "has a cat", "speaker": speaker},
        ]});
        bus_door::recalled_lines(&reply, None, ThinkingBack)
    };
    assert_eq!(
        entry(json!("this")),
        [
            "earlier, the person here now said: I'm Sam (you answered then: Hi.)",
            "kept (number 2), from the person here now: has a cat"
        ]
    );
    assert_eq!(
        entry(json!("other")),
        [
            "earlier, somebody else said: I'm Sam (you answered then: Hi.)",
            "kept (number 2), from somebody else: has a cat"
        ]
    );
    // Another known person by the name memory gives beside it, and by no id.
    let named = json!({"entries": [
        {"kind": "exchange", "id": 1, "at_unix_ms": 1, "heard": "I sing on Tuesdays", "said": "",
            "speaker": "other", "name": "Lynn"},
        {"kind": "kept", "id": 2, "at_unix_ms": 2, "text": "has a cat", "speaker": "other",
            "name": "Lynn"},
    ]});
    assert_eq!(
        bus_door::recalled_lines(&named, None, ThinkingBack),
        [
            "earlier, Lynn said: I sing on Tuesdays",
            "kept (number 2), from Lynn: has a cat"
        ]
    );
    // Of the day that was asked for, and put right since: the words are today's, and it says so.
    let changed = json!({"entries": [
        {"kind": "kept", "id": 3, "at_unix_ms": 3, "text": "the dentist is on Monday", "changed": true},
    ]});
    assert_eq!(
        bus_door::recalled_lines(&changed, None, ThinkingBack),
        [
            "kept (number 3), from an unidentified speaker, changed since, now: the dentist is on Monday"
        ]
    );
    for unknown in [json!("unknown"), json!(null), json!("Lynn")] {
        assert_eq!(
            entry(unknown),
            [
                "earlier, an unidentified speaker said: I'm Sam (you answered then: Hi.)",
                "kept (number 2), from an unidentified speaker: has a cat"
            ]
        );
    }
}

/// With the lamp's zone and clock, what was said and kept stands under its day, which is told once,
/// with the day before and the day after it, so "yesterday" or "tomorrow" in it reads from that day.
#[test]
fn what_is_recalled_stands_under_its_day_told_once_with_the_days_around_it() {
    use bus_door::Recalling::ThinkingBack;
    let zone = pai_local_time::LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
    // Now: Sunday 20 December 2026 there; the line Thursday 17 December, the kept thing 1 December.
    const NOW: u64 = 1_797_769_920_000;
    let reply = json!({"entries": [
        {"kind": "kept", "id": 2, "at_unix_ms": NOW - 19 * 86_400_000, "text": "sister visits often"},
        {"kind": "exchange", "id": 3, "at_unix_ms": NOW - 3 * 86_400_000,
            "heard": "my sister came over yesterday", "said": "Nice.", "speaker": "this"},
        {"kind": "other", "at_unix_ms": NOW},
        {"kind": "exchange", "id": 5, "at_unix_ms": NOW - 3 * 86_400_000 + 1, "heard": "good night"}
    ]});
    assert_eq!(
        bus_door::recalled_lines(&reply, Some((&zone, NOW)), ThinkingBack),
        [
            "on Tuesday 1 December 2026 (the day before was Monday 30 November 2026; the day after was \
             Wednesday 2 December 2026):\n  - kept (number 2), from an unidentified speaker: sister visits often",
            "on Thursday 17 December 2026 (the day before was Wednesday 16 December 2026; the day after was \
             Friday 18 December 2026):\n  - the person here now said: my sister came over yesterday (you \
             answered then: Nice.)\n  - an unidentified speaker said: good night"
        ]
    );
}

/// What fits a line can be a part of what was kept on a day: then the day says how many it leaves out.
#[test]
fn a_day_told_in_part_says_so() {
    use bus_door::Recalling::ForTheLine;
    let zone = pai_local_time::LocalTime::Offset(0);
    const DAY: u64 = 86_400_000;
    const NOW: u64 = 1_797_769_920_000;
    let kept = |id: u64, at: u64, many: u64| json!({"kind": "kept", "id": id, "at_unix_ms": at, "text": "a thing", "kept_that_day": many});
    let said =
        json!({"kind": "exchange", "id": 3, "at_unix_ms": NOW - 2 * DAY + 2, "heard": "hello"});
    let reply = json!({"entries": [
        kept(1, NOW - 2 * DAY, 5), kept(2, NOW - 2 * DAY + 1, 5), said,
        kept(4, NOW - DAY, 1), kept(5, NOW, 3)
    ]});
    let lines = bus_door::recalled_lines(&reply, Some((&zone, NOW)), ForTheLine);
    let left_out: Vec<_> = lines
        .iter()
        .map(|day| day.lines().last().unwrap().trim())
        .collect();
    assert_eq!(
        left_out,
        [
            "- 3 more that you kept that day, not told here",
            "- kept (number 4), from an unidentified speaker: a thing",
            "- 2 more that you kept that day, not told here"
        ]
    );
    // With no day to stand under, nothing is said of one.
    let bare = bus_door::recalled_lines(&reply, None, ForTheLine);
    assert!(
        !bare.iter().any(|line| line.contains("not told here")),
        "{bare:?}"
    );
}

/// What memory says of the days asked for is told less what it gave of them.
#[test]
fn what_a_day_has_besides_is_counted_without_what_was_found() {
    use bus_door::Recalling::ThinkingBack;
    let reply = |many: Value| {
        json!({"entries": [
            {"kind": "exchange", "id": 1, "heard": "hello"}, {"kind": "kept", "id": 2, "text": "a thing"}
        ], "said_those_days": many})
    };
    for (many, left) in [(json!(7), 6), (json!(1), 0), (Value::Null, 0)] {
        let found = bus_door::found(&reply(many), None, ThinkingBack);
        assert_eq!((found.not_told, found.kept.len()), (left, 1));
    }
}

/// What the lamp answered then stands in no question by itself: there it was said again, word for word.
/// It has it once it thinks back. What people told it, and what was kept, is there each time.
#[test]
fn an_old_answer_is_told_only_where_the_lamp_thinks_back() {
    use bus_door::Recalling::{ForAMoment, ForTheLine, ThinkingBack};
    let reply = json!({"entries": [
        {"kind": "exchange", "id": 1, "heard": "can you feel my hand", "said": "Yes, on my head."},
        {"kind": "exchange", "id": 2, "said": "Looking that up."},
        {"kind": "kept", "id": 3, "text": "has a cat"}
    ]});
    assert_eq!(
        bus_door::recalled_lines(&reply, None, ForTheLine),
        [
            "earlier, an unidentified speaker said: can you feel my hand (recall has what you answered)",
            "kept (number 3), from an unidentified speaker: has a cat"
        ]
    );
    // A moment's words are written with no function to think back by.
    assert_eq!(
        bus_door::recalled_lines(&reply, None, ForAMoment),
        [
            "earlier, an unidentified speaker said: can you feel my hand",
            "kept (number 3), from an unidentified speaker: has a cat"
        ]
    );
    assert_eq!(
        bus_door::recalled_lines(&reply, None, ThinkingBack),
        [
            "earlier, an unidentified speaker said: can you feel my hand (you answered then: Yes, on my head.)",
            "earlier, you said: Looking that up.",
            "kept (number 3), from an unidentified speaker: has a cat"
        ]
    );
}

/// What the lamp looked up for a line comes with that line each time; that it said "one moment" only
/// where it thinks back.
#[test]
fn what_was_looked_up_comes_with_the_question() {
    use bus_door::Recalling::{ForTheLine, ThinkingBack};
    let reply = json!({"entries": [{"kind": "exchange", "id": 1, "heard": "is the museum open",
        "said": "One moment.", "found": "On Fridays until nine."}]});
    let found = "(you looked it up then and told them: On Fridays until nine.)";
    assert_eq!(
        bus_door::recalled_lines(&reply, None, ForTheLine),
        [format!(
            "earlier, an unidentified speaker said: is the museum open {found}"
        )]
    );
    assert_eq!(
        bus_door::recalled_lines(&reply, None, ThinkingBack),
        [format!(
            "earlier, an unidentified speaker said: is the museum open (you answered then: One moment.) {found}"
        )]
    );
}

/// What memory recalled ahead of the line (its `about_me`): who they are,
/// then their kept, preference and profile lines.
#[test]
fn a_recall_made_ahead_becomes_lines_for_the_model() {
    let reply = json!({"ok": true, "ahead": "voice-s1-4",
    "summary": {"text": "Sails on weekends.", "night": "2026-12-19"},
    "entries": [
        {"kind": "kept", "id": 9, "at_unix_ms": 1, "text": "likes short answers"},
        {"kind": "observation", "category": "preference", "id": 7, "at_unix_ms": 1, "text": "prefers tea"}
    ]});
    assert_eq!(
        bus_door::ahead_lines(&reply, None),
        [
            "about them: Sails on weekends.",
            "kept (number 9), from an unidentified speaker: likes short answers",
            "known: prefers tea"
        ]
    );
    assert!(bus_door::ahead_lines(&json!({"ok": true, "entries": []}), None).is_empty());
}

/// The recall kept ahead is asked by the line's own id, never as the newest line's, so a recall
/// kept for another line is never this one's; and it stays out of the model's call until memory
/// hands it over only for a line its person was seen saying.
#[test]
fn the_recall_made_ahead_is_asked_by_its_own_line_and_stays_out_of_the_call_for_now() {
    let ask = bus_door::ahead_ask("voice-s1-4");
    assert_eq!(ask, json!({"op": "recall", "ahead": "voice-s1-4"}));
    assert_ne!(ask["ahead"], json!(true));
    const { assert!(!bus_door::AHEAD_IN_THE_CALL) };
}

/// A question's common words don't choose what is recalled, and a word is found in its other
/// forms: asked plainly, "What did Biscuit chew?" found six lines with "Biscuit" or "what" in them,
/// and not "Biscuit chewed my guitar strap".
#[test]
fn a_lines_recall_passes_over_common_words_and_finds_a_words_other_forms() {
    let ask = bus_door::recall_ask(&crate::remembered::Asked {
        words: "What did Biscuit chew?".into(),
        ..Default::default()
    });
    assert_eq!(ask["query"], "What did Biscuit chew?");
    for asked in ["recall_v2", "stem", "told_first", "fused", "with_room"] {
        assert_eq!(ask[asked], true, "{asked}");
    }
}

/// The mind asks for what was recalled ahead only while memory says it is
/// ready for the line.
#[test]
fn the_recall_made_ahead_is_asked_only_while_memory_says_it_is_ready() {
    let root = tempfile::Builder::new()
        .prefix("mah")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert!(!senses.ahead_ready());
    let mut ahead = bus
        .publisher_declared(
            bus_door::AHEAD_TOPIC,
            &pai_bus::Declaration::new("pai_msgs/MemoryAhead", 1, pai_bus::Kind::Latest),
            "memory",
        )
        .unwrap();
    for (state, ready) in [("recalling", false), ("ready", true), ("none", false)] {
        ahead
            .publish_json(
                pai_bus::monotonic_us(),
                &json!({"line": "voice-s1-4", "known": true, "state": state,
                    "entries": 1, "took_ms": null, "at_us": 1}),
            )
            .unwrap();
        assert_eq!(senses.ahead_ready(), ready, "{state}");
    }
}

#[test]
fn the_chat_door_takes_the_last_user_message_and_loopback_hosts() {
    let body = json!({"messages": [
        {"role": "user", "content": "first"},
        {"role": "assistant", "content": "x"},
        {"role": "user", "content": [{"type": "text", "text": "what is"}, {"type": "image_url"}, {"type": "text", "text": "this"}]}
    ]});
    assert_eq!(http::words_of(&body).as_deref(), Some("what is this"));
    assert_eq!(http::words_of(&json!({"messages": []})), None);
    for host in ["127.0.0.1:18454", "localhost", "[::1]:9", "LOCALHOST:1"] {
        assert!(http::loopback_host(host), "{host}");
    }
    for host in ["example.com", "10.0.0.2:18454", "127.0.0.1.example.com"] {
        assert!(!http::loopback_host(host), "{host}");
    }
}

/// One raw request to the chat door: its status line and its body.
async fn post(
    address: std::net::SocketAddr,
    host: &str,
    kind: &str,
    body: &str,
) -> (String, String) {
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nhost: {host}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_owned(), body.to_owned())
}

#[tokio::test]
async fn the_chat_door_streams_the_answer_as_the_voice_asks_for_it() {
    let (mind, model, kept) = lamp(vec![
        Turn::says(&["I am standing, ", "and the light is on."]),
        Turn::says(&[]).ending(End::Failed),
    ]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(http::serve_identifying(
        listener,
        mind,
        |_, _| caller::Caller::Service(caller::VOICE_UNIT.into()),
        false,
    ));
    let ask = json!({"model": MODEL_NAME, "stream": true, "messages": [{"role": "user", "content": "Are you up?"}]})
        .to_string();
    let (status, body) = post(address, "127.0.0.1", "application/json", &ask).await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    let data: Vec<&str> = body
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .collect();
    assert_eq!(data.last(), Some(&"[DONE]"));
    let chunks: Vec<Value> = data[..data.len() - 1]
        .iter()
        .map(|chunk| serde_json::from_str(chunk).unwrap())
        .collect();
    let text: String = chunks
        .iter()
        .filter_map(|chunk| chunk["choices"][0]["delta"]["content"].as_str())
        .collect();
    assert_eq!(text, "I am standing, and the light is on. ");
    assert_eq!(
        chunks.last().unwrap()["choices"][0]["finish_reason"],
        "stop"
    );
    assert_eq!(model.asked()[0].words, "Are you up?");
    assert!(
        kept.all()[0]
            .cause_id
            .starts_with(&format!("h-{}-", start_tag()))
    );
    // A model that fails before a word: a status the voice reads as the mind's failure.
    let (status, _) = post(address, "localhost:1", "application/json", &ask).await;
    assert_eq!(status, "HTTP/1.1 502 Bad Gateway");
    // A page's simple request, or a name rebound to loopback, never reaches the mind.
    let (status, _) = post(address, "127.0.0.1", "text/plain", &ask).await;
    assert_eq!(status, "HTTP/1.1 415 Unsupported Media Type");
    let (status, _) = post(address, "evil.example", "application/json", &ask).await;
    assert_eq!(status, "HTTP/1.1 403 Forbidden");
    let whole =
        json!({"stream": false, "messages": [{"role": "user", "content": "x"}]}).to_string();
    let (status, _) = post(address, "127.0.0.1", "application/json", &whole).await;
    assert_eq!(status, "HTTP/1.1 400 Bad Request");
    assert_eq!(
        model.asked().len(),
        2,
        "refused requests never reach the model"
    );
}

/// The mind's own chat client reads a streamed answer: here the mind's own door, as a model with
/// the same wire (the voice's second route reads it the same way), its words, then the end.
#[tokio::test]
async fn the_minds_chat_client_reads_a_streamed_answer() {
    use crate::model::{ChatModel, Model, Piece, Route};
    let (door, asked_door, _) = lamp(vec![Turn::says(&[
        "Hello, I am the lamp, ",
        "glad to help.",
    ])]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(http::serve_identifying(
        listener,
        door,
        |_, _| caller::Caller::Service(caller::VOICE_UNIT.into()),
        false,
    ));
    let route = Route {
        url: format!("http://{address}/v1/chat/completions"),
        model: MODEL_NAME.into(),
        extra: serde_json::Map::new(),
        deepseek: false,
    };
    let model = ChatModel::new(route, "local").unwrap();
    let mut pieces = model.ask(crate::model::Ask::line("be brief", "hello", vec![]));
    let mut text = String::new();
    loop {
        match pieces.recv().await.unwrap() {
            Piece::Text(piece) => text.push_str(&piece),
            Piece::Done => break,
            Piece::Failed(why) => panic!("{why}"),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(text, "Hello, I am the lamp, glad to help. ");
    assert_eq!(
        asked_door.asked()[0].words,
        "hello",
        "the last user message"
    );
    // A model that fails before a word is read as failed, with its status.
    let mut pieces = model.ask(crate::model::Ask::line("be brief", "again", vec![]));
    assert_eq!(
        pieces.recv().await,
        Some(Piece::Failed("status 502".into()))
    );
}

/// A service that hands a call on as text: the words before it are the answer's, and it has failed.
#[tokio::test]
async fn a_call_the_service_hands_on_as_text_is_never_words() {
    use crate::model::{CALL_AS_WORDS, ChatModel, Model, Piece, Route};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = [0; 4096];
        let _ = stream.read(&mut request).await.unwrap();
        let mut body = String::new();
        for text in [
            "One moment. <",
            "｜DSML｜invoke name=\"cancel_reminder\">",
            "399",
        ] {
            let chunk = json!({"choices": [{"delta": {"content": text}}]});
            body.push_str(&format!("data: {chunk}\n\n"));
        }
        body.push_str("data: [DONE]\n\n");
        let head =
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
        let _ = stream.write_all((head.to_owned() + &body).as_bytes()).await;
    });
    let route = Route {
        url: format!("http://{address}/v1/chat/completions"),
        model: MODEL_NAME.into(),
        extra: serde_json::Map::new(),
        deepseek: false,
    };
    let model = ChatModel::new(route, "local").unwrap();
    let mut pieces = model.ask(crate::model::Ask::line("be brief", "cancel it", vec![]));
    let mut came = Vec::new();
    while let Some(piece) = pieces.recv().await {
        came.push(piece);
    }
    assert_eq!(
        came,
        [
            Piece::Text("One moment. ".into()),
            Piece::Failed(CALL_AS_WORDS.into())
        ]
    );
}

#[test]
fn the_stream_reads_words_the_end_and_a_stop() {
    use crate::model::{Piece, data_piece};
    let words = r#"{"choices":[{"index":0,"delta":{"content":"Hi"},"finish_reason":null}]}"#;
    assert_eq!(data_piece(words), Some(Piece::Text("Hi".into())));
    let stop = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#;
    assert_eq!(data_piece(stop), Some(Piece::Done));
    assert_eq!(data_piece("[DONE]"), Some(Piece::Done));
    let role = r#"{"choices":[{"index":0,"delta":{"role":"assistant"}}]}"#;
    assert_eq!(data_piece(role), None);
    assert_eq!(data_piece("not json"), None);
}

/// The model is the one the voice's second route asks on a lamp, from the same settings file.
#[test]
fn the_settings_name_the_voices_fast_model() {
    use crate::model::{Settings, allowed_url};
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("credential");
    std::fs::write(&key, "relay-key\n").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let file = dir.path().join("second.json");
    // The product's file (deploy/product/settings/second.json), its key here.
    let product: Value =
        serde_json::from_str(include_str!("../../../deploy/product/settings/second.json")).unwrap();
    let mut settings = product.clone();
    settings["llm_credential_file"] = json!(key);
    std::fs::write(&file, settings.to_string()).unwrap();
    let read = Settings::read(&file).unwrap();
    let route = read.route().unwrap();
    assert_eq!(
        route.url,
        format!(
            "{}/v1/deepseek/chat/completions",
            product["llm_base_url"].as_str().unwrap()
        )
    );
    assert_eq!(route.model, crate::model::DEEPSEEK_MODEL);
    assert!(route.deepseek);
    assert_eq!(route.extra["thinking"], json!({"type": "disabled"}));
    assert_eq!(route.extra["temperature"], json!(0.3));
    assert_eq!(read.key().unwrap(), "relay-key");
    // Another chat: asked as configured, with its own fields, never overriding the request's.
    let other = json!({"llm_base_url": "http://127.0.0.1:7735/v1", "llm_model": "standin",
        "llm_credential_file": key, "llm_extra": {"top_p": 1, "model": "x"}, "tts_provider": "openai"});
    std::fs::write(&file, other.to_string()).unwrap();
    let route = Settings::read(&file).unwrap().route().unwrap();
    assert_eq!(route.url, "http://127.0.0.1:7735/v1/chat/completions");
    assert_eq!((route.model.as_str(), route.deepseek), ("standin", false));
    assert!(route.extra.get("model").is_none() && route.extra["top_p"] == 1);
    // A plain address off this machine, and a key others can read, are refused.
    let off =
        json!({"llm_base_url": "http://10.0.0.2/v1", "llm_model": "m", "llm_credential_file": key});
    std::fs::write(&file, off.to_string()).unwrap();
    assert!(Settings::read(&file).unwrap().route().is_err());
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(Settings::read(&file).unwrap().key().is_err());
    for url in [
        "https://x.example/v1",
        "http://127.0.0.1:1",
        "http://[::1]:2/v1",
    ] {
        assert!(allowed_url(url), "{url}");
    }
    for url in [
        "http://localhost:1",
        "http://u@127.0.0.1:1",
        "ftp://127.0.0.1",
        "http://127.0.0.1.example",
    ] {
        assert!(!allowed_url(url), "{url}");
    }
}

/// The voice's line with a place to turn reaches the talker, the newest one, from the voice's unit
/// alone (`VoiceCare::WRITERS`, contract 0.186), named here as the kernel names it on a lamp.
#[test]
fn on_the_bus_the_mind_keeps_the_voices_newest_care_line() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let as_voice = Arc::new(AtomicBool::new(true));
    let naming = Arc::clone(&as_voice);
    let told = bus
        .subscribe_from_naming(
            pai_msgs::VoiceCare::TOPIC,
            "mind_care",
            pai_msgs::VoiceCare::TYPE,
            pai_msgs::VoiceCare::WRITERS,
            Box::new(move |_| {
                let unit = if naming.load(Ordering::Acquire) {
                    "pai-voice.service"
                } else {
                    "pai-skills.service"
                };
                Some(pai_bus::caller::Caller {
                    pid: std::process::id(),
                    uid: 0,
                    unit: Some(unit.to_owned()),
                })
            }),
        )
        .unwrap();
    let senses = bus_door::BusSenses::new(bus.clone()).with_care(told);
    assert_eq!(senses.care(), None, "before the voice has said it");
    let declared = pai_msgs::VoiceCare::declaration();
    let mut out = bus
        .publisher_declared(pai_msgs::VoiceCare::TOPIC, &declared, "voice")
        .unwrap();
    let mut care = pai_msgs::VoiceCare {
        line: "You can call or text 988, any time.".into(),
        follows: false,
        said: false,
        still: false,
        at_us: 1,
    };
    for follows in [false, true] {
        care.follows = follows;
        out.publish_json(pai_bus::monotonic_us(), &care).unwrap();
        assert_eq!(senses.care(), Some(care.clone()));
    }
    as_voice.store(false, Ordering::Release);
    let other = pai_msgs::VoiceCare {
        line: "Another line.".into(),
        ..care.clone()
    };
    out.publish_json(pai_bus::monotonic_us(), &other).unwrap();
    assert_eq!(senses.care(), Some(care), "from the voice alone");
}

/// `mind/state` as `world/state` passes it on (contract 0.162), aware of this since `at_us`.
fn mind_aware(aware: &str, at_us: u64) -> Value {
    json!({"at_us": at_us, "thinking": true, "since_us": 1,
        "aware": {"at_us": at_us, "what": aware}})
}

/// The answer goes to the world as its words go to the voice (`talk/state`, contract 0.162), one
/// from a step told of a care turn's words marked so, and a forget takes the words out.
#[test]
fn on_the_bus_the_talk_says_what_it_is_answering_until_a_forget() {
    use pai_msgs::TalkState;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mind = Mind::new(
        Scripted::new(vec![Turn::says(&["Once a fox ", "found a lamp."])]),
        Arc::new(bus_door::BusSenses::new(bus.clone())),
        Arc::new(bus_door::BusDecisions::new(&bus).unwrap()),
        Stage::none(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut told = line("l-1", "tell me a story");
        told.care = true;
        hear(&mind, told).await;
        // Everything said before it has gone out.
        mind.published(None).await;
    });
    let said = || -> TalkState {
        let said = bus.latest(TalkState::TOPIC).unwrap().unwrap();
        said.parse::<TalkState>().unwrap()
    };
    let talk = said();
    assert_eq!(
        (talk.answers.as_deref(), talk.at_it),
        (Some("l-1"), false),
        "its last word is with the voice"
    );
    assert_eq!(talk.said.trim(), "Once a fox found a lamp.");
    assert_eq!(talk.withheld, Some(Withheld::Care));
    // A test names no sender, so on Linux, where a forget is taken from memory alone, none comes.
    if cfg!(not(target_os = "linux")) {
        use pai_msgs::MemoryForgot;
        let mut memory = bus
            .publisher_declared(MemoryForgot::TOPIC, &MemoryForgot::declaration(), "memory")
            .unwrap();
        memory
            .publish_json(crate::clock::now_us(), &json!({}))
            .unwrap();
        let by = std::time::Instant::now() + Duration::from_secs(10);
        while said().answers.is_some() {
            assert!(std::time::Instant::now() < by, "the words are still told");
            std::thread::sleep(Duration::from_millis(20));
            mind.talk_again();
        }
        assert_eq!(said().said, "");
    }
}

/// Nobody asks whom a line was said to for more lines than a reader's queue holds: of the last one it is still
/// known. By its id alone, as `pai-hear` gives a line no number; a stop was said to the lamp and gets no answer; and
/// nothing is known before it is settled.
#[test]
fn on_the_bus_what_came_in_a_quiet_spell_is_known_at_the_next_line() {
    use held::SaidTo;
    use pai_msgs::CallVerdict;
    // Far more than a queue holds, at a pace that a reader who reads as they come keeps up with.
    const LINES: u64 = 700;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    let kind = CallVerdict::declaration();
    let mut judge = bus
        .publisher_declared(CallVerdict::TOPIC, &kind, "mind")
        .unwrap();
    let mut says = |line: &str, more: Value| {
        let mut verdict = json!({"line": line, "at_us": clock::now_us(), "waited_ms": 0,
            "called": {"open": false}, "settled": true});
        let fields = more.as_object().unwrap().clone();
        verdict.as_object_mut().unwrap().extend(fields);
        let verdict: CallVerdict = serde_json::from_value(verdict).unwrap();
        assert_eq!(verdict.check(), Ok(()));
        judge.publish_json(clock::now_us(), &verdict).unwrap();
        std::thread::sleep(Duration::from_millis(5));
    };
    for n in 1..=LINES {
        says(&format!("l-{n}"), json!({}));
    }
    says("l-stop", json!({"kind": "stop"}));
    says("l-mine", json!({"called": {"open": true, "why": "for_me"}}));
    says("l-open", json!({"settled": false}));
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while senses.said_to("l-mine").is_none() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    let last = format!("l-{LINES}");
    let known = [&last, "l-stop", "l-mine", "l-open"].map(|line| senses.said_to(line));
    let want = [SaidTo::Others, SaidTo::ToHalt, SaidTo::TheLamp].map(Some);
    assert_eq!(known[..3], want);
    assert_eq!(known[3], None, "not settled");
}

/// A bus of its own under a short path: a socket's path must fit a Unix socket address.
fn bus_root() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("pmd")
        .tempdir_in("/tmp")
        .unwrap()
}

/// What a mind that is gone last said it looks up is there for the next one, past its life on the bus, until
/// that one says its own.
#[test]
fn the_next_mind_reads_what_the_last_one_still_looked_up() {
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    assert!(
        bus_door::talk_before(&bus).is_none(),
        "the lamp just started"
    );
    let looking = json!([{"line": "l-1", "since_us": 5}]);
    let long_ago = crate::clock::now_us() - 60_000_000;
    let said = json!({"at_us": long_ago, "at_it": false, "looking": looking});
    let one = bus_door::BusDecisions::new(&bus).unwrap();
    one.talk(&serde_json::from_value(said).unwrap());
    drop(one);
    let before = bus_door::talk_before(&bus).unwrap();
    assert_eq!(json!(before.looking), looking);
    let next = bus_door::BusDecisions::new(&bus).unwrap();
    next.talk(&serde_json::from_value(json!({"at_us": 9, "at_it": false})).unwrap());
    assert!(bus_door::talk_before(&bus).unwrap().looking.is_empty());
}

#[test]
fn between_decisions_the_mind_stays_listed_as_the_decisions_publisher() {
    // A short lease, so silence past it takes a moment, not seconds.
    let lease = Duration::from_millis(600);
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap().lease(lease);
    let decisions = Arc::new(bus_door::BusDecisions::new(&bus).unwrap());
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let alive = {
        let (decisions, stop) = (Arc::clone(&decisions), Arc::clone(&stop));
        std::thread::spawn(move || decisions.keep_alive(lease / 6, &stop))
    };
    let mind = Mind::new(
        Scripted::new(vec![Turn::says(&["Here."])]),
        Arc::new(Given {
            world: None,
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        }),
        decisions,
        Stage::none(),
    );
    // Listed before any decision, and still after a silence of more than two leases.
    std::thread::sleep(lease * 2 + lease / 2);
    assert_eq!(bus.publishers(DECISION_TOPIC).unwrap().len(), 1);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (decision, _) = runtime.block_on(hear(&mind, line("l-31", "there?")));
    assert!(decision.said);
    // And after the decision's own refresh has aged past the lease.
    std::thread::sleep(lease * 2 + lease / 2);
    let publishers = bus.publishers(DECISION_TOPIC).unwrap();
    assert_eq!(publishers.len(), 1);
    assert_eq!(publishers[0].name, bus_door::SOURCE);
    stop.store(true, Ordering::SeqCst);
    alive.join().unwrap();
}

/// A line as `pai-hear` tells it, with nothing of who said it: the talk has it with the face the eyes
/// saw saying it, from `world/state`, and so knows whose line it is.
#[test]
fn a_line_the_hearing_tells_has_the_face_the_world_saw_saying_it() {
    use pai_msgs::HearingLine;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    let mut hears = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
        .unwrap();
    let now = pai_bus::monotonic_us();
    let told = json!({"line": "l-5", "final": true, "called": {"open": false}, "start_us": now,
        "opened": "person", "words": "what did I plan for today"});
    hears.publish_json(now, &told).unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while senses.heard_line("l-5").is_none() {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(senses.heard_line("l-5").unwrap().face, None);

    let world = pai_bus::Declaration::new("pai_msgs/WorldState", 1, pai_bus::Kind::Latest);
    let mut sees = bus
        .publisher_declared(WORLD_TOPIC, &world, "world")
        .unwrap();
    let mut view = standing();
    view["happened"] = json!({"n": 1, "entries": [{"n": 1, "kind": "heard", "at_us": now,
        "since_us": now, "ref": "l-5",
        "heard": {"words": "what did I plan for today", "who": 0, "face": "f4", "faced": true}}]});
    sees.publish_json(now, &view).unwrap();
    let heard = senses.heard_line("l-5").unwrap();
    assert_eq!((heard.who, heard.face.as_deref()), (Some(0), Some("f4")));
    assert!(heard.faced);
}

#[test]
fn on_the_bus_the_mind_reads_the_world_view_and_publishes_its_decision() {
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let world = pai_bus::Declaration::new("pai_msgs/WorldState", 1, pai_bus::Kind::Latest);
    let mut out = bus
        .publisher_declared(WORLD_TOPIC, &world, "world")
        .unwrap();
    out.publish_json(pai_bus::monotonic_us(), &standing())
        .unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.world(), Some(standing()));
    // No memory on this bus: answered without it, never past its own limit (a loaded runner is slow to open a client).
    let started = std::time::Instant::now();
    assert!(senses.recall("l-12", "coffee").is_empty());
    assert!(started.elapsed() < Duration::from_secs(2));

    let mut decisions = bus
        .subscribe_typed(DECISION_TOPIC, "learn", DECISION_TYPE)
        .unwrap();
    let model = Scripted::new(vec![Turn::says(&["Standing tall."])]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(senses),
        Arc::new(bus_door::BusDecisions::new(&bus).unwrap()),
        Stage::none(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (decision, said) = runtime.block_on(hear(&mind, line("l-12", "standing?")));
    assert_eq!(said, ["Standing tall.", " "]);
    let message = decisions.recv(Duration::from_secs(2)).unwrap().unwrap();
    assert_eq!(
        message.json().unwrap(),
        serde_json::to_value(&decision).unwrap()
    );
    assert!(
        model.asked()[0]
            .system
            .contains(r#""conversation_open":true"#)
    );
}

/// A lamp with these actors.
fn acting(turns: Vec<Turn>, stage: Stage) -> (Arc<Mind>, Arc<Scripted>, Arc<Kept>, Arc<Stage>) {
    acting_in(standing(), turns, stage)
}

/// [`acting`], in this world view.
fn acting_in(
    world: Value,
    turns: Vec<Turn>,
    stage: Stage,
) -> (Arc<Mind>, Arc<Scripted>, Arc<Kept>, Arc<Stage>) {
    let model = Scripted::new(turns);
    let kept = Arc::new(Kept::default());
    let stage = Arc::new(stage);
    let senses = Given {
        world: Some(world),
        recalled: vec![],
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::new(model.clone(), Arc::new(senses), kept.clone(), stage.clone());
    (mind, model, kept, stage)
}

/// A running app's tool, called by the model for what the person said: the app is asked once, its
/// answer is worded, the round that words it can call nothing, and the decision names the app.
#[tokio::test]
async fn a_running_apps_tool_is_called_and_its_answer_worded() {
    let stage = Stage {
        apps: Some(app_tools::tests::played(Ok(
            json!({"saved": "three days a week"}),
        ))),
        ..Stage::default()
    };
    let (mind, model, kept, stage) = acting(
        vec![
            Turn::says(&[]).calling("gym_coach_set_plan", json!({"days": 3})),
            Turn::says(&["Three days a week it is."]),
        ],
        stage,
    );
    let (_, out) = hear(&mind, line("l-74", "I want to train three days a week")).await;
    assert_eq!(out.concat().trim(), "Three days a week it is.");
    let asked = model.asked();
    assert!(
        asked[0]
            .tools
            .iter()
            .any(|tool| tool == "gym_coach_set_plan")
    );
    assert!(asked[1].tools.is_empty());
    let told = asked[1].messages.last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(told.contains("From the app Gym Coach"), "{told}");
    assert!(told.contains("three days a week"), "{told}");
    let calls = stage.apps.as_ref().unwrap().asked.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1, json!({"days": 3}));
    let acts = kept.all().last().unwrap().acts.clone();
    assert_eq!(
        acts,
        [Act::new("apps", "call", Some("gym-coach".to_owned()))]
    );
}

fn volume_down() -> Value {
    json!({"name": acts::SET_SETTING, "description": pai_msgs::Setting::description(),
           "parameters": pai_msgs::Setting::parameters()})
}

fn quieter_asked() -> Value {
    json!({"name": "volume", "value": "quieter"})
}

#[tokio::test]
async fn a_setting_is_changed_by_its_owner_and_its_outcome_worded() {
    let stage = Stage {
        settings: vec![volume_down()],
        ..Stage::default()
    }
    .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"volume": 40}})))
    .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None);
    // No words before the act: what it came to is worded in a second call.
    let (mind, model, kept, stage) = acting(
        vec![
            Turn::says(&[]).calling("set_setting", quieter_asked()),
            Turn::says(&["It is quieter now."]),
        ],
        stage,
    );
    let (decision, out) = hear(&mind, line("l-20", "a bit quieter")).await;
    assert_eq!(out, ["It is quieter now.", " "]);
    assert_eq!(
        stage.asked(),
        [(
            "act/call",
            format!("{}-a1", decision.id),
            act_asked(
                &format!("{}-a1", decision.id),
                "l-20",
                "call",
                "set_setting",
                quieter_asked()
            )
        )]
    );
    assert_eq!(
        decision.acts,
        [Act::new(
            "voice",
            "set_setting",
            Some("volume.quieter".into())
        )]
    );
    assert!(decision.said && decision.quiet.is_none());
    // Its first words came after the act: said once, whole.
    assert_eq!(kept.all(), std::slice::from_ref(&decision));
    let asked = model.asked();
    assert_eq!(
        asked.len(),
        2,
        "one round to act, one that calls nothing more"
    );
    assert_eq!(
        asked[0].tools,
        [
            "act",
            "run_skill",
            "set_pose",
            "stop",
            "remember",
            "from_now_on",
            "not_any_more",
            "correct",
            "forget",
            "look",
            "go_to_sleep",
            "set_setting",
            search::NAME,
            status::NAME,
            crate::remembered::RECALL,
            crate::time::THERE,
            crate::time::CALENDAR,
            acts::FORGET_ME,
            see::NAME
        ]
    );
    assert_eq!(asked[1].tools, asked[0].tools, "it may call again");
    let told = asked[1].messages.last().unwrap();
    assert_eq!(told["role"], "tool");
    assert_eq!(told["tool_call_id"], "call-0");
    let result: Value = serde_json::from_str(told["content"].as_str().unwrap()).unwrap();
    // Done, as its outcome says.
    assert_eq!(
        result,
        json!({"ok": true, "result": {"volume": 40}, "state": "done"})
    );
    assert_eq!(
        asked[1].messages[2]["tool_calls"][0]["function"]["name"],
        "set_setting"
    );
}

/// What a person asks about their own face goes the same way (contract 0.202): no name stands in the
/// decision, and a program's note asks neither.
#[tokio::test]
async fn a_person_has_their_own_face_learned_and_forgotten() {
    let lamp = || {
        Stage {
            settings: acts::settings(),
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true})))
        .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None)
    };
    let turns = |name: &str, args: &Value| {
        vec![
            Turn::says(&[]).calling(name, args.clone()),
            Turn::says(&["Okay."]),
        ]
    };
    for (name, args) in [
        (
            acts::REMEMBER_FACE,
            json!({"name": "Anna Lee", "said": "I'm Anna Lee."}),
        ),
        (acts::FORGET_FACE, json!({})),
        (acts::KEEP_PHOTO_FACE, json!({"keep": false})),
    ] {
        let (mind, _, _, stage) = acting(turns(name, &args), lamp());
        let (decision, _) = hear(&mind, line("l-1", "my face, please")).await;
        let asked = stage.asked();
        assert_eq!(asked.len(), 1, "{name}");
        assert_eq!(asked[0].2["action"]["what"], name);
        assert_eq!(decision.acts, [Act::new("actions", name, None)]);
        let (mind, model, _, stage) = acting(turns(name, &args), lamp());
        hear(&mind, note("l-2", "Say: hello.")).await;
        assert!(stage.asked().is_empty(), "{name}");
        assert!(!model.asked()[0].tools.contains(&name.to_owned()));
    }
    // A name for whom to forget is never sent on: it is whoever asks.
    let (mind, model, _, stage) =
        acting(turns(acts::FORGET_FACE, &json!({"name": "Anna"})), lamp());
    hear(&mind, line("l-3", "forget Anna's face")).await;
    assert!(stage.asked().is_empty());
    assert_eq!(
        told_of(&model)[0],
        json!({"ok": false, "state": "not_done", "why": "args_not_facts"})
    );
}

/// A setting that was refused is told as not done, with why and what it still is, and the words come
/// after. So is one whose answer nobody has.
#[tokio::test]
async fn a_refused_setting_is_told_as_not_done_with_what_it_still_is() {
    let still = json!({"name": "language", "value": "es"});
    let turns = || {
        let args = json!({"name": "language", "value": "en"});
        vec![
            Turn::says(&[]).calling(acts::SET_SETTING, args),
            Turn::says(&["That didn't work."]),
        ]
    };
    let lamp = |reply: Result<Value, String>| {
        Stage {
            settings: acts::settings(),
            ..Stage::default()
        }
        .answering(ACT_CALL, reply)
    };
    let refused = json!({"ok": false, "why": "not_kept", "result": still});
    let (mind, model, _, _) = acting(turns(), lamp(Ok(refused)));
    let (_, out) = hear(&mind, line("l-1", "speak English from now on")).await;
    assert_eq!(
        told_of(&model)[0],
        json!({"ok": false, "state": "not_done", "why": "not_kept", "result": still})
    );
    assert_eq!(out, ["That didn't work.", " "]);
    let unsure = json!({"ok": false, "why": "not_confirmed"});
    for reply in [Ok(unsure), Err("no_answer".to_owned())] {
        let (mind, model, _, _) = acting(turns(), lamp(reply));
        hear(&mind, line("l-1", "speak English from now on")).await;
        assert_eq!(told_of(&model)[0]["state"], "not_done");
    }
}

/// The other settings go the same way, a value that isn't one is never asked for, and a program's
/// note can't change any (contract 0.167).
#[tokio::test]
async fn a_setting_is_asked_for_by_its_name_and_a_value_it_takes() {
    let lamp = || {
        Stage {
            settings: acts::settings(),
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true})))
        .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None)
    };
    let turns = |name: &str, value: &str| {
        let args = json!({"name": name, "value": value});
        vec![
            Turn::says(&[]).calling(acts::SET_SETTING, args),
            Turn::says(&["Okay."]),
        ]
    };
    for (name, value) in [
        ("usage_reports", "off"),
        ("watching_desk", "off"),
        ("speech_speed", "slow"),
        ("speech_speed", "fast"),
        ("speech_speed", "normal"),
        ("language", "es"),
    ] {
        let (mind, _, _, stage) = acting(turns(name, value), lamp());
        let (decision, _) = hear(&mind, line("l-1", "stop that")).await;
        let asked = stage.asked();
        assert_eq!(asked.len(), 1);
        assert_eq!(
            asked[0].2["action"]["args"],
            json!({"name": name, "value": value})
        );
        let set = Some(format!("{name}.{value}"));
        assert_eq!(decision.acts, [Act::new("actions", "set_setting", set)]);
    }
    // A name isn't a code: the decision is told without it, and not lost whole.
    let voices = pai_msgs::SETTINGS.iter().find(|one| one.name == "voice");
    let voice = voices.expect("the voices").words[0];
    for (name, value) in [("voice", voice), ("work_goes_to", "codex on office")] {
        let (mind, _, _, stage) = acting(turns(name, value), lamp());
        let (decision, _) = hear(&mind, line("l-1", "use that one")).await;
        assert_eq!(stage.asked()[0].2["action"]["args"]["value"], value);
        let [act] = &decision.acts[..] else {
            panic!("{decision:?}");
        };
        assert_eq!(act.setting.as_deref(), Some(name));
    }
    // Only the person can turn the reports on: asked for, it is told so and asked of nobody.
    for (value, why) in [("on", acts::IN_THE_APP), ("maybe", "unknown_setting")] {
        let (mind, model, _, stage) = acting(turns("usage_reports", value), lamp());
        hear(&mind, line("l-2", "send them again")).await;
        assert!(stage.asked().is_empty());
        assert_eq!(told_of(&model)[0], acts::not_taken(why));
    }
    let (mind, model, _, stage) = acting(turns("usage_reports", "off"), lamp());
    hear(&mind, note("l-3", "Say: stop the reports.")).await;
    assert!(stage.asked().is_empty());
    assert!(!model.asked()[0].tools.contains(&"set_setting".to_owned()));
}

/// The talk is told which of its settings are on, so "stop watching my desk" is a setting to change
/// and not only something to agree to. A program's note, which can change none, isn't.
#[tokio::test]
async fn a_persons_line_is_told_which_settings_are_on() {
    struct Set(Vec<(&'static str, bool)>);
    impl Senses for Set {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn set_now(&self) -> Vec<(&'static str, bool)> {
            self.0.clone()
        }
    }
    let told = "Your settings now: watching_desk is on, usage_reports is off. Only set_setting changes one.";
    let set = vec![(pai_msgs::WATCHING_DESK, true), (pai_msgs::REPORTS, false)];
    for (senses, heard, there) in [
        (Set(set.clone()), line("l-1", "stop watching my desk"), true),
        (Set(set), note("l-2", "Say: the wash is done."), false),
        // Nobody says how they are: nothing is told.
        (Set(Vec::new()), line("l-3", "stop watching my desk"), false),
    ] {
        let model = Scripted::new(vec![Turn::says(&["Okay."])]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(senses),
            Arc::new(Kept::default()),
            Stage::none(),
        );
        hear(&mind, heard).await;
        let system = model.asked()[0].system.clone();
        assert_eq!(system.contains(told), there, "{system}");
        assert_eq!(system.contains("Your settings now"), there, "{system}");
    }
}

/// The picture they ask for with their own words is asked of the eyes as theirs, also while it doesn't watch.
#[tokio::test]
async fn a_person_who_asks_has_a_picture_while_it_does_not_watch() {
    struct Unwatched(std::sync::Mutex<Vec<bool>>);
    impl Senses for Unwatched {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn set_now(&self) -> Vec<(&'static str, bool)> {
            vec![(pai_msgs::WATCHING_DESK, false)]
        }
        fn see(&self, _: u64, they_asked: bool) -> Result<see::Seen, &'static str> {
            self.0.lock().unwrap().push(they_asked);
            Err(see::why::NONE)
        }
    }
    let model = Scripted::new(vec![
        Turn::says(&[""]).calling(see::NAME, json!({"say": "Let me look."})),
        Turn::says(&["I can't see it."]),
    ]);
    let senses = Arc::new(Unwatched(std::sync::Mutex::default()));
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), senses.clone(), kept, Stage::none());
    hear(&mind, line("l-1", "is my mouse black or white?")).await;
    assert_eq!(*senses.0.lock().unwrap(), [true]);
}

/// Each setting is told as its own program says it, and none that no program says.
#[test]
fn on_the_bus_the_mind_reads_which_settings_are_on() {
    use pai_msgs::{ConsentState, REPORTS, ReportsState, WATCHING_DESK};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.set_now(), [], "nobody has said any");
    let mut cloud = bus
        .publisher_declared(ReportsState::TOPIC, &ReportsState::declaration(), "cloud")
        .unwrap();
    for share in [true, false] {
        let state = ReportsState {
            share,
            ..ReportsState::default()
        };
        cloud.publish_json(pai_bus::monotonic_us(), &state).unwrap();
        assert_eq!(senses.set_now(), [(REPORTS, share)]);
    }
    let mut voice = bus
        .publisher_declared(ConsentState::TOPIC, &ConsentState::declaration(), "voice")
        .unwrap();
    for looks in [true, false] {
        let mut yes = ConsentState::default();
        yes.seen_activity.allowed = looks;
        voice.publish_json(pai_bus::monotonic_us(), &yes).unwrap();
        let both = [(WATCHING_DESK, looks), (REPORTS, false)];
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while senses.set_now() != both && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(senses.set_now(), both);
    }
}

/// Words before its acts, and every act did what was asked: those words were the answer, and
/// the second call, which would only say it again, goes (the Dec 22 build, piece 14). The
/// decision is still said at the first words and again, whole, once it acted.
#[tokio::test]
async fn words_before_acts_that_all_did_are_the_whole_answer_in_one_call() {
    let stage = Stage {
        settings: vec![volume_down()],
        ..Stage::default()
    }
    .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"volume": 40}})))
    .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None);
    let (mind, model, kept, _) = acting(
        vec![
            Turn::says(&["Sure, a little quieter."]).calling("set_setting", quieter_asked()),
            Turn::says(&["It is quieter now."]),
        ],
        stage,
    );
    let (decision, out) = hear(&mind, line("l-24", "a bit quieter")).await;
    assert_eq!(out, ["Sure, a little quieter.", " "]);
    assert_eq!(model.asked().len(), 1, "one call: nothing was left to word");
    assert_eq!(
        decision.acts,
        [Act::new(
            "voice",
            "set_setting",
            Some("volume.quieter".into())
        )]
    );
    assert!(decision.said && decision.quiet.is_none());
    let told = kept.all();
    assert_eq!(told.len(), 2);
    assert_eq!(
        (told[0].id.as_str(), told[0].said, told[0].acts.len()),
        (decision.id.as_str(), true, 0)
    );
    assert_eq!(told[1], decision);
}

/// Words before its acts, but an act that didn't do what was asked: failed, or found already so,
/// or a read whose result is the answer. Each is worded in the second call, spaced from the words
/// before it.
#[tokio::test]
async fn words_before_an_act_that_did_not_do_it_are_followed_by_a_second_call() {
    let quieter = || json!({"ok": true, "result": {"volume": 40}});
    let already =
        || json!({"ok": true, "result": {"result": "It is already quiet.", "already": true}});
    for (reply, went, name) in [
        (quieter(), Some((Went::Failed, None)), "failed"),
        (
            already(),
            Some((Went::Did, Some(Effect::Already))),
            "already so",
        ),
        (quieter(), None, "no outcome yet"),
    ] {
        let mut stage = Stage {
            settings: vec![volume_down()],
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(reply));
        if let Some((went, effect)) = went {
            stage = (stage.ending(ACT_CALL, Duration::from_millis(5), went, None))
                .having_changed(effect);
        }
        let (mind, model, _, _) = acting(
            vec![
                Turn::says(&["Sure."]).calling("set_setting", quieter_asked()),
                Turn::says(&["Hm."]),
            ],
            stage,
        );
        let (_, out) = hear(&mind, line("l-25", "a bit quieter")).await;
        // The words after the acts are spaced from those before them.
        assert_eq!(out, ["Sure.", " ", "Hm.", " "], "{name}");
        assert_eq!(model.asked().len(), 2, "{name}: worded in a second call");
        // With no end nobody knows whether it was done, and it is told so.
        let maybe = told_of_acts(&model)[0]["ok"] == "maybe";
        assert_eq!(maybe, went.is_none(), "{name}");
    }
}

/// "Make it green for a minute": the ring shines, and its end comes as it goes out. Told as if nobody knew whether it
/// was lit, it would say so under a green light (Reviewer 5, 27 Dec). Not a word of it from the ring, nobody knows.
#[tokio::test]
async fn a_light_for_a_while_that_shines_has_begun() {
    for shines in [true, false] {
        let stage = Stage {
            settings: acts::settings(),
            begins: shines,
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"ok": true}})));
        let green = json!({"to": "green", "seconds": 60});
        let turns = vec![
            Turn::says(&["Green for a minute."]).calling("light", green),
            Turn::says(&["Hm."]),
        ];
        let (mind, model, _, _) = acting(turns, stage);
        hear(&mind, line("l-26", "make it green for a minute")).await;
        let told = told_of_acts(&model)[0].clone();
        assert_eq!(told["state"] == "started", shines, "{told}");
        assert_eq!(told["ok"] == "maybe", !shines, "{told}");
    }
}

#[test]
fn only_the_owner_is_offered_their_skills_words_beside_the_installed_functions() {
    let catalog = json!({
        "tools": [{"name": "made_spare", "description": "An installed tool."}],
        "skills": {"made_spare": "ordinary"},
        "made_asks": {"desk-glow": ["desk glow on"], "spare": [], "tech-news": [],
                      "bad name": [], "bad-data": [1], "volume": []}
    });
    let settings = [json!({"name": "made_volume"})];
    let guest = acts::skills_for(&catalog, &settings, false);
    assert_eq!(guest, acts::skill_functions(&catalog, &settings));
    let owner = acts::skills_for(&catalog, &settings, true);
    let names: Vec<_> = owner.iter().map(|f| f.skill.as_str()).collect();
    assert_eq!(names, ["ordinary", "desk-glow", "tech-news"]);
    assert!(owner[1].declared.to_string().contains("desk glow on"));
    assert!(owner[2].declared.to_string().contains("tech-news"));
    let call = Call {
        id: "lamp-1".into(),
        name: "made_desk_glow".into(),
        args: json!({"skill": "spare", "at_its_time": true, "on": "other"}),
    };
    assert_eq!(acts::as_run(call.clone(), &guest).name, call.name);
    let run = acts::as_run(call, &owner);
    assert_eq!(run.name, acts::RUN_SKILL);
    assert_eq!(run.args, json!({"skill": "desk-glow", "args": {}}));
}

#[tokio::test]
async fn a_made_skill_is_offered_for_the_owners_line_and_runs_through_the_skill_service() {
    for owner in [false, true] {
        let stage = Arc::new(
            Stage {
                skills: json!({"made_asks": {"desk-glow": ["desk glow on"]}}),
                ..Stage::default()
            }
            .answering(SKILLS_RUN, Ok(json!({"accepted": true}))),
        );
        let mut turn = Turn::says(&["Okay."]);
        if owner {
            turn = turn.calling("made_desk_glow", json!({}));
        }
        let model = Scripted::new(vec![turn]);
        let senses = Arc::new(Remembers {
            owner,
            ..Remembers::default()
        });
        let mind = Mind::new(
            model.clone(),
            senses,
            Arc::new(Kept::default()),
            stage.clone(),
        );
        hear(&mind, from("7", "Desk glow on.")).await;
        assert_eq!(
            model.asked()[0]
                .tools
                .iter()
                .any(|name| name == "made_desk_glow"),
            owner
        );
        let asked = stage.asked();
        let runs: Vec<_> = asked
            .iter()
            .filter(|(name, ..)| *name == SKILLS_RUN.name)
            .collect();
        assert_eq!(runs.len(), usize::from(owner), "{asked:?}");
        if owner {
            assert_eq!(runs[0].2["action"]["what"], "desk-glow");
        }
    }
}

/// blue's ask on #12464: a developer's skill, whose name nobody told the model, is offered by what it
/// is for, and runs by its own name with the choice made. The lamp's own function for a move and
/// the stand stay the ones offered, and a function that runs no skill isn't offered.
#[tokio::test]
async fn an_installed_skill_is_offered_by_what_it_is_for_and_run_by_its_name() {
    let tool = |name: &str, about: &str| json!({"name": name, "description": about});
    let mut pep = tool("give_pep_talk", "When someone needs cheering on.");
    pep["parameters"] = json!({"type": "object", "properties":
        {"mood": {"type": "string", "enum": ["gentle", "loud"]}}});
    let stage = Stage {
        settings: vec![volume_down()],
        skills: json!({
            "tools": [pep, tool("move_lamp", "a move"), tool("set_pose", "the stand"),
                      tool("set_setting", "a copy"), tool("wellbeing_nudges", "snooze them")],
            "skills": {"give_pep_talk": "pep-talk", "move_lamp": "move", "set_pose": "pose",
                       "set_setting": "quiet-now"},
        }),
        ..Stage::default()
    }
    .answering(SKILLS_RUN, Ok(json!({"accepted": true})));
    let (mind, model, _, stage) = acting(
        vec![Turn::says(&["You've got this!"]).calling("give_pep_talk", json!({"mood": "loud"}))],
        stage,
    );
    let (decision, _) = hear(&mind, line("l-70", "cheer me on")).await;
    assert_eq!(
        decision.acts,
        [Act::new("skills", "run", Some("pep-talk".into()))]
    );
    let asked = stage.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].2["action"]["what"], "pep-talk");
    assert_eq!(asked[0].2["action"]["args"], json!({"mood": "loud"}));
    let asked = model.asked();
    let offered: Vec<&str> = asked[0].tools.iter().map(String::as_str).collect();
    assert_eq!(
        offered
            .iter()
            .filter(|name| **name == "set_setting")
            .count(),
        1
    );
    assert_eq!(
        offered.iter().filter(|name| **name == "set_pose").count(),
        1
    );
    assert!(offered.contains(&"give_pep_talk"), "{offered:?}");
    for left_out in ["move_lamp", "wellbeing_nudges", "run_skill"] {
        assert!(!offered.contains(&left_out), "{left_out} in {offered:?}");
    }
}

/// With nothing said before the call, the model words what came of it: it is told its own call
/// back by the name it was offered.
#[tokio::test]
async fn an_installed_skills_call_is_told_back_by_the_name_it_was_offered() {
    let stage = Stage {
        skills: json!({
            "tools": [{"name": "give_pep_talk", "description": "When someone needs cheering on."}],
            "skills": {"give_pep_talk": "pep-talk"},
        }),
        ..Stage::default()
    }
    .answering(SKILLS_RUN, Ok(json!({"accepted": true})));
    let (mind, model, ..) = acting(
        vec![
            Turn::says(&[]).calling("give_pep_talk", json!({})),
            Turn::says(&["Here goes."]),
        ],
        stage,
    );
    hear(&mind, line("l-71", "cheer me on")).await;
    let asked = model.asked();
    assert_eq!(asked.len(), 2);
    let told = asked[1]
        .messages
        .iter()
        .find(|message| message["tool_calls"].is_array())
        .unwrap();
    assert_eq!(told["tool_calls"][0]["function"]["name"], "give_pep_talk");
    assert!(told["content"].is_null(), "it said nothing as it called");
}

/// A skill whose answer is its note ("what can you do?") gives the note back, and it is worded
/// even after a first word was heard and the run is done: that word was not the answer.
#[tokio::test]
async fn a_skills_note_is_worded_by_the_talker() {
    let stage = Stage {
        skills: json!({
            "tools": [{"name": "lamp_help", "description": "How to use this lamp."}],
            "skills": {"lamp_help": "faq"},
        }),
        ..Stage::default()
    }
    .answering(
        SKILLS_RUN,
        Ok(json!({"accepted": true, "next": "Answer from these notes: it dances."})),
    )
    .ending(SKILLS_RUN, Duration::ZERO, Went::Did, None);
    let (mind, model, ..) = acting(
        vec![
            Turn::says(&["Ooh, lots."]).calling("lamp_help", json!({})),
            Turn::says(&["I can dance!"]),
        ],
        stage,
    );
    let (_, out) = hear(&mind, line("l-72", "what can you do")).await;
    assert_eq!(out.concat().trim(), "Ooh, lots. I can dance!");
    let asked = model.asked();
    assert_eq!(asked.len(), 2);
    let told = asked[1].messages.last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(told.contains("it dances"), "{told}");
}

/// "Which agent runs on you?" by way of the FAQ: its page says that it is read with `status`, and the
/// answer that words the page can still read it.
#[tokio::test]
async fn the_faqs_page_sends_it_to_its_own_settings_in_the_same_answer() {
    let page = include_str!("../../../../skills/faq/knowledge.md");
    let agent = page.split("\n## ").find(|part| part.starts_with("agent\n"));
    let stage = Stage {
        skills: json!({
            "tools": [{"name": "lamp_help", "description": "How to use this lamp."}],
            "skills": {"lamp_help": "faq"},
        }),
        ..Stage::default()
    }
    .answering(
        SKILLS_RUN,
        Ok(json!({"accepted": true, "next": agent.unwrap()})),
    )
    .ending(SKILLS_RUN, Duration::ZERO, Went::Did, None);
    let (mind, model, ..) = acting(
        vec![
            Turn::says(&[]).calling("lamp_help", json!({"topic": "agent"})),
            Turn::says(&[]).calling(status::NAME, json!({"of": status::YOURSELF})),
            Turn::says(&["Hermes."]),
        ],
        stage,
    );
    let (_, out) = hear(&mind, line("l-74", "which agent runs on you")).await;
    assert_eq!(out.concat().trim(), "Hermes.");
    let asked = model.asked();
    assert_eq!(asked.len(), 3);
    assert!(asked[1].tools.iter().any(|tool| tool == status::NAME));
    let told = asked[1].messages.last().unwrap()["content"].to_string();
    assert!(told.contains("I read with status, of yourself"), "{told}");
}

/// A developer's skill that lights for half a minute beside its note, with nothing said yet: the
/// note is worded without waiting for the skill to end.
#[tokio::test]
async fn a_note_beside_a_long_skill_is_worded_without_waiting_for_its_end() {
    let stage = Stage {
        skills: json!({
            "tools": [{"name": "pep_talk", "description": "A pep talk."}],
            "skills": {"pep_talk": "pep-talk"},
        }),
        ..Stage::default()
    }
    .answering(
        SKILLS_RUN,
        Ok(json!({"accepted": true, "next": "Give a short pep talk."})),
    );
    let (mind, model, ..) = acting(
        vec![
            Turn::says(&[]).calling("pep_talk", json!({})),
            Turn::says(&["You've got this."]),
        ],
        stage,
    );
    let from = std::time::Instant::now();
    let (_, out) = hear(&mind, line("l-73", "give me a pep talk")).await;
    assert!(
        from.elapsed() < Duration::from_millis(1_200),
        "{:?}",
        from.elapsed()
    );
    assert_eq!(out.concat().trim(), "You've got this.");
    let asked = model.asked();
    let told = asked[1].messages.last().unwrap()["content"]
        .as_str()
        .unwrap();
    assert!(told.contains("short pep talk"), "{told}");
}

/// The list is read from the folder given at the start, each time: a skill installed since is
/// there on the next line. No file there, one too long or a link, and there is no list; and a
/// path said on the bus is not followed.
#[test]
fn the_installed_skills_are_read_from_their_own_folder_alone() {
    use acts::Actors;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("tools.json");
    let actors = acts::BusActors::with_outcomes(bus.clone(), Arc::default())
        .with_skills(folder.path().to_owned());
    let list = |name: &str| json!({"tools": [{"name": name}], "skills": {name: name}});
    let elsewhere = tempfile::tempdir().unwrap();
    let other = elsewhere.path().join("tools.json");
    std::fs::write(&other, list("not_ours").to_string()).unwrap();
    bus.publisher_declared(
        pai_msgs::SkillTools::TOPIC,
        &pai_msgs::SkillTools::declaration(),
        "skills",
    )
    .unwrap()
    .publish_json(
        1,
        &pai_msgs::SkillTools {
            file: other.to_string_lossy().into_owned(),
        },
    )
    .unwrap();
    assert_eq!(actors.skills(), Value::Null);
    for name in ["dance", "give_pep_talk"] {
        std::fs::write(&file, list(name).to_string()).unwrap();
        assert_eq!(actors.skills(), list(name));
    }
    std::fs::write(&file, vec![b' '; 70_000]).unwrap();
    assert_eq!(actors.skills(), Value::Null);
    std::fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&other, &file).unwrap();
    assert_eq!(actors.skills(), Value::Null);
}

/// Words heard before a motion that is still under way at the bound were the answer: the move is
/// not spoken of twice. One that failed is still worded.
#[tokio::test]
async fn words_before_a_motion_under_way_are_not_said_again() {
    for (went, heard, calls) in [
        (None, vec!["Like this!", " "], 1),
        (Some(Went::Failed), vec!["Like this!", " ", "Hm.", " "], 2),
    ] {
        let mut stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
        if let Some(went) = went {
            stage = stage.ending(BODY_MOVE, Duration::from_millis(5), went, None);
        }
        let (mind, model, _, _) = acting(
            vec![
                Turn::says(&["Like this!"]).calling(acts::ACT, json!({"name": "happy_wiggle"})),
                Turn::says(&["Hm."]),
            ],
            stage,
        );
        let (_, out) = hear(&mind, line("l-26", "do a happy wiggle")).await;
        assert_eq!(out, heard, "{went:?}");
        assert_eq!(model.asked().len(), calls, "{went:?}");
    }
}

#[test]
fn only_acts_that_all_did_and_changed_something_leave_nothing_to_word() {
    let done = json!({"ok": true, "state": "done"});
    assert!(acts::all_did(&[done.clone(), done.clone()]));
    assert!(!acts::all_did(&[]), "no acts: the round had none to skip");
    for not_done in [
        json!({"ok": false, "state": "failed", "why": "failed"}),
        json!({"ok": true, "state": "started"}),
        json!({"ok": true, "state": "done", "effect": "already"}),
        json!({"ok": true, "state": "done", "effect": "partly"}),
        json!({"ok": true, "state": "done", "effect": "nothing"}),
        // A read or a search: taken, with a result to word, and no outcome.
        json!({"ok": true, "result": {"reminders": []}}),
        json!({"ok": false, "state": "not_done", "why": "held"}),
    ] {
        assert!(
            !acts::all_did(&[done.clone(), not_done.clone()]),
            "{not_done}"
        );
    }
}

/// A lamp whose stream is aware of something: the talker is told it, after the moment.
struct Aware(Option<&'static str>);

impl Senses for Aware {
    fn world(&self) -> Option<Value> {
        let mut world = standing();
        if let Some(aware) = self.0 {
            world["signals"]["mind"] = mind_aware(aware, clock::now_us());
        }
        Some(world)
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn own_lines(&self) -> Vec<Own> {
        vec![Own {
            ago: Duration::from_secs(5),
            theirs: false,
            by: Sayer::default(),
            text: "What kind?".to_owned(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        }]
    }
}

#[tokio::test]
async fn the_talker_is_told_what_the_stream_is_aware_of() {
    for aware in [Some("Sam came in with a coffee and looked tired."), None] {
        let model = Scripted::new(vec![Turn::says(&["Morning."])]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(Aware(aware)),
            Arc::new(Kept::default()),
            Stage::none(),
        );
        hear(&mind, line("l-26", "morning")).await;
        let system = &model.asked()[0].system;
        assert!(
            system.contains("\n- 5 s ago, you asked: \"What kind?\""),
            "{system}"
        );
        // With no step it is told that it sees nothing yet, or it makes up what it is asked about.
        let told = format!(
            "from your own stream of thought (yours, not the person's):\n{}{}",
            aware.map_or(SEES_NOTHING.to_owned(), |aware| format!(
                "0 s ago: {aware}\n{SEES_NOTHING}"
            )),
            who_note("l-26", None, None, None)
        );
        let told = format!(
            "{told}{}",
            care::note(false, Some(&mind.place_told()), true)
        );
        assert!(system.contains(&told), "{system}");
    }
}

/// A line broken off just as its last word ended was heard whole: it isn't cut, whatever the voice calls it
/// (Reviewer 6 on #12964: a yes said right then was taken as one to the line before).
#[test]
fn a_line_heard_to_its_last_letter_is_not_cut() {
    use pai_msgs::{RobotOutcome, SaidLine};
    for (heard, cut) in [(22, false), (21, true)] {
        let root = bus_root();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let senses = bus_door::BusSenses::new(bus.clone());
        assert_eq!(senses.own_lines(), []);
        let mut voice = bus
            .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
            .unwrap();
        let mut ends = pai_ipc::act_ends::ActEnds::on(&bus, "voice").unwrap();
        let line = json!({"text": "One day. Then a whale came.", "by": "lamp", "source": "reply",
            "cut": true, "ask": "d-1-s1"});
        voice.publish_json(crate::clock::now_us(), &line).unwrap();
        let end = json!({"ask": "d-1-s1", "cause": "d-1", "who": "voice", "what": "say",
            "outcome": "cut", "why": "cancelled", "by": "pai-act", "at_us": 1, "took_ms": 900,
            "heard": heard});
        let end: RobotOutcome = serde_json::from_value(end).unwrap();
        ends.tell(crate::clock::now_us(), &end).unwrap();
        let own = senses.own_lines();
        assert_eq!((own.len(), own[0].cut), (1, cut), "{own:?}");
    }
}

/// The lamp's own last lines, each with how long ago, reach the talker (the product owner heard
/// one question four times, 23 Dec), and a forget in memory lets them go.
#[test]
fn the_talker_is_told_what_the_lamp_said_and_when_until_a_forget() {
    use pai_msgs::{MemoryForgot, RobotOutcome, SaidLine};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.own_lines(), []);
    assert_eq!(lately::note(&[], &lately::Told::default()), "");
    let mut voice = bus
        .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
        .unwrap();
    // A new runner can have less than two minutes on its monotonic clock.
    let mut say = |text: &str, cut: bool, ago_s: u64| {
        let line = json!({"text": text, "by": "lamp", "source": "reply", "cut": cut});
        let at_us = crate::clock::now_us().saturating_sub(ago_s * 1_000_000);
        voice.publish_json(at_us, &line).unwrap();
    };
    say("What \"kind\"?", false, 10);
    say("Oh, a long one", true, 0);
    let told = lately::note(&senses.own_lines(), &lately::Told::default());
    assert_eq!(
        told,
        "\n\nWhat was said and what happened lately, oldest first:\n\
         - 10 s ago, you asked: \"What 'kind'?\"\n- 0 s ago, you said: \"Oh, a long one\" (cut short)"
    );
    // Of a talk cut short, what was heard of it, whichever of the two the voice tells first.
    let mut ends = pai_ipc::act_ends::ActEnds::on(&bus, "voice").unwrap();
    let mut talk = |ask: &str| {
        let line = json!({"text": "One day. Then a whale came.", "by": "lamp", "source": "reply",
            "cut": true, "ask": ask});
        voice.publish_json(crate::clock::now_us(), &line).unwrap();
    };
    let mut end = |ask: &str| {
        let end = json!({"ask": ask, "cause": "d-1", "who": "voice", "what": "say",
            "outcome": "cut", "why": "cancelled", "by": "pai-act", "at_us": 1, "took_ms": 900,
            "heard": 7});
        let end: RobotOutcome = serde_json::from_value(end).unwrap();
        ends.tell(crate::clock::now_us(), &end).unwrap();
    };
    talk("d-1-s1");
    assert!(senses.own_lines()[2].text.ends_with("whale came."));
    end("d-1-s1");
    end("d-1-p2-s1");
    let parts = |own: &Own| (own.text.clone(), own.unheard.clone());
    let cut = ("One day.".to_owned(), "Then a whale came.".to_owned());
    assert_eq!(parts(&senses.own_lines()[2]), cut);
    assert!(senses.own_lines()[2].cut);
    // Said again after it: of the first nothing is unheard any more.
    talk("d-1-p2-s1");
    let own = senses.own_lines();
    assert_eq!(parts(&own[2]), ("One day.".to_owned(), String::new()));
    assert_eq!(parts(&own[3]), cut);
    // A line said in one piece is told whole as it begins; cut, nobody tells how much was heard.
    let whole =
        json!({"text": "Shall I remember you?", "by": "skill", "source": "exact", "ask": "d-2-s1"});
    voice.publish_json(crate::clock::now_us(), &whole).unwrap();
    assert!(!senses.own_lines()[4].cut);
    let end = json!({"ask": "d-2-s1", "cause": "d-2", "who": "voice", "what": "say", "outcome": "cut",
        "why": "user_interrupted", "by": "person", "at_us": 1, "took_ms": 557});
    let mut end: RobotOutcome = serde_json::from_value(end).unwrap();
    ends.tell(crate::clock::now_us(), &end).unwrap();
    let own = &senses.own_lines()[4];
    assert!(own.cut && own.unheard.is_empty(), "{own:?}");
    // Broken off as its last word was over, it was heard whole.
    let whole = json!({"text": "Really?", "by": "lamp", "source": "reply", "ask": "d-3-s1"});
    voice.publish_json(crate::clock::now_us(), &whole).unwrap();
    end.ask = "d-3-s1".into();
    end.heard = Some(7);
    ends.tell(crate::clock::now_us(), &end).unwrap();
    let own = &senses.own_lines()[5];
    assert!(!own.cut && own.text == "Really?", "{own:?}");
    for n in 0..20 {
        let line = json!({"text": format!("line {n}"), "by": "lamp", "source": "reply"});
        voice.publish_json(crate::clock::now_us(), &line).unwrap();
    }
    // What was heard before it spoke, right after its last remark, and long after that.
    let heard = pai_msgs::HearingLine::declaration();
    let mut hear = (bus.publisher_declared(pai_msgs::HearingLine::TOPIC, &heard, "voice")).unwrap();
    for (n, ago_s) in [(1, 20), (2, 0)] {
        let line = json!({"line": format!("h-1.2-{n}"), "final": true, "start_us": n,
            "called": {"open": false}, "words": format!("heard {n}")});
        let at_us = crate::clock::now_us().saturating_sub(ago_s * 1_000_000);
        hear.publish_json(at_us, &line).unwrap();
    }
    let answer =
        json!({"text": "Ten past three.", "by": "lamp", "source": "reply", "answers": "l-1"});
    let rings = json!({"text": "Tea!", "by": "skill", "source": "exact", "app": "reminders"});
    for line in [answer, rings] {
        voice.publish_json(crate::clock::now_us(), &line).unwrap();
    }
    let kept = senses.own_lines();
    assert_eq!((kept.len(), kept[11].text.as_str()), (OWN_MOST, "Tea!"));
    // What it brought up by itself is there yet, and nothing else.
    let mut remarks = senses.own_remarks(0);
    let answered = remarks.pop().unwrap();
    assert!(
        answered.theirs && answered.text == "heard 2",
        "{answered:?}"
    );
    assert!(remarks.iter().all(|own| !own.theirs), "{remarks:?}");
    assert_eq!(remarks[0].text, "What \"kind\"?");
    assert_eq!(remarks.last().unwrap().text, "line 19");
    // Somebody came five seconds ago: what was said to those before them is gone.
    let arrival = crate::clock::now_us().saturating_sub(5_000_000);
    assert_ne!(senses.own_remarks(arrival)[0].text, "What \"kind\"?");
    // A test names no sender, so on Linux, where a forget is taken from memory alone, none comes.
    if cfg!(not(target_os = "linux")) {
        let mut memory = bus
            .publisher_declared(MemoryForgot::TOPIC, &MemoryForgot::declaration(), "memory")
            .unwrap();
        memory
            .publish_json(crate::clock::now_us(), &json!({}))
            .unwrap();
        assert_eq!(senses.own_lines(), []);
        assert_eq!(senses.own_remarks(0), []);
        assert!(senses.forgot_us() > 0);
    }
}

/// They answer as the last word of a question ends, and the voice breaks it off there: it was heard
/// whole, and it is what they answer, never the question before it. With nobody telling how much was
/// heard, what they answer isn't known.
#[test]
fn a_question_broken_off_as_its_last_word_ends_was_heard_last() {
    use pai_msgs::{RobotOutcome, SaidLine};
    const SEND: (&str, &str, u32) = ("d-1-s1", "Shall I send it?", 13);
    const DIM: (&str, &str, u32) = ("d-2-s1", "Shall I dim the light?", 18);
    let heard = |lines: &[(&str, &str, Option<u32>)]| {
        let root = bus_root();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let senses = bus_door::BusSenses::new(bus.clone());
        assert_eq!(senses.own_lines(), []);
        let mut voice = bus
            .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
            .unwrap();
        let mut ends = pai_ipc::act_ends::ActEnds::on(&bus, "voice").unwrap();
        for (ask, text, heard) in lines {
            let line =
                json!({"text": text, "by": "lamp", "source": "reply", "cut": true, "ask": ask});
            voice.publish_json(crate::clock::now_us(), &line).unwrap();
            let Some(heard) = heard else { continue };
            let end = json!({"ask": ask, "cause": "d-1", "who": "voice", "what": "say",
                "outcome": "cut", "why": "cancelled", "by": "pai-act", "at_us": 1, "took_ms": 900,
                "heard": heard});
            let end: RobotOutcome = serde_json::from_value(end).unwrap();
            ends.tell(crate::clock::now_us(), &end).unwrap();
        }
        asked_first::heard_last(&senses.own_lines(), Duration::from_secs(60))
    };
    let (send, dim) = ((SEND.0, SEND.1, Some(SEND.2)), (DIM.0, DIM.1, Some(DIM.2)));
    assert_eq!(heard(&[send]).as_deref(), Some(SEND.1));
    assert_eq!(heard(&[send, dim]).as_deref(), Some(DIM.1));
    assert_eq!(
        heard(&[send, (DIM.0, DIM.1, Some(6))]).as_deref(),
        Some("Shall I")
    );
    assert_eq!(heard(&[send, (DIM.0, DIM.1, None)]), None);
}

/// The thinking's own remark, begun and then cut by the person: the voice tells its line as it begins,
/// whole, and what was heard only at its end. A find told after it hears of the part that was heard:
/// "I think a" is no answer.
#[test]
fn a_find_is_told_what_was_heard_of_a_remark_that_was_cut() {
    use pai_msgs::{RobotOutcome, SaidLine};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.own_lines(), []);
    let mut voice = bus
        .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")
        .unwrap();
    let mut ends = pai_ipc::act_ends::ActEnds::on(&bus, "voice").unwrap();
    // As `pai-speak` ends such a line, then as `pai-voice` does, with no word of how much was heard.
    let all = "I think a person has two hundred and six bones.";
    for (ask, went, heard, was) in [
        (
            "d-1-s1",
            "cut",
            Some(7),
            ("I think a", true, all[9..].trim()),
        ),
        ("d-2-s1", "did", Some(38), (all, false, "")),
        ("d-3-s1", "cut", None, (all, true, "")),
        ("d-4-s1", "did", None, (all, false, "")),
    ] {
        let line =
            json!({"text": all, "by": "skill", "source": "exact", "app": "mind", "ask": ask});
        voice.publish_json(crate::clock::now_us(), &line).unwrap();
        let cut = went == "cut";
        let end = json!({"ask": ask, "cause": "d-1", "who": "voice", "what": "say", "outcome": went,
            "why": cut.then_some("user_interrupted"), "by": cut.then_some("person"), "at_us": 1,
            "took_ms": 900, "heard": heard});
        let end: RobotOutcome = serde_json::from_value(end).unwrap();
        ends.tell(crate::clock::now_us(), &end).unwrap();
        let own = senses.own_lines();
        let last = own.last().unwrap();
        assert_eq!(
            (last.text.as_str(), last.cut, last.unheard.as_str()),
            was,
            "{ask}"
        );
        let mark = if cut { " (cut short)" } else { "" };
        let told = format!("\n- 0 s ago, you said: \"{}\"{mark}\n", was.0);
        assert!(crate::looked::since_note(&[last]).contains(&told));
    }
    assert_eq!(crate::looked::since_note(&[]), "");
}

/// A lamp that asked "What kind?" 5 s before each line is answered, and what memory last forgot.
struct AskedWhatKind(std::sync::atomic::AtomicU64);
impl Senses for AskedWhatKind {
    fn world(&self) -> Option<Value> {
        None
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn own_lines(&self) -> Vec<Own> {
        Aware(None).own_lines()
    }
    fn forgot_us(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// While the voice still says an answer (`signals.talk`), the lamp's own remark is worded knowing it.
#[tokio::test]
async fn its_own_remark_is_worded_knowing_the_story_it_is_still_telling() {
    let telling = |said: &str| {
        let mut world = standing();
        world["signals"]["talk"] = json!({"line": "l-1", "since_us": 1, "said": said});
        world
    };
    let model = Scripted::new(vec![
        Turn::says(&["I like foxes."]),
        Turn::says(&["Shall I go on?"]),
        Turn::says(&["Shall I go on?"]),
    ]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Changing(Mutex::new(vec![
            telling("Once a \"fox\"\nfound a lamp. "),
            telling(""),
            standing(),
        ]))),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
    );
    for id in ["s-1-1", "s-2-1", "s-3-1"] {
        let talk = moment::Talk {
            looked_up: None,
            id: id.into(),
            what: "tell him a story".into(),
            answers: None,
            with: String::new(),
            chosen_us: None,
            rang_us: None,
            heard: None,
            task: None,
            withheld: None,
            forgot_us: None,
        };
        let by = std::time::Instant::now() + Duration::from_secs(3);
        mind.talk_by(talk, by, |_| {}).await;
    }
    let asked = model.asked();
    let still = "- now, you are still saying: \"Once a 'fox' found a lamp.\"";
    assert!(asked[0].system.contains(still), "{}", asked[0].system);
    let after_it = "this would come right after it";
    assert!(asked[0].words.contains(after_it), "{}", asked[0].words);
    for asked in &asked[1..] {
        assert!(!asked.words.contains(after_it), "{}", asked.words);
        assert!(!asked.system.contains("still saying"), "{}", asked.system);
    }
}

/// The thinking was told of words the record may not have (contract 0.162): an answer told from it
/// is withheld too, and so is a talk whose own step was, before the world has that step.
#[tokio::test]
async fn what_the_thinking_may_not_keep_the_talk_does_not_either() {
    let mut world = standing();
    let now = clock::now_us();
    world["signals"]["mind"] = mind_aware("He is low.", now);
    world["signals"]["mind"]["withheld"] = json!({"at_us": now, "why": "care"});
    for (world, own) in [(world, None), (standing(), Some(Withheld::Care))] {
        let mind = Mind::new(
            Scripted::new(vec![Turn::says(&["I'm here."])]),
            Arc::new(Changing(Mutex::new(vec![world]))),
            Arc::new(Kept::default()),
            Arc::new(Stage::default()),
        );
        assert_eq!(mind.withheld(), None);
        let talk = moment::Talk {
            looked_up: None,
            id: "s-1-1".into(),
            what: "say you are here".into(),
            answers: None,
            with: String::new(),
            task: None,
            forgot_us: None,
            chosen_us: None,
            rang_us: None,
            heard: None,
            withheld: own,
        };
        let by = std::time::Instant::now() + Duration::from_secs(3);
        mind.talk_by(talk, by, |_| {}).await;
        assert_eq!(mind.withheld(), Some(Withheld::Care));
    }
}

/// A room whose thinking has looked the gold price up, and forgotten what else it looked up.
struct LookedUp;

impl Senses for LookedUp {
    fn world(&self) -> Option<Value> {
        Some(standing())
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn thinking_found(&self, id: &str) -> Option<Value> {
        (id == "s-1-0").then(|| {
            json!({"query": "gold price", "found_s_ago": 7200, "results": [{"title": "Gold", "url": "https://g.invalid",
                "text": "3,645 dollars.", "date": "2026-12-26"}]})
        })
    }
}

/// What the thinking looked up is told by its pages, as the talk tells a look-up of its own, and not by
/// the thought's words for them (contract 0.423). With its pages gone the thought's words are told.
#[tokio::test]
async fn a_talk_about_the_thinkings_look_up_is_worded_from_its_pages() {
    for (id, pages) in [("s-1-0", true), ("s-0-0", false)] {
        let model = Scripted::new(vec![Turn::says(&["Gold is at 3,645, as of yesterday."])]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(LookedUp),
            Arc::new(Kept::default()),
            Arc::new(Stage::default()),
        );
        let args = json!({(pai_msgs::MindTalk::LOOKED_UP): id});
        let talk = mind.talk_of(&pai_msgs::MindTalk {
            id: "s-2-1".into(),
            what: "tell him gold is 2,627 today".into(),
            answers: None,
            args: serde_json::from_value(args).unwrap(),
            task: None,
            withheld: None,
            forgot_us: None,
        });
        let by = std::time::Instant::now() + Duration::from_secs(3);
        assert!(mind.talk_by(talk, by, |_| {}).await.said);
        let asked = &model.asked()[0].words;
        assert_eq!(asked.contains("\"date\":\"2026-12-26\""), pages, "{asked}");
        assert_eq!(asked.contains("2,627"), !pages, "{asked}");
        assert_eq!(
            asked.contains("of your own accord, 2 h ago"),
            pages,
            "{asked}"
        );
        assert!(asked.contains("write only [quiet]"), "{asked}");
    }
}

/// A world, and the forget the talker's own senses knew of before it was read.
struct Knows(Mutex<Value>, AtomicU64);

impl Senses for Knows {
    fn world(&self) -> Option<Value> {
        Some(self.0.lock().unwrap().clone())
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn knows_us(&self) -> u64 {
        self.1.load(Ordering::SeqCst)
    }
}

/// Each row says the oldest forget that what it was told from knew of: the talker's own, the
/// world's, that of the step whose words it says, or that of the step whose notice it is told. A
/// world, or a notice, that says none knows of none.
#[tokio::test]
async fn a_row_knows_no_more_of_a_forget_than_all_it_was_told_from() {
    let aware = |forgot_us: Option<u64>| {
        let mut mind = mind_aware("Sam is back.", clock::now_us());
        mind["aware"]["forgot_us"] = json!(forgot_us);
        mind
    };
    for (own, world, step, mind, knows) in [
        (9, Some(9), None, None, 9),
        (9, Some(4), None, None, 4),
        (4, Some(9), None, None, 4),
        (9, None, None, None, 0),
        (9, Some(9), Some(5), None, 5),
        (9, Some(9), None, Some(aware(Some(6))), 6),
        (9, Some(9), None, Some(aware(None)), 0),
    ] {
        let mut state = standing();
        state["happened"]["forgot_us"] = json!(world);
        if let Some(mind) = mind {
            state["signals"]["mind"] = mind;
        }
        let mind = Mind::new(
            Scripted::new(vec![Turn::says(&["I'm here."])]),
            Arc::new(Knows(Mutex::new(state), own.into())),
            Arc::new(Kept::default()),
            Arc::new(Stage::default()),
        );
        let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
        mind.recording(record);
        match step {
            None => drop(hear(&mind, line("l-1", "Are you there?")).await),
            Some(_) => {
                let talk = moment::Talk {
                    looked_up: None,
                    id: "s-1-1".into(),
                    what: "say you are here".into(),
                    answers: None,
                    with: String::new(),
                    task: None,
                    forgot_us: step,
                    chosen_us: None,
                    rang_us: None,
                    heard: None,
                    withheld: None,
                };
                let by = std::time::Instant::now() + Duration::from_secs(3);
                mind.talk_by(talk, by, |_| {}).await;
            }
        }
        let told: Vec<_> = rows.try_iter().collect();
        assert!(
            told.iter().any(|row| row.what == "asked"),
            "{own} {world:?}"
        );
        for row in told {
            assert_eq!(row.forgot_us, Some(knows), "{} {own} {world:?}", row.what);
        }
    }
}

/// The stream's step was about a line that nobody had judged yet. Said to the lamp, a "stop" too, the talk has it, and
/// what the step would say to it is taken and never worded, also when the verdict comes a moment later. Said to
/// somebody else, or never judged, or about no line, it is an idea of the lamp's own, and said.
#[tokio::test]
async fn what_a_step_would_say_to_a_line_of_the_talks_is_no_second_answer() {
    use held::SaidTo;
    for (heard, to, late, said) in [
        (true, Some(SaidTo::TheLamp), false, false),
        (true, Some(SaidTo::TheLamp), true, false),
        (true, Some(SaidTo::ToHalt), false, false),
        (true, Some(SaidTo::Others), false, true),
        (true, None, false, true),
        (false, Some(SaidTo::TheLamp), false, true),
    ] {
        let what = format!("{heard} {to:?} {late}");
        let stage = Arc::new(Stage::default());
        let hearing = Arc::new(Hearing::default());
        let model = Scripted::new(vec![Turn::says(&["Clam, slam, ham."])]);
        let mind = Mind::new(
            model.clone(),
            hearing.clone(),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let mut talk = json!({"id": "s-2-1", "what": "tell them some rhymes"});
        if heard {
            talk["args"] = json!({(pai_msgs::MindTalk::HEARD): "world-line-2"});
        }
        let talk = mind.talk_of(&serde_json::from_value(talk).unwrap());
        let by = std::time::Instant::now() + Duration::from_secs(3);
        let judge = async {
            if late {
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            *hearing.said_to.lock().unwrap() = to;
        };
        let (_, decision) = tokio::join!(judge, mind.talk_by(talk, by, |_| {}));
        assert_eq!(decision.said, said, "{what}");
        let quiet = (!said).then_some(moment::quiet::THE_TALKS);
        assert_eq!(decision.quiet.as_deref(), quiet, "{what}");
        assert_eq!(model.asked().len(), usize::from(said), "{what}");
    }
}

/// A line said to the lamp that the talk came to nothing with has no answer yet: what a later step has to say to
/// it is said, once. Once the talk has answered it, or is at it, it is no second answer.
#[tokio::test]
async fn a_step_still_answers_a_line_the_talk_came_to_nothing_with() {
    use moment::LineEnd;
    // `ends`: how the voice ended what was said to it. Lost before anybody heard it, the line has no answer still.
    for (end, said, ends, again) in [
        (LineEnd::Silent, true, None, false),
        (LineEnd::Silent, true, Some(Went::Did), false),
        (LineEnd::Silent, true, Some(Went::Dropped), true),
        (LineEnd::Answered, false, None, false),
        (LineEnd::Answering, false, None, false),
    ] {
        let hearing = Arc::new(Hearing::default());
        *hearing.said_to.lock().unwrap() = Some(held::SaidTo::TheLamp);
        let mind = Mind::new(
            Scripted::new(vec![
                Turn::says(&["Yes, I like tea."]),
                Turn::says(&["I do like tea."]),
            ]),
            hearing,
            Arc::new(Kept::default()),
            Arc::new(Stage {
                says_end: ends,
                ..Stage::default()
            }),
        );
        mind.line_is("world-line-2", end);
        // The next step about the same line finds it answered, unless nobody heard that.
        for (id, said) in [("s-2-1", said), ("s-3-1", again)] {
            let talk = json!({"id": id, "what": "say that you like tea",
                "args": {(pai_msgs::MindTalk::HEARD): "world-line-2"}});
            let talk = mind.talk_of(&serde_json::from_value(talk).unwrap());
            let by = std::time::Instant::now() + Duration::from_secs(3);
            let decision = mind.talk_by(talk, by, |_| {}).await;
            assert_eq!(decision.said, said, "{end:?} {id}");
            let quiet = (!said).then_some(moment::quiet::THE_TALKS);
            assert_eq!(decision.quiet.as_deref(), quiet, "{end:?} {id}");
        }
    }
}

/// Whichever way a step names the line, what made up for its answer and was lost opens it once more, and what made up for
/// that and was heard closes it.
#[tokio::test]
async fn a_line_is_open_until_what_makes_up_for_its_answer_is_heard() {
    for (named, quiet) in [
        ("heard", moment::quiet::THE_TALKS),
        ("answers", moment::quiet::ALREADY_SAID),
    ] {
        let hearing = Arc::new(Hearing::default());
        *hearing.said_to.lock().unwrap() = Some(held::SaidTo::TheLamp);
        let turns = ["Yes, I like tea.", "I do like tea."].map(|words| Turn::says(&[words]));
        let stage = Arc::new(Stage::default());
        let mind = Mind::new(
            Scripted::new(turns.to_vec()),
            hearing,
            Arc::new(Kept::default()),
            stage.clone(),
        );
        mind.line_is("world-line-2", moment::LineEnd::Silent);
        for (id, ends) in [
            ("s-2-1", Some("dropped")),
            ("s-3-1", Some("did")),
            ("s-4-1", None),
        ] {
            let mut talk = json!({"id": id, "what": "say that you like tea"});
            match named {
                "answers" => talk["answers"] = json!("world-line-2"),
                _ => talk["args"] = json!({(pai_msgs::MindTalk::HEARD): "world-line-2"}),
            }
            let talk = mind.talk_of(&serde_json::from_value(talk).unwrap());
            let by = std::time::Instant::now() + Duration::from_secs(3);
            let decision = mind.talk_by(talk, by, |_| {}).await;
            assert_eq!(decision.said, ends.is_some(), "{named} {id}");
            let Some(ends) = ends else {
                assert_eq!(decision.quiet.as_deref(), Some(quiet), "{named}");
                continue;
            };
            let ask = stage.said.lock().unwrap().last().unwrap().0.clone();
            let end = json!({"ask": ask, "who": "voice", "what": "say", "at_us": 1, "took_ms": 1,
                "outcome": ends});
            stage.outcomes.keep(serde_json::from_value(end).unwrap());
        }
    }
}

/// The stream asks one question again before it has heard the lamp ask it. What the lamp said since
/// the step that chose it began is held against it first, in a question of its own: done already, it
/// is taken and never worded; if not, or if nobody knows, it is worded, knowing what was said.
/// Nothing the lamp said before is held against it.
#[tokio::test]
async fn a_talk_is_held_against_what_the_lamp_said_since_it_was_chosen() {
    let ask = async |what: &str, task: Option<&str>, chosen_s: Option<u64>, turns: Vec<Turn>| {
        let model = Scripted::new(turns);
        let stage = Arc::new(Stage::default());
        let tasks = Handed::answering(Ok(()));
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(AskedWhatKind(0.into())),
            Arc::new(Kept::default()),
            stage.clone(),
            tasks,
        );
        let talk = mind.talk_of(&pai_msgs::MindTalk {
            task: task.map(str::to_owned),
            id: "s-2-1".into(),
            what: what.into(),
            answers: None,
            withheld: None,
            forgot_us: None,
            args: (chosen_s.into_iter())
                .map(|ago| crate::clock::now_us() - ago * 1_000_000)
                .map(|at| (pai_msgs::MindTalk::CHOSEN_US.to_owned(), json!(at)))
                .collect(),
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let by = std::time::Instant::now() + Duration::from_secs(3);
        let decision = mind.talk_by(talk, by, move |taken| tx.send(taken).unwrap());
        let decision = decision.await;
        assert_eq!(rx.recv().unwrap().taken, ["s-2-1"]);
        let asked: Vec<_> = model.asked().into_iter().map(|ask| ask.words).collect();
        (decision.quiet, asked, stage.said.lock().unwrap().len())
    };
    // The lamp asked "What kind?" 5 s ago.
    let kind = "ask what kind";
    let held = "5 s ago, the lamp said: \"What kind?\"\nThe thought, 6 s ago: \"ask what kind\"";
    // The work it offers is held against them too, and a sign-in's question in its own words.
    let offers = "5 s ago, the lamp said: \"What kind?\"\nThe thought, 6 s ago: \"ask what kind\nIt offers work your agent \
                  could do, not started yet: look for a cake. Say what it is in a few words and ask \
                  if you should.\"";
    let sign_in = format!(
        "5 s ago, the lamp said: \"What kind?\"\nThe thought, 6 s ago: \"{}\"",
        crate::sign_in::question("someone@example.com")
    );
    for (what, task, held) in [
        (kind, None, held),
        (kind, Some("look for a cake."), offers),
        (pai_msgs::MindTalk::SIGN_IN, None, sign_in.as_str()),
    ] {
        let (quiet, asked, said) = ask(what, task, Some(6), vec![Turn::says(&["Yes."])]).await;
        assert_eq!(
            quiet.as_deref(),
            Some(moment::quiet::ALREADY_SAID),
            "{what}"
        );
        assert_eq!((asked, said), (vec![held.to_owned()], 0), "{what}");
    }
    // One that writes on and on leaves the time the wording needs.
    let late = Turn::says(&["y"; 40]).every(Duration::from_millis(100));
    for word in [Turn::says(&["no"]), Turn::says(&["Maybe"]), late] {
        let turns = vec![
            word.clone(),
            Turn::says(&["Which one?"]),
            Turn::says(&["no"]),
            Turn::says(&["no"]),
        ];
        let (quiet, asked, said) = ask(kind, None, Some(6), turns).await;
        assert_eq!((quiet, said), (None, 1), "{word:?}");
        let worded = format!(
            "{} ask what kind\nThe last of what was said, and when this came to your mind, oldest \
             first:\n- 6 s ago, this came to your mind\n- 5 s ago, you asked: \"What kind?\"\n\
             You are set to English. If what you remember of the person here says that they speak \
             another language with you, say it in that one; else say it in English.\n\
             If it is better left unsaid now, write only [quiet].",
            moment::TALK_ASK
        );
        assert_eq!(asked[..2], [held.to_owned(), worded], "{word:?}");
    }
    for chosen_s in [Some(4), None] {
        let turns = vec![
            Turn::says(&["Which one?"]),
            Turn::says(&["no"]),
            Turn::says(&["no"]),
        ];
        let (quiet, asked, said) = ask(kind, None, chosen_s, turns).await;
        assert_eq!((quiet, said, asked.len()), (None, 1, 3), "{chosen_s:?}");
        assert!(asked[0].starts_with(moment::TALK_ASK), "{asked:?}");
        assert!(!asked[0].contains("came to your mind"), "{asked:?}");
    }
}

/// The person closed the talk 9 s ago, and the lamp answered.
struct SaidEnough;
impl Senses for SaidEnough {
    fn world(&self) -> Option<Value> {
        None
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn own_lines(&self) -> Vec<Own> {
        let line = |ago_s: u64, theirs: bool, text: &str| Own {
            ago: Duration::from_secs(ago_s),
            theirs,
            by: Sayer::default(),
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        };
        vec![
            line(60, false, "It rained."),
            line(9, true, "Thanks, that's enough for now."),
            line(7, false, "Good night."),
        ]
    }
}

/// What they said counts as much as what the lamp did: a story chosen before "that's enough for now" is worded knowing
/// it, and a thought that comes behind an answer is held against that answer, beside what it answered.
#[tokio::test]
async fn a_talk_is_told_the_exchange_since_it_was_chosen_or_the_one_just_before() {
    let line = "9 s ago, someone said: \"Thanks, that's enough for now.\"";
    for (chosen_s, order) in [(20, [2, 0, 1]), (2, [0, 1, 2])] {
        let model = Scripted::new(vec![Turn::says(&["no"]), Turn::says(&["[quiet]"])]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(SaidEnough),
            Arc::new(Kept::default()),
            Arc::new(Stage::default()),
        );
        let chosen_us = clock::now_us() - chosen_s * 1_000_000;
        let talk = json!({"id": "s-2-1", "what": "tell the forest story",
            "args": {(pai_msgs::MindTalk::CHOSEN_US): chosen_us}});
        let talk = mind.talk_of(&serde_json::from_value(talk).unwrap());
        let by = std::time::Instant::now() + Duration::from_secs(3);
        assert!(!mind.talk_by(talk, by, |_| {}).await.said, "{chosen_s}");
        let asked: Vec<_> = model.asked().into_iter().map(|ask| ask.words).collect();
        let held = format!(
            "{line}\n7 s ago, the lamp said: \"Good night.\"\n\
             The thought, {chosen_s} s ago: \"tell the forest story\""
        );
        assert_eq!(asked[0], held);
        let all = [
            format!("\n- {line}"),
            "\n- 7 s ago, you said: \"Good night.\"".to_owned(),
            format!("\n- {chosen_s} s ago, this came to your mind"),
        ];
        let told = order.map(|n| all[n].as_str()).concat();
        assert!(
            asked[1].contains(&format!("oldest first:{told}\n")),
            "{}",
            asked[1]
        );
    }
}

/// "A big one" is an answer only beside what it answers: the lines said to the lamp before this
/// one are told with the lamp's own, in order, this one only as the person's words, and a forget
/// lets them go.
#[tokio::test]
async fn the_talker_is_told_what_was_said_to_it_before_this_line() {
    let model = Scripted::new(vec![
        Turn::says(&["Nice."]),
        Turn::says(&["Wow."]),
        Turn::says(&["Hello."]),
    ]);
    let senses = Arc::new(AskedWhatKind(0.into()));
    let mind = Mind::new(
        model.clone(),
        senses.clone(),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    hear(&mind, line("l-60", "I got a new plant")).await;
    hear(&mind, line("l-61", "a big one")).await;
    senses.0.store(crate::clock::now_us(), Ordering::SeqCst);
    hear(&mind, line("l-62", "hi")).await;
    let asked = model.asked();
    assert!(
        !asked[0].system.contains("I got a new plant"),
        "{}",
        asked[0].system
    );
    assert!(
        asked[1].system.contains(
            "\n- 5 s ago, you asked: \"What kind?\"\n- 0 s ago, someone said: \"I got a new plant\""
        ),
        "{}",
        asked[1].system
    );
    // Its last words are a message of its own before their answer; no more once they have said something.
    let own = json!({"role": "assistant", "content": "What kind?"});
    assert_eq!((asked[0].messages.len(), &asked[0].messages[1]), (3, &own));
    assert_eq!(asked[1].messages.len(), 2);
    assert!(!asked[1].system.contains("a big one"));
    assert!(
        !asked[2].system.contains("I got a new plant"),
        "{}",
        asked[2].system
    );
}

#[test]
fn the_talker_hears_what_the_lamp_holds_even_when_the_world_is_cut() {
    let mut world = json!({
        "at_ms": 14_000, "extra":"x".repeat(MOST_WORLD_BYTES),
        "self":{"mood":{
            "energy":0.3, "warmth":0.6, "breath":{"phase":0.2,"pace":1.0,"at_us":14_000_000},
            "felt":{"by_talk":true,"kind":"sad","since_us":4_000_000,"until_us":94_000_000,"step":"line-1"}
        }}
    });
    let told = |world: &Value| prompt(&library::todays(), Some(world), None, &[]);
    let text = told(&world);
    assert!(text.contains("You feel sad, since 10 s ago."), "{text}");
    // Every reply begins with its feeling, so nothing asks for one at its end.
    assert!(!text.contains("end this reply"));
    assert!(!text.contains("line-1") && !text.contains("until_us"));
    assert!(!now::Now::of(&world).words(14_000_000).contains("sad"));
    assert!(!text.contains("by_talk"));
    world["self"]["mood"]["felt"]["by_talk"] = json!(false);
    assert_eq!(told(&world), text);
    world["at_ms"] = json!(94_000);
    assert!(told(&world).contains("You feel calm."));
    world["self"]["mood"] = Value::Null;
    assert!(!told(&world).contains("You feel "));
}

#[test]
fn what_the_thinking_noticed_is_told_by_its_age_until_a_forget() {
    let mind = |more: Value| -> pai_msgs::MindState {
        let mut mind = json!({"at_us": 49_000_000, "thinking": true, "since_us": 1});
        mind.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(mind).unwrap()
    };
    let told = |more: Value, forgot_us: u64| awareness(&mind(more), 49_000_000, forgot_us);
    let back = json!({"at_us": 10_000_000, "what": "Sam is back.", "forgot_us": 7});
    let vase =
        json!({"at_us": 9_000_000, "what": "A vase of flowers on the desk.", "forgot_us": 6});
    assert_eq!(told(json!({}), 0), None);
    assert_eq!(
        told(json!({"aware": back}), 0).as_deref(),
        Some(
            "39 s ago: Sam is back.\nWhat you have noticed with your eyes by yourself in the last minute: nothing."
        )
    );
    // What it saw goes with it, or alone, by when its picture was taken: the talker's only eyes.
    let saw = "What you saw 40 s ago, and all you saw (the rest you haven't seen yet): A vase of \
flowers on the desk.";
    assert_eq!(
        told(json!({"aware": back, "saw": vase}), 0),
        Some(format!("39 s ago: Sam is back.\n{saw}"))
    );
    assert_eq!(told(json!({"saw": vase}), 0).as_deref(), Some(saw));
    // How somebody looked as they spoke: "I'm fine" says less than a face that has been crying.
    let face = json!({"at_us": 46_000_000, "what": "him, close to tears", "forgot_us": 7});
    let looked = "How the people there looked to you 3 s ago: him, close to tears";
    assert_eq!(
        told(json!({"aware": back, "saw": vase, "people": face}), 0),
        Some(format!("39 s ago: Sam is back.\n{looked}\n{saw}"))
    );
    assert_eq!(told(json!({"people": face}), 8), None);
    // Nothing told from what doesn't know of the last forget, also before the world has heard of it.
    let after = told(json!({"aware": back, "saw": vase}), 7).unwrap();
    assert!(!after.contains("vase") && after.contains("Sam"), "{after}");
    assert_eq!(told(json!({"aware": back, "saw": vase}), 8), None);
    let long = "é".repeat(MOST_AWARE_CHARS + 5);
    let note = aware_note(&long);
    assert!(note.ends_with(&format!("{} (cut)", "é".repeat(MOST_AWARE_CHARS))));
    assert!(aware_note("short").ends_with(":\nshort"));
}

/// An act goes to `pai-act` by the name the model called, whatever it is: which acts there are is
/// `pai-act`'s to say (contract 0.197).
#[tokio::test]
async fn an_act_goes_by_the_name_it_was_called() {
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[])
                .calling(acts::ACT, json!({"name": "headshake"}))
                .calling(acts::ACT, json!({"name": "look_left"}))
                .calling(acts::ACT, json!({"name": "shake"})),
            Turn::says(&[]),
        ],
        Stage::default(),
    );
    let (decision, _) = hear(&mind, line("l-23", "no, look over there")).await;
    let moved: Vec<String> = stage
        .asked()
        .iter()
        .filter(|(service, _, _)| *service == "body/move")
        .map(|(_, _, body)| body["action"]["what"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(moved, ["headshake", "look_left", "shake"]);
    let settings: Vec<_> = decision
        .acts
        .iter()
        .map(|act| act.setting.clone().unwrap())
        .collect();
    assert_eq!(settings, ["headshake", "look_left", "shake"]);
    assert_eq!(model.asked().len(), 2);
}

/// A person asking for a move by voice gets that move: each name the body plays (v1's recorded
/// moves among them) goes to `body/move` as it is, at the person's priority, and the function's
/// own words say it is the whole body's and for a move someone asks for. The first words said "one
/// small move of your head", and "a happy wiggle" never reached the body (#12464, 23 Dec).
#[tokio::test]
async fn a_move_someone_asks_for_goes_to_the_body_by_its_name() {
    for name in pai_msgs::BodyMoveRequest::NAMED {
        let stage = Stage::default()
            .answering(BODY_MOVE, Ok(json!({"accepted": true})))
            .ending(BODY_MOVE, Duration::ZERO, Went::Did, None);
        let (mind, _, _, stage) = acting(
            vec![
                Turn::says(&[]).calling(acts::ACT, json!({"name": name})),
                Turn::says(&[]),
            ],
            stage,
        );
        hear(&mind, line("l-60", "do that move")).await;
        let asked = stage.asked();
        assert_eq!(asked.len(), 1, "{name}");
        assert_eq!(asked[0].0, "body/move", "{name}");
        assert_eq!(asked[0].2["action"]["what"], name);
        assert_eq!(asked[0].2["asked_by"], "l-60", "{name}");
    }
    let tools = acts::tools(&library::todays(), &[], &[]);
    let told = tools[0]["function"]["description"].as_str().unwrap();
    assert!(told.contains("someone asks you for one"), "{told}");
    for name in ["nod", "headshake"] {
        assert!(
            told.contains(name) && library::todays().acts.iter().any(|act| act.name == name),
            "{name}"
        );
    }
}

/// "Look at me" is a look at a place of the one list's: the head turned to the person, asked of `body/move` with the line as its cause, so it ends with the body's
/// `act/progress` under its ask id. The model is told it is for a person asking to be looked at.
#[tokio::test]
async fn look_at_me_turns_the_head_to_the_person_by_body_move() {
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling(acts::LOOK, json!({"at": "person"})),
            Turn::says(&["Here I am."]),
        ],
        stage,
    );
    let (decision, out) = hear(&mind, line("l-50", "look at me")).await;
    assert_eq!(out, ["Here I am.", " "]);
    let a1 = format!("{}-a1", decision.id);
    let asked = stage.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (asked[0].0, asked[0].1.as_str()),
        ("body/move", a1.as_str())
    );
    assert_eq!(asked[0].2["action"]["what"], "aim_user");
    assert_eq!(asked[0].2["cause"], "l-50");
    assert_eq!(
        decision.acts,
        [Act::new("body", "move", Some("aim_user".into()))]
    );
    assert!(model.asked()[0].tools.iter().any(|name| name == acts::LOOK));
    // Every place the list has is one the body looks at, and the lamp has it with no act's file.
    let tools = acts::tools(&Default::default(), &[], &[]);
    let look = (tools.iter()).find(|tool| tool["function"]["name"] == acts::LOOK);
    let places = &look.unwrap()["function"]["parameters"]["properties"]["at"]["enum"];
    let places = places.as_array().unwrap();
    assert!(!places.is_empty());
    for place in places {
        assert!(acts::looks(place.as_str().unwrap()).is_some(), "{place}");
    }
    assert_eq!(acts::looks("ceiling"), None);
}

#[tokio::test]
async fn moves_and_skills_are_asked_with_their_id_cause_and_claim() {
    let stage = Stage::default().answering(SKILLS_RUN, Ok(json!({"accepted": true})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[])
                .calling(acts::ACT, json!({"name": "nod"}))
                .calling(
                    "run_skill",
                    json!({"skill": "dance", "args": {"style": "calm", "times": 2}}),
                ),
            Turn::says(&["Here is a calm dance."]),
        ],
        stage,
    );
    let (decision, out) = hear(&mind, line("l-21", "nod and dance")).await;
    assert_eq!(out, ["Here is a calm dance.", " "]);
    let (a1, a2) = (format!("{}-a1", decision.id), format!("{}-a2", decision.id));
    assert_eq!(
        stage.asked(),
        [
            (
                "body/move",
                a1.clone(),
                act_asked(&a1, "l-21", "act", "nod", json!({}))
            ),
            (
                "skills/run",
                a2.clone(),
                act_asked(
                    &a2,
                    "l-21",
                    "skill",
                    "dance",
                    json!({"style": "calm", "times": 2})
                )
            ),
        ]
    );
    // The body isn't there yet: the model is told so, and the act is still the one asked. The
    // dance was taken and hasn't ended: started, not done.
    let told: Vec<Value> = model.asked()[1]
        .messages
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(
        told,
        [
            json!({"ok": false, "state": "not_done", "why": "not_there"}),
            json!({"ok": true, "state": "started"})
        ]
    );
    assert_eq!(
        decision.acts,
        [
            Act::new("body", "move", Some("nod".into())),
            Act::new("skills", "run", Some("dance".into()))
        ]
    );
}

#[tokio::test]
async fn what_no_actor_could_take_is_refused_before_any_ask() {
    let stage = Stage::default()
        .answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 3})))
        .answering(
            BODY_MOVE,
            Ok(json!({"accepted": false, "why": "unknown_act"})),
        );
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[])
                .calling(acts::ACT, json!({"name": "fly"}))
                .calling(
                    "run_skill",
                    json!({"skill": "dance", "args": {"note": "a long free text"}}),
                )
                .calling("set_setting", quieter_asked())
                .calling("remember", json!({"text": "I take my coffee black"})),
            Turn::says(&[]),
        ],
        stage,
    );
    let (decision, out) = hear(&mind, line("l-22", "remember my coffee")).await;
    assert!(out.is_empty());
    // Which acts there are is `pai-act`'s to say. Of the rest only memory was asked; a thing
    // remembered is words, and no actor's act.
    let asked = stage.asked();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0].2["action"]["what"], "fly");
    assert_eq!(asked[1].0, "memory/remember");
    assert_eq!(asked[1].2["op"], "remember");
    assert_eq!(asked[1].2["text"], "I take my coffee black");
    let told: Vec<String> = model.asked()[1]
        .messages
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| m["content"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        told,
        [
            r#"{"ok":false,"state":"not_done","why":"unknown_act"}"#,
            r#"{"ok":false,"state":"not_done","why":"args_not_facts"}"#,
            r#"{"ok":false,"state":"not_done","why":"unknown_function"}"#,
            r#"{"now":"I take my coffee black","ok":true,"thing":"something you keep"}"#,
        ]
    );
    assert_eq!(
        decision.acts,
        [Act::new("body", "move", Some("fly".into()))]
    );
    assert_eq!(
        (decision.said, decision.quiet.as_deref()),
        (false, Some(quiet::ACTED))
    );
    let published = serde_json::to_string(&decision).unwrap();
    assert!(!published.contains("coffee"), "no words in the decision");
}

#[tokio::test]
async fn an_act_with_nothing_said_is_quiet_as_acted() {
    let stage = Stage::default().answering(SKILLS_RUN, Ok(json!({"accepted": true})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling("run_skill", json!({"skill": "dance"})),
            Turn::says(&[]),
        ],
        stage,
    );
    let (decision, _) = hear(&mind, line("l-23", "dance")).await;
    assert_eq!((stage.asked().len(), model.asked().len()), (1, 2));
    assert_eq!(decision.quiet.as_deref(), Some(quiet::ACTED));
    assert_eq!(
        decision.acts,
        [Act::new("skills", "run", Some("dance".into()))]
    );
}

/// A lamp whose settings may be changed, with this script.
fn stepping(turns: Vec<Turn>) -> (Arc<Mind>, Arc<Scripted>, Arc<Kept>, Arc<Stage>) {
    let stage = Stage {
        settings: vec![volume_down()],
        ..Stage::default()
    }
    .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"volume": 40}})))
    .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None);
    acting(turns, stage)
}

fn louder_asked() -> Value {
    json!({"name": "volume", "value": "louder"})
}

/// "Cancel the timer" takes two steps: what is there is read, then one is let go. With no functions
/// left after the first, the model wrote the call as words, and the timer rang (the main test lamp,
/// 26 Dec). Each round may call, is told all that came before, and its words before are said; no two
/// asks have one id, so none is told by the outcome of another.
#[tokio::test]
async fn each_round_may_call_until_one_calls_nothing() {
    let (mind, model, _, stage) = stepping(vec![
        Turn::says(&["Let me see."]).calling(crate::time::THERE, json!({"place": "Europe/Paris"})),
        Turn::says(&[]).calling("set_setting", quieter_asked()),
        Turn::says(&[]).calling("set_setting", louder_asked()),
        Turn::says(&["All done."]),
    ]);
    let (decision, out) = hear(&mind, line("l-26", "quieter, then louder")).await;
    assert_eq!(out, ["Let me see.", " ", "All done.", " "]);
    let ids: Vec<String> = stage.asked().into_iter().map(|asked| asked.1).collect();
    let id = |n: usize| format!("{}-a{n}", decision.id);
    assert_eq!(ids, [id(2), id(3)]);
    let asked = model.asked();
    assert_eq!(asked.len(), 4);
    assert!(asked.iter().all(|ask| ask.tools == asked[0].tools));
    let told =
        |ask: &crate::model::Asked| ask.messages.iter().filter(|m| m["role"] == "tool").count();
    assert_eq!(asked.iter().map(told).collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert_eq!(decision.acts.len(), 2);
    assert!(decision.said && decision.quiet.is_none());
}

/// Two in one round, then a last look: all is done, in order.
#[tokio::test]
async fn two_calls_in_a_later_round_are_both_asked() {
    let (mind, model, _, stage) = stepping(vec![
        Turn::says(&[]).calling(crate::time::THERE, json!({"place": "Europe/Paris"})),
        Turn::says(&[])
            .calling("set_setting", quieter_asked())
            .calling("set_setting", louder_asked()),
        Turn::says(&["Both are done."]),
    ]);
    let (decision, out) = hear(&mind, line("l-27", "both of them")).await;
    assert_eq!(out.concat(), "Both are done. ");
    assert_eq!((stage.asked().len(), model.asked().len()), (2, 3));
    assert_eq!(decision.acts.len(), 2);
}

/// What couldn't be done is told, and another way is tried.
#[tokio::test]
async fn an_act_that_fails_may_be_tried_another_way() {
    let (mind, model, _, stage) = stepping(vec![
        Turn::says(&[]).calling(acts::ACT, json!({"name": "fly"})),
        Turn::says(&["Then so."]).calling("set_setting", quieter_asked()),
    ]);
    let (_, out) = hear(&mind, line("l-28", "fly, or be quieter")).await;
    assert_eq!(out, ["Then so.", " "]);
    let asked = stage.asked();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0].2["action"]["what"], "fly");
    // Its words went before an act that did it: they are the whole answer.
    assert_eq!(model.asked().len(), 2);
    assert_eq!(told_of(&model)[0]["ok"], false);
}

/// Words of a round before are not those for what a later one did.
#[tokio::test]
async fn what_a_later_round_did_is_told_though_words_went_before() {
    let (mind, model, _, _) = stepping(vec![
        Turn::says(&["Let me see."]).calling(crate::time::THERE, json!({"place": "Europe/Paris"})),
        Turn::says(&[]).calling("set_setting", quieter_asked()),
        Turn::says(&["Quieter now."]),
    ]);
    let (_, out) = hear(&mind, line("l-29", "quieter if it is late")).await;
    assert_eq!(out, ["Let me see.", " ", "Quieter now.", " "]);
    assert_eq!(model.asked().len(), 3);
}

/// All that one round asks is done: with four of five timers cancelled, the words before the calls
/// had said that all were gone, and the answer ended there.
#[tokio::test]
async fn every_act_of_a_round_is_asked() {
    let mut all = Turn::says(&["All gone."]);
    for n in 0..7 {
        let asked = [quieter_asked, louder_asked][n % 2]();
        all = all.calling("set_setting", asked);
    }
    let (mind, model, _, stage) = stepping(vec![all]);
    let (_, out) = hear(&mind, line("l-34", "quieter, louder, and on like that")).await;
    assert_eq!(out, ["All gone.", " "]);
    assert_eq!(stage.asked().len(), 7);
    assert_eq!(model.asked().len(), 1);
}

/// One that never stops calling is ended, and whoever asked is told that there is no answer.
#[tokio::test]
async fn a_model_that_never_stops_calling_is_ended() {
    let call = || Turn::says(&[]).calling(crate::time::THERE, json!({"place": "Europe/Paris"}));
    let turns = (0..MOST_ROUNDS + 4).map(|_| call()).collect();
    let (mind, model, _, _) = stepping(turns);
    let (decision, out) = hear(&mind, line("l-30", "what time is it")).await;
    assert!(out.is_empty());
    assert_eq!(model.asked().len(), MOST_ROUNDS);
    assert_eq!(decision.quiet.as_deref(), Some(quiet::MODEL_FAILED));
}

/// A newer line between two steps ends the answer there: what the later ones would have done isn't.
#[tokio::test]
async fn a_newer_line_between_two_steps_ends_them() {
    let (mind, model, _, stage) = stepping(vec![
        Turn::says(&[])
            .every(Duration::from_millis(20))
            .calling(crate::time::THERE, json!({"place": "Europe/Paris"})),
        Turn::says(&["", "", "", "", ""])
            .every(Duration::from_millis(100))
            .calling("set_setting", quieter_asked()),
        Turn::says(&["Hello."]),
    ]);
    let first = tokio::spawn({
        let mind = mind.clone();
        async move { hear(&mind, line("l-31", "quieter if it is late")).await }
    });
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while model.asked().len() < 2 {
        assert!(std::time::Instant::now() < until, "no second round");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (_, out) = hear(&mind, line("l-32", "hello")).await;
    assert_eq!(out.concat(), "Hello. ");
    let (decision, _) = first.await.unwrap();
    assert_eq!(decision.quiet.as_deref(), Some(quiet::SUPERSEDED));
    assert!(stage.asked().is_empty());
}

#[test]
fn the_tools_are_the_fixed_few_and_the_settings_on_offer() {
    let names = |tools: Vec<Value>| -> Vec<String> {
        tools
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names(acts::tools(&library::todays(), &[], &[])),
        [
            "act",
            "run_skill",
            "set_pose",
            "stop",
            "remember",
            "from_now_on",
            "not_any_more",
            "correct",
            "forget",
            "look",
            "go_to_sleep"
        ]
    );
    let settings = [
        volume_down(),
        json!({"name": "act"}),
        json!({"description": "no name"}),
    ];
    assert_eq!(
        names(acts::tools(&library::todays(), &settings, &[])),
        [
            "act",
            "run_skill",
            "set_pose",
            "stop",
            "remember",
            "from_now_on",
            "not_any_more",
            "correct",
            "forget",
            "look",
            "go_to_sleep",
            "set_setting"
        ]
    );
    assert_eq!(
        acts::tools(&library::todays(), &[], &[])[0]["function"]["parameters"]["properties"]["name"]
            ["enum"],
        json!(
            library::todays()
                .acts
                .iter()
                .map(|act| &act.name)
                .collect::<Vec<_>>()
        )
    );
    // Before `pai-act` has said its list there is no act to offer.
    assert!(!names(acts::tools(&Default::default(), &[], &[])).contains(&"act".to_owned()));
}

#[test]
fn a_streams_tool_calls_are_read_whole_from_their_fragments() {
    use crate::model::{Call, Calls, Piece};
    let mut calls = Calls::default();
    for data in [
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"move","arguments":"{\"mo"}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"ve\":\"nod\"}"}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":1,"function":{"name":"remember","arguments":"not json"}}]}}]}"#,
    ] {
        calls.read(data);
    }
    assert_eq!(
        calls.take(),
        Some(Piece::Calls(vec![
            Call {
                id: "c1".into(),
                name: "move".into(),
                args: json!({"move": "nod"})
            },
            Call {
                id: "call-1".into(),
                name: "remember".into(),
                args: json!({})
            },
        ]))
    );
    assert_eq!(calls.take(), None);
}

/// Contract 0.2: no id is made twice, by two minds one after the other in one process or after a
/// restart (each id carries the process's start), so no actor answers a new act from what it kept.
#[tokio::test]
async fn two_minds_one_after_the_other_never_make_the_same_act_id() {
    let stage = || Stage::default().answering(SKILLS_RUN, Ok(json!({"accepted": true})));
    let turns = || {
        vec![
            Turn::says(&[]).calling("run_skill", json!({"skill": "dance"})),
            Turn::says(&["Done."]),
        ]
    };
    let (first, _, _, first_stage) = acting(turns(), stage());
    hear(&first, line("l-30", "dance")).await;
    drop(first);
    let (second, _, _, second_stage) = acting(turns(), stage());
    hear(&second, line("l-30", "dance")).await;
    let (a, b) = (
        first_stage.asked()[0].1.clone(),
        second_stage.asked()[0].1.clone(),
    );
    assert_ne!(a, b);
    for id in [&a, &b] {
        assert!(id.contains(start_tag()), "{id}");
        assert!(id.len() <= 64, "{id}");
    }
    assert_ne!(new_id("d"), new_id("d"));
}

/// What goes on the bus is the contract's own `MindDecision`, and passes its checks.
#[test]
fn the_decision_is_the_contracts_and_passes_its_checks() {
    let decision = Decision {
        id: new_id("d"),
        cause: "line".into(),
        cause_id: "l-31".into(),
        also: vec!["l-30".into()],
        acts: vec![Act::new(
            "actions",
            "set_setting",
            Some("volume.quieter".into()),
        )],
        models: vec!["deepseek-flash".into(), "qwen/qwen4-35b-a3b".into()],
        said: true,
        says: vec![],
        quiet: None,
        withheld: None,
        over: None,
    };
    let said = bus_door::contract(&decision).unwrap();
    said.check().unwrap();
    assert_eq!(
        serde_json::to_value(&said).unwrap(),
        serde_json::to_value(&decision).unwrap()
    );
    // A name of the model's own, or a number no code has, is left out, and the decision isn't lost.
    let long = "x".repeat(65);
    for name in [
        "Happy Dance",
        "nod!",
        "verbeugung für dich",
        &long,
        "volume.1e+20",
        "",
    ] {
        let named = Decision {
            acts: vec![Act::new("body", "move", Some(name.into()))],
            ..decision.clone()
        };
        let said = bus_door::contract(&named).unwrap();
        said.check().unwrap();
        assert_eq!(
            (said.acts.len(), &said.acts[0].setting),
            (1, &None),
            "{name}"
        );
    }
    // So is a model's name the contract has no letters for.
    let odd = Decision {
        models: vec!["my own model".into(), "deepseek-flash".into()],
        ..decision.clone()
    };
    let said = bus_door::contract(&odd).unwrap();
    said.check().unwrap();
    assert_eq!(said.models, ["deepseek-flash"]);
    let unknown = Decision {
        acts: vec![Act::new("memory", "remember", None)],
        ..decision
    };
    assert!(bus_door::contract(&unknown).is_err());
}

/// A caller inside any service but the voice's is refused before its request is read, and never
/// reaches the model.
#[tokio::test]
async fn the_chat_door_refuses_a_caller_that_is_not_the_voice() {
    let (mind, model, _) = lamp(vec![Turn::says(&["Never said."])]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(http::serve_identifying(
        listener,
        mind,
        |_, _| caller::Caller::Service("pai-tasks.service".into()),
        false,
    ));
    let ask = json!({"model": MODEL_NAME, "stream": true, "messages": [{"role": "user", "content": "hi"}]})
        .to_string();
    let (status, _) = post(address, "127.0.0.1", "application/json", &ask).await;
    assert_eq!(status, "HTTP/1.1 403 Forbidden");
    assert!(model.asked().is_empty());
}

/// On a lamp a caller in no service (a login session) is refused like any part but the voice;
/// only a door opened to it by hand (`--login-callers`, or a host no systemd runs) takes it.
#[tokio::test]
async fn the_chat_door_takes_a_caller_in_no_service_only_when_opened_to_it() {
    let ask = json!({"model": MODEL_NAME, "stream": true, "messages": [{"role": "user", "content": "hi"}]})
        .to_string();
    for (login, want) in [(false, "HTTP/1.1 403 Forbidden"), (true, "HTTP/1.1 200 OK")] {
        let (mind, model, _) = lamp(vec![Turn::says(&["Hello."])]);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(http::serve_identifying(
            listener,
            mind,
            |_, _| caller::Caller::NoService,
            login,
        ));
        let (status, _) = post(address, "127.0.0.1", "application/json", &ask).await;
        assert_eq!(status, want);
        assert_eq!(model.asked().is_empty(), !login);
    }
}

/// #5215: the said lines are exactly what a setting done, or already so, says, each once: the
/// volume's and the light's together, whichever part serves each.
#[test]
fn the_said_lines_are_every_short_and_already_line_once() {
    use pai_ipc::settled::{SAID_LINES, already_say, is_short, short_say};
    // The light is one tool: its few words go by what was asked of it (`pai-light`'s `calls`).
    let light = [
        "on", "off", "blue", "brighter", "dimmer", "warmer", "cooler",
    ];
    let mut said: Vec<&str> = acts::settings()
        .iter()
        .filter_map(|setting| setting["name"].as_str().map(str::to_owned))
        .chain(light.map(|to| format!("light_{to}")))
        // The volume's two steps are the setting's values, said by `pai-voice`.
        .chain(["volume_up", "volume_down"].map(str::to_owned))
        .filter(|name| is_short(name))
        .flat_map(|name| [short_say(&name), already_say(&name)])
        .collect();
    said.sort_unstable();
    said.dedup();
    let mut listed = SAID_LINES.to_vec();
    listed.sort_unstable();
    assert_eq!(listed, said);
}

#[test]
fn the_settings_are_what_each_part_offers() {
    let names: Vec<String> = acts::settings()
        .iter()
        .map(|setting| setting["name"].as_str().unwrap().to_owned())
        .collect();
    for name in ["set_setting", "light", "set_timer"] {
        assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
    }
    // The light is one tool, not a function for each thing it does.
    let lights = names.iter().filter(|name| name.starts_with("light"));
    assert_eq!(lights.count(), 1, "{names:?}");
}

// The mind's side of the twelve rules that stay in code (`rules.rs`,
// `docs/brain-v3-rules-in-code.md`): whatever the model writes.

/// What the model was told of each call in its second round, by the call's id.
fn told_of(model: &Scripted) -> Vec<Value> {
    let asked = model.asked();
    asked[1]
        .messages
        .iter()
        .filter(|message| message["role"] == "tool")
        .map(|message| serde_json::from_str(message["content"].as_str().unwrap()).unwrap())
        .collect()
}

#[tokio::test]
async fn a_stop_before_the_acts_asks_none_of_them() {
    // R1, R4, R5: the person stopped the answer (the voice stopped reading it) before the model's
    // acts came. No nod and no setting after a stop.
    let stage = Stage {
        settings: vec![volume_down()],
        ..Stage::default()
    };
    let (mind, _, kept, stage) = acting(
        vec![
            Turn::says(&[])
                .calling(acts::ACT, json!({"name": "nod"}))
                .calling("set_setting", quieter_asked()),
            Turn::says(&["Done."]),
        ],
        stage,
    );
    let (tx, rx) = mpsc::channel(16);
    drop(rx);
    let heard = mind.hear(line("l-40", "nod and turn it down"), tx).await;
    assert!(stage.asked().is_empty(), "{:?}", stage.asked());
    assert_eq!(heard.ended, quiet::CUT);
    assert!(heard.decision.acts.is_empty());
    assert_eq!(heard.decision.quiet.as_deref(), Some(quiet::CUT));
    assert_eq!(kept.all(), [heard.decision]);
}

#[tokio::test]
async fn no_scope_the_gate_holds_holds_an_act_in_a_persons_turn() {
    // Contract 0.9 and 0.10: every act the mind calls for a line said to the lamp is the person's,
    // and no scope, `all` included, holds one. A person's turn is never held in part.
    for scope in ["move", "light", "all", "own"] {
        let mut world = standing();
        world["hold"] = json!([{"scope": scope, "why": "hand"}]);
        let stage = Stage {
            settings: vec![volume_down()],
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true})))
        .answering(BODY_MOVE, Ok(json!({"accepted": true})));
        let (mind, model, _, stage) = acting_in(
            world,
            vec![
                Turn::says(&[])
                    .calling(acts::ACT, json!({"name": "nod"}))
                    .calling("set_setting", quieter_asked()),
                Turn::says(&["It is quieter."]),
            ],
            stage,
        );
        let (decision, _) = hear(&mind, line("l-41", "nod and turn it down")).await;
        let asked: Vec<_> = stage.asked().into_iter().map(|(name, _, _)| name).collect();
        assert_eq!(asked, ["body/move", "act/call"], "{scope}");
        assert_eq!(decision.acts.len(), 2, "{scope}");
        assert!(
            told_of(&model).iter().all(|told| told["why"] != "held"),
            "{scope}"
        );
    }
}

#[tokio::test]
async fn the_gates_own_hold_never_holds_a_persons_line() {
    // Asleep, the gate holds the lamp's own acts (`own`). A line said to the lamp is a person's
    // ask, so its acts are asked.
    let mut world = standing();
    world["hold"] = json!([{"scope": "own", "why": "asleep"}]);
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let (mind, _, _, stage) = acting_in(
        world,
        vec![
            Turn::says(&[]).calling(acts::ACT, json!({"name": "nod"})),
            Turn::says(&["Yes."]),
        ],
        stage,
    );
    let (decision, _) = hear(&mind, line("l-42", "nod if you hear me")).await;
    assert_eq!(stage.asked().len(), 1);
    assert_eq!(
        decision.acts,
        [Act::new("body", "move", Some("nod".into()))]
    );
}

#[tokio::test]
async fn only_the_lamps_own_settings_reach_the_model() {
    // R11, R12: more may be offered one day; an act in a person's name never reaches the
    // model through it, and is refused if the model names it anyway.
    let send = json!({"name": "send_message", "description": "Send a message.",
                      "parameters": {"type": "object", "properties": {"to": {"type": "string"}}}});
    let light = json!({"name": "light", "description": "Change your own light.",
                       "parameters": {"type": "object", "properties": {"to": {"type": "string"}}}});
    let stage = Stage {
        settings: vec![volume_down(), send, light, json!({"name": "set_timer"})],
        ..Stage::default()
    };
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling("send_message", json!({"to": "mum"})),
            Turn::says(&["I can't send that."]),
        ],
        stage,
    );
    let (decision, _) = hear(&mind, line("l-44", "text mum")).await;
    assert_eq!(
        model.asked()[0].tools,
        [
            "act",
            "run_skill",
            "set_pose",
            "stop",
            "remember",
            "from_now_on",
            "not_any_more",
            "correct",
            "forget",
            "look",
            "go_to_sleep",
            "set_setting",
            "light",
            "set_timer",
            search::NAME,
            status::NAME,
            crate::remembered::RECALL,
            crate::time::THERE,
            crate::time::CALENDAR,
            acts::FORGET_ME,
            see::NAME
        ]
    );
    assert!(stage.asked().is_empty(), "{:?}", stage.asked());
    assert!(decision.acts.is_empty());
    assert_eq!(
        told_of(&model)[0],
        json!({"ok": false, "state": "not_done", "why": "unknown_function"})
    );
}

#[test]
fn the_rules_name_the_lamps_own_settings() {
    for own in ["set_setting", "light", "set_timer", "snooze_reminder"] {
        assert!(rules::lamps_own(own), "{own}");
    }
    for not_own in [
        "send_message",
        "forget",
        "rename",
        "install_skill",
        "run_task",
        "volume",
    ] {
        assert!(!rules::lamps_own(not_own), "{not_own}");
    }
}

#[tokio::test]
async fn the_voice_hanging_up_before_a_word_stops_the_acts() {
    // R1, R4, R5 on the chat door: the voice cuts the line (talked over, "stop", a hand) before
    // the model has written a word, and the model then asks a nod. The nod is never asked.
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let (mind, _, kept, stage) = acting(
        vec![
            Turn::says(&[""])
                .every(Duration::from_millis(300))
                .calling(acts::ACT, json!({"name": "nod"})),
            Turn::says(&["Nodding."]),
        ],
        stage,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(http::serve_identifying(
        listener,
        mind,
        |_, _| caller::Caller::Service(caller::VOICE_UNIT.into()),
        false,
    ));
    let ask = json!({"model": MODEL_NAME, "stream": true,
                     "messages": [{"role": "user", "content": "nod for me"}]})
    .to_string();
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nhost: 127.0.0.1\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{ask}",
        ask.len()
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(stream);
    let started = std::time::Instant::now();
    while kept.all().is_empty() && started.elapsed() < Duration::from_secs(3) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(stage.asked().is_empty(), "{:?}", stage.asked());
    let decision = &kept.all()[0];
    assert!(decision.acts.is_empty());
    assert_eq!(decision.quiet.as_deref(), Some(quiet::CUT));
}

/// The decision goes out with the first words, not at the end, however long the answer. It is
/// handed to the decisions' thread as they go (#11952), so it may land just after them.
#[tokio::test]
async fn the_decision_is_said_with_the_first_words() {
    let (mind, _, kept) = lamp(vec![
        Turn::says(&["One. ", "Two. ", "Three."]).every(Duration::from_millis(200)),
    ]);
    let (tx, mut rx) = mpsc::channel(16);
    let hearing = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-40", "count"), tx).await }
    });
    assert_eq!(rx.recv().await.unwrap(), "One. ");
    // Well before the next words, 200 ms on.
    let started = std::time::Instant::now();
    while kept.all().is_empty() && started.elapsed() < Duration::from_millis(150) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let told = kept.all();
    assert_eq!(told.len(), 1, "said with the first words, not at the end");
    assert!(told[0].said && told[0].quiet.is_none());
    while rx.recv().await.is_some() {}
    let heard = hearing.await.unwrap();
    assert_eq!(kept.all().len(), 1, "no act after the words: said once");
    assert_eq!(kept.all()[0], heard.decision);
}

/// A slow answer says where its time went: each ask of the model is kept with when it was asked
/// and when it came back, and the line's journal line tells them.
#[tokio::test]
async fn each_ask_of_the_model_is_timed_for_the_journal() {
    // The run fails, so what it came to is worded in a second call.
    let stage = Stage::default()
        .answering(SKILLS_RUN, Ok(json!({"accepted": true})))
        .ending(SKILLS_RUN, Duration::from_millis(5), Went::Failed, None);
    let (mind, _, _, _) = acting(
        vec![
            Turn::says(&["Sure. ", "Here goes. "])
                .every(Duration::from_millis(150))
                .calling("run_skill", json!({"skill": "dance"})),
            Turn::says(&["Done."]).every(Duration::from_millis(300)),
        ],
        stage,
    );
    let (out, mut rx) = mpsc::channel(16);
    let mut answer = Answer {
        feeling: None,
        held: None,
        feels: 0,
        out,
        said: false,
        acts: Vec::new(),
        spaced: true,
        written: Vec::new(),
        after_acts: false,
        told: 0,
        id: "d-1".into(),
        cause_id: "l-41".into(),
        asked_us: 1,
        also: Vec::new(),
        told_acts: None,
        called: 0,
        ask_first: false,
        pictured: false,
        first: None,
        rounds: Vec::new(),
        reads: None,
        started: std::time::Instant::now(),
        which: None,
        asks_first: None,
        was_asked: None,
        their_yes: None,
        several: crate::whose::Several::default(),
        asking: 0,
        came_of_yes: Vec::new(),
        work_stopped: Vec::new(),
        person: None,
        face_n: None,
        kept: Vec::new(),
        heard: false,
        stopped: None,
        text: String::new(),
        back_at: None,
        marks: marks::Marks::default(),
        waiting: Vec::new(),
        goes_on: false,
        marked: 0,
        begun: Vec::new(),
        sent_chars: 0,
        marks_out: None,
        forgot: false,
        heeded: false,
        chose_quiet: false,
        lookup_started: false,
        handed_on: false,
        wishes: Vec::new(),
        let_off: None,
        work_read: None,
        names_it: false,
        telling: crate::record::Telling::default(),
        pictures: Default::default(),
        view_us: 0,
    };
    let ended = mind.answer(0, &line("l-41", "dance"), &mut answer).await;
    assert_eq!(ended, ended::WHOLE);
    assert_eq!(rx.try_recv().unwrap(), "Sure. ");
    let [first, second] = answer.rounds[..] else {
        panic!("{:?}", answer.rounds);
    };
    let ms = Duration::from_millis;
    // The reads run at once, before the first ask: none took longer than the ask waited.
    let reads = answer.reads.expect("timed");
    assert!(reads.iter().all(|took| *took <= first.asked), "{reads:?}");
    let words = first.came.unwrap();
    assert!(answer.first.unwrap() >= words);
    assert!(words - first.asked >= ms(150));
    // Words, then an act 150 ms later in the same ask: the model's time, up to its end.
    assert!(first.done.unwrap() - words >= ms(150));
    assert!(second.asked >= first.done.unwrap());
    assert!(second.came.unwrap() - second.asked >= ms(300));
    assert!(second.done >= second.came);
    let round = |asked, came, done| Round {
        asked: ms(asked),
        came,
        done,
    };
    assert_eq!(
        told_rounds(&[
            round(40, Some(ms(400)), Some(ms(2_000))),
            round(2_010, None, None)
        ]),
        "; model 1: asked at 40 ms, begun at 400 ms, done at 2000 ms; \
         model 2: asked at 2010 ms, not begun, not done"
    );
    assert_eq!(told_rounds(&[]), "");
    assert_eq!(
        told_reads(&[ms(2), ms(0), ms(190), ms(4), ms(3), ms(1)]),
        "world 2 ms, time 0 ms, memory 190 ms, settings 4 ms, own lines 3 ms, learned 1 ms"
    );
}

/// A slow memory is told as memory's time, not as another read's.
#[tokio::test]
async fn a_read_is_timed_by_itself() {
    let slow = timed(async {
        tokio::time::sleep(Duration::from_millis(60)).await;
        "kept"
    });
    let ((kept, slow), ((), quick)) = tokio::join!(slow, timed(async {}));
    assert_eq!(kept, "kept");
    assert!(slow >= Duration::from_millis(60));
    assert!(quick < Duration::from_millis(50), "{quick:?}");
}

/// An act with nothing said is a whole answer on the chat door, with no words: not a 502 the
/// voice would say its failure line for.
#[tokio::test]
async fn an_act_with_nothing_said_ends_whole_on_the_chat_door() {
    let stage = Stage::default().answering(SKILLS_RUN, Ok(json!({"accepted": true})));
    let (mind, _, kept, _) = acting(
        vec![
            Turn::says(&[]).calling("run_skill", json!({"skill": "dance"})),
            Turn::says(&[]),
        ],
        stage,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(http::serve_identifying(
        listener,
        mind,
        |_, _| caller::Caller::Service(caller::VOICE_UNIT.into()),
        false,
    ));
    let ask = json!({"model": MODEL_NAME, "stream": true, "messages": [{"role": "user", "content": "dance"}]})
        .to_string();
    let (status, body) = post(address, "127.0.0.1", "application/json", &ask).await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(body.contains("\"finish_reason\":\"stop\""), "{body}");
    assert!(body.trim_end().ends_with("data: [DONE]"), "{body}");
    assert!(!body.contains("\"content\""), "{body}");
    assert_eq!(kept.all()[0].quiet.as_deref(), Some(quiet::ACTED));
}

/// On a lamp the key comes from the unit's credential (`--key-file`), not the voice's root-only
/// file the settings name: with it the model is made though the named key can't be read, and a
/// credential copy (0400, or 0440) passes the private-file checks.
#[test]
fn the_key_file_given_takes_the_place_of_the_one_the_settings_name() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("second");
    let settings = json!({"llm_base_url": "http://127.0.0.1:1/v1", "llm_model": "m",
        "llm_credential_file": dir.path().join("not-readable-here")});
    std::fs::write(&file, settings.to_string()).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o400)).unwrap();
    let key = dir.path().join("key");
    std::fs::write(&key, "k\n").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o400)).unwrap();
    assert!(crate::model::ChatModel::from_config(&file).is_err());
    assert!(crate::model::ChatModel::from_config_keyed(&file, Some(&key)).is_ok());
    assert!(crate::model::ChatModel::from_config_keyed(&file, None).is_err());
    // systemd's copy may show as read by its group; never by others, nor written by the group.
    for (mode, taken) in [(0o440, true), (0o444, false), (0o460, false)] {
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(mode)).unwrap();
        let made = crate::model::ChatModel::from_config_keyed(&file, Some(&key));
        assert_eq!(made.is_ok(), taken, "{mode:o}");
    }
}

/// The settings and the key are read as the voice reads its private files: a link, or a file
/// others may write, is refused, and a file that doesn't parse is named without its contents.
#[test]
fn the_settings_and_the_key_refuse_links_and_open_files() {
    use crate::model::Settings;
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key");
    std::fs::write(&key, "k").unwrap();
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let file = dir.path().join("second.json");
    let settings = json!({"llm_base_url": "http://127.0.0.1:1/v1", "llm_model": "m", "llm_credential_file": key});
    std::fs::write(&file, settings.to_string()).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(Settings::read(&file).unwrap().key().unwrap(), "k");
    let link = dir.path().join("link.json");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    assert!(
        Settings::read(&link)
            .unwrap_err()
            .to_string()
            .contains("a link")
    );
    let key_link = dir.path().join("key-link");
    std::os::unix::fs::symlink(&key, &key_link).unwrap();
    let linked = json!({"llm_base_url": "http://127.0.0.1:1/v1", "llm_model": "m", "llm_credential_file": key_link});
    std::fs::write(&file, linked.to_string()).unwrap();
    assert!(Settings::read(&file).unwrap().key().is_err());
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o622)).unwrap();
    assert!(
        Settings::read(&file)
            .unwrap_err()
            .to_string()
            .contains("open to others")
    );
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::write(&file, r#"{"llm_model": "secret-value", "llm_base_url": 7}"#).unwrap();
    let refused = Settings::read(&file).unwrap_err().to_string();
    assert!(
        refused.contains("line 1") && !refused.contains("secret-value"),
        "{refused}"
    );
}

/// A warm opens the connection ahead of a line: cold before, warm after, with the door's
/// `models` answered.
#[tokio::test]
async fn a_warm_opens_the_connection_ahead_of_a_line() {
    use crate::model::{ChatModel, Route};
    let (door, _, _) = lamp(vec![]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(http::serve_identifying(
        listener,
        door,
        |_, _| caller::Caller::Service(caller::VOICE_UNIT.into()),
        false,
    ));
    let route = Route {
        url: format!("http://{address}/v1/chat/completions"),
        model: MODEL_NAME.into(),
        extra: serde_json::Map::new(),
        deepseek: false,
    };
    let model = ChatModel::new(route, "local").unwrap();
    assert!(model.cold());
    model.warm().await;
    assert!(!model.cold());
}

#[tokio::test]
async fn a_hold_that_begins_between_two_acts_of_a_persons_turn_holds_neither() {
    // The line's world view and the first act's read see no hold; the gate holds the body's moves
    // before the second act is asked. A person's turn is never held in part (contract 0.10): the
    // second act is asked too, and the body keeps its own reflex to a hand.
    let mut held = standing();
    held["hold"] = json!([{"scope": "move", "why": "hand"}]);
    let senses = Changing(Mutex::new(vec![standing(), standing(), held]));
    let stage = Arc::new(
        Stage {
            settings: vec![volume_down()],
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true}))),
    );
    let model = Scripted::new(vec![
        Turn::says(&[])
            .calling("set_setting", quieter_asked())
            .calling(acts::ACT, json!({"name": "nod"})),
        Turn::says(&["It is quieter."]),
    ]);
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), Arc::new(senses), kept, stage.clone());
    let (decision, _) = hear(&mind, line("l-45", "turn it down and nod")).await;
    let asked: Vec<_> = stage.asked().into_iter().map(|(name, _, _)| name).collect();
    assert_eq!(asked, ["act/call", "body/move"]);
    assert_eq!(decision.acts.len(), 2);
    assert!(told_of(&model).iter().all(|told| told["why"] != "held"));
}

/// A desk with impulses standing, and what the person is doing.
struct Desk(Vec<pai_msgs::Impulse>, Option<(String, f32)>);

impl Senses for Desk {
    fn world(&self) -> Option<Value> {
        Some(standing())
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        self.0.clone()
    }
    fn doing(&self) -> Option<(String, f32)> {
        self.1.clone()
    }
    fn brief(&self, skill: &str) -> Option<String> {
        (skill == "welcome-back").then(|| "a warm hello back, and nothing more".to_owned())
    }
}

fn impulse(id: &str, skill: &str, kind: pai_msgs::ImpulseKind, words: bool) -> pai_msgs::Impulse {
    pai_msgs::Impulse {
        id: id.into(),
        skill: skill.into(),
        kind,
        words,
        plain: false,
        person: None,
        since_us: 1,
        until_us: 2,
        facts: [("away_min".to_owned(), pai_msgs::Fact::Number(45.0))].into(),
    }
}

fn moment_ask(ids: &[&str], deadline_ms: u32) -> pai_msgs::MindMomentRequest {
    serde_json::from_value(json!({
        "impulses": ids, "opening": "arrived", "deadline_ms": deadline_ms,
    }))
    .unwrap()
}

fn welcome_desk(
    turns: Vec<Turn>,
    stage: Stage,
) -> (Arc<Mind>, Arc<Scripted>, Arc<Kept>, Arc<Stage>) {
    use pai_msgs::ImpulseKind::{Moment, Owed};
    let model = Scripted::new(turns);
    let kept = Arc::new(Kept::default());
    let stage = Arc::new(stage);
    let desk = Desk(
        vec![
            impulse("welcome-1", "welcome-back", Moment, true),
            impulse("reminder-1", "reminders", Owed, true),
            impulse("glance-1", "glance", Moment, false),
        ],
        None,
    );
    let mind = Mind::new(model.clone(), Arc::new(desk), kept.clone(), stage.clone());
    (mind, model, kept, stage)
}

/// A person who begins a line once the voice has all the lamp's words cuts nothing: the record says
/// the remark ended whole, and what it asked still waits for their yes.
#[tokio::test]
async fn a_line_begun_after_all_the_words_were_said_does_not_make_them_cut() {
    let words = ["Welcome back, you were gone a while. ", "Good to see you."];
    let (mind, _, _, stage) = welcome_desk(vec![Turn::says(&words)], Stage::default());
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);
    let speaker = mind.clone();
    let decision = mind
        .moment(moment_ask(&["welcome-1"], 2_000), move |taken| {
            assert!(taken.said);
            speaker.newest.fetch_add(1, Ordering::SeqCst);
        })
        .await;
    assert!(decision.said);
    assert_eq!(stage.said.lock().unwrap().len(), 1);
    let ended = rows.try_iter().find(|row| row.what == "ended").unwrap();
    assert_eq!(ended.facts["ended"], "whole");
}

/// One sentence, complete only as the model finishes, was said whole: a question that short still
/// waits for its yes.
#[tokio::test]
async fn a_remark_of_one_sentence_ends_whole() {
    let (mind, _, _, stage) = welcome_desk(
        vec![Turn::says(&["What was that knock?"])],
        Stage::default(),
    );
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);
    let decision = mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
    assert!(decision.said);
    assert_eq!(stage.said.lock().unwrap().len(), 1);
    let ended = rows.try_iter().find(|row| row.what == "ended").unwrap();
    assert_eq!(ended.facts["ended"], "whole");
}

/// The choice's moment: the hello is worded in one call, said through the voice, and taken as soon
/// as the voice has its words. An owed impulse (its words stay with its
/// skill) and one without words are never taken.
#[tokio::test]
async fn a_moment_says_the_hello_through_the_voice_and_takes_it_at_its_first_words() {
    let (mind, model, kept, stage) = welcome_desk(
        vec![Turn::says(&[
            "Welcome back, you were gone a while. ",
            "Good to see you.",
        ])],
        Stage::default(),
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let decision = mind
        .moment(
            moment_ask(&["welcome-1", "reminder-1", "glance-1", "gone-1"], 2_000),
            move |taken| {
                tx.send(taken).unwrap();
            },
        )
        .await;
    let taken = rx.recv().unwrap();
    let came = taken;
    assert_eq!(
        (came.taken, came.said),
        (vec!["welcome-1".to_owned()], true)
    );
    let said = stage.said.lock().unwrap().clone();
    assert_eq!(
        said,
        [(
            format!("{}-s1", decision.id),
            "Welcome back, you were gone a while. Good to see you.".to_owned()
        )],
        "whole, in one ask"
    );
    // An ask caused by the decision, so the voice's outcome for it names the decision.
    assert_eq!(
        *stage.said_causes.lock().unwrap(),
        std::slice::from_ref(&decision.id)
    );
    let asked = model.asked();
    assert_eq!(asked.len(), 1, "one model call");
    assert!(asked[0].words.contains("welcome-back") && asked[0].words.contains("away_min"));
    assert!(
        !asked[0].words.contains("reminders"),
        "an owed impulse isn't worded by the mind"
    );
    assert!(asked[0].tools.is_empty());
    assert!(asked[0].system.starts_with(CHARACTER));
    assert_eq!(
        kept.all(),
        [Decision {
            id: decision.id.clone(),
            cause: "moment".into(),
            cause_id: "welcome-1".into(),
            also: vec![],
            acts: vec![],
            models: vec![],
            said: true,
            says: vec![format!("{}-s1", decision.id)],
            quiet: None,
            withheld: None,
            over: None,
        }]
    );
    bus_door::contract(&decision).unwrap().check().unwrap();
}

#[tokio::test]
async fn a_moment_with_nothing_the_mind_words_takes_nothing_at_once() {
    let (mind, model, kept, stage) = welcome_desk(vec![], Stage::default());
    let (tx, rx) = std::sync::mpsc::channel();
    mind.moment(
        moment_ask(&["reminder-1", "glance-1"], 2_000),
        move |taken| tx.send(taken).unwrap(),
    )
    .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (Vec::<String>::new(), false));
    assert!(model.asked().is_empty() && stage.said.lock().unwrap().is_empty());
    assert_eq!(
        kept.all()[0].quiet.as_deref(),
        Some(moment::quiet::NOTHING_TAKEN)
    );
}

/// Past the deadline nothing is said: the choice runs the skill itself, and the lamp never says one
/// thing twice. A voice that refuses is the same.
#[tokio::test]
async fn a_late_or_refused_moment_says_nothing_and_takes_nothing() {
    let (mind, _, kept, stage) = welcome_desk(
        vec![Turn::says(&["Welcome back. "]).every(Duration::from_millis(600))],
        Stage::default(),
    );
    let (tx, rx) = std::sync::mpsc::channel();
    mind.moment(moment_ask(&["welcome-1"], 500), move |taken| {
        tx.send(taken).unwrap()
    })
    .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (Vec::<String>::new(), false));
    assert!(stage.said.lock().unwrap().is_empty());
    assert_eq!(kept.all()[0].quiet.as_deref(), Some(moment::quiet::LATE));

    let refusing = Stage {
        voice_refuses: Some("busy"),
        ..Stage::default()
    };
    let (mind, _, kept, _) = welcome_desk(vec![Turn::says(&["Welcome back. ", "Hi."])], refusing);
    let (tx, rx) = std::sync::mpsc::channel();
    mind.moment(moment_ask(&["welcome-1"], 2_000), move |taken| {
        tx.send(taken).unwrap()
    })
    .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (Vec::<String>::new(), false));
    assert_eq!(kept.all()[0].quiet.as_deref(), Some(moment::quiet::VOICE));

    let slow = Stage {
        voice_takes: Duration::from_millis(800),
        ..Stage::default()
    };
    let (mind, _, kept, slow) = welcome_desk(vec![Turn::says(&["Welcome back. "])], slow);
    let (tx, rx) = std::sync::mpsc::channel();
    mind.moment(moment_ask(&["welcome-1"], 600), move |taken| {
        tx.send(taken).unwrap()
    })
    .await;
    let came = rx.recv().unwrap();
    // No answer from the voice is not a no: the ask is named, and its own end tells.
    assert_eq!(
        kept.all()[0].says,
        came.say.iter().cloned().collect::<Vec<_>>()
    );
    assert!(came.say.is_some());
    assert_eq!((came.taken, came.said), (Vec::<String>::new(), false));
    assert_eq!(kept.all()[0].quiet.as_deref(), Some(moment::quiet::LATE));
    // The voice never had the words in time: nothing was said (Scholes' P1 on #11867).
    assert!(slow.said.lock().unwrap().is_empty());
}

/// `mind/moment` takes `pai-act` by its unit, and its own user only where no unit names one:
/// off Linux, and in the virtual lamp's container (`LAMPOS_CONTAINER=1` exactly), as pai-skills
/// takes `skills/run`. On a lamp (no such variable) `pai-act`'s unit alone.
#[test]
fn the_moment_takes_pai_act_and_its_own_user_only_where_no_unit_names_one() {
    use pai_bus::service::Writer;
    use std::ffi::OsStr;
    let off_linux = cfg!(not(target_os = "linux"));
    for (container, own_user) in [
        (None, off_linux),
        (Some("0"), off_linux),
        (Some("yes"), off_linux),
        (Some("1"), true),
    ] {
        let callers = moment::callers_in(container.map(OsStr::new));
        assert_eq!(callers[0], moment::ACT, "{container:?}");
        assert_eq!(
            callers.contains(&Writer::same_user()),
            own_user,
            "{container:?}"
        );
        assert_eq!(callers.len(), 1 + usize::from(own_user), "{container:?}");
    }
}

/// `mind/moment` on the bus, as the choice asks it: the answer comes once the first words are taken.
#[cfg(not(target_os = "linux"))]
#[test]
fn the_choice_asks_the_moment_on_the_bus() {
    use std::sync::atomic::AtomicBool;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let (mind, _, _, stage) = welcome_desk(vec![Turn::says(&["Welcome back. "])], Stage::default());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let handle = runtime.handle().clone();
    let stop = Arc::new(AtomicBool::new(false));
    let driver = std::thread::spawn({
        let stop = stop.clone();
        move || {
            runtime.block_on(async move {
                while !stop.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            });
        }
    });
    // The choice as the kernel would name it, through the bus's test seam.
    let bound = pai_bus::service::Server::bind_private_for_test(
        &bus,
        "mind/moment",
        "pai_msgs/MindMoment",
        "mind",
        &[pai_bus::Writer::new("pai-test.service", "root")],
        pai_bus::service::Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-test.service".into()),
        },
    )
    .unwrap();
    let server = std::thread::spawn({
        let stop = stop.clone();
        move || moment::serve_on(bound, mind, handle, &stop)
    });
    let mut client =
        pai_bus::service::Client::new_private(&bus, "mind/moment", "pai_msgs/MindMoment", "choice")
            .unwrap();
    let ask = json!({"impulses": ["welcome-1"], "opening": "arrived", "deadline_ms": 2_000});
    let started = std::time::Instant::now();
    let reply = loop {
        match client.call("m-1", &ask, Duration::from_secs(3)) {
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotConnected | std::io::ErrorKind::PermissionDenied
                ) && started.elapsed() < Duration::from_secs(3) =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            answered => break answered.unwrap(),
        }
    };
    let say = reply["say"].as_str().unwrap_or_default().to_owned();
    assert!(
        say.starts_with("d-"),
        "the words' own ask is named: {reply}"
    );
    assert_eq!(
        reply,
        json!({"taken": ["welcome-1"], "said": true, "say": say})
    );
    assert_eq!(stage.said.lock().unwrap()[0].1, "Welcome back.");
    stop.store(true, Ordering::SeqCst);
    server.join().unwrap().unwrap();
    driver.join().unwrap();
}

/// The virtual lamp on a Mac: the door `pai-mind` binds itself ([`moment::serve`], no test seam)
/// takes the choice's own ask, made as the choice makes it. With no kernel to name the caller, only
/// a private door finds it by its reply socket: the public one refused it as `not allowed`, and
/// every hello and reminder of a scene went plain (tests-9674, 21 Dec).
#[cfg(not(target_os = "linux"))]
#[test]
fn on_a_mac_the_door_pai_mind_binds_takes_the_choice() {
    use std::sync::atomic::AtomicBool;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let (mind, _, _, stage) = welcome_desk(vec![Turn::says(&["Welcome back. "])], Stage::default());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let handle = runtime.handle().clone();
    let stop = Arc::new(AtomicBool::new(false));
    let driver = std::thread::spawn({
        let stop = stop.clone();
        move || {
            runtime.block_on(async move {
                while !stop.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            });
        }
    });
    let server = std::thread::spawn({
        let (stop, bus) = (stop.clone(), bus.clone());
        move || moment::serve(&bus, mind, handle, &stop)
    });
    let mut client =
        pai_bus::service::Client::new_private(&bus, "mind/moment", "pai_msgs/MindMoment", "choice")
            .unwrap();
    let ask = json!({"impulses": ["welcome-1"], "opening": "arrived", "deadline_ms": 2_000});
    let started = std::time::Instant::now();
    let reply = loop {
        match client.call("m-1", &ask, Duration::from_secs(3)) {
            Err(error)
                // Not bound yet, or bound and its permissions not set yet.
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotConnected | std::io::ErrorKind::PermissionDenied
                )
                    && started.elapsed() < Duration::from_secs(3) =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            answered => break answered.unwrap(),
        }
    };
    let say = reply["say"].as_str().unwrap_or_default().to_owned();
    assert!(
        say.starts_with("d-"),
        "the words' own ask is named: {reply}"
    );
    assert_eq!(
        reply,
        json!({"taken": ["welcome-1"], "said": true, "say": say})
    );
    assert_eq!(stage.said.lock().unwrap()[0].1, "Welcome back.");
    stop.store(true, Ordering::SeqCst);
    server.join().unwrap().unwrap();
    driver.join().unwrap();
}

/// The model's pieces go on as written: parts of words and stops keep no space between them, and
/// only the first words after the acts are spaced from those before (Builder 4's P1 on #11856).
#[tokio::test]
async fn parts_of_words_stay_whole_and_only_the_words_after_acts_get_a_space() {
    // The run fails, so what it came to is worded in a second call.
    let stage = Stage::default()
        .answering(SKILLS_RUN, Ok(json!({"accepted": true})))
        .ending(SKILLS_RUN, Duration::from_millis(5), Went::Failed, None);
    let (mind, _, _, _) = acting(
        vec![
            Turn::says(&["stand", "ing", ", and", " on."])
                .calling("run_skill", json!({"skill": "dance"})),
            Turn::says(&["Done", "."]),
        ],
        stage,
    );
    let (_, out) = hear(&mind, line("l-50", "dance")).await;
    assert_eq!(out.concat(), "standing, and on. Done. ");
    let (mind, _, _) = lamp(vec![Turn::says(&["Hello", ",", " it", "'s", " me."])]);
    let (_, out) = hear(&mind, line("l-51", "hi")).await;
    assert_eq!(out.concat(), "Hello, it's me. ");
}

/// Words the voice takes inside the choice's deadline are taken, its last 150 ms too: the choice
/// runs the skill only on this answer, so no second speaker can start (Core Loop's P1 on
/// #11915). Scholes' P1 on #11867 stopped them, when the choice still went on its own clock.
#[tokio::test]
async fn words_the_voice_takes_by_the_choices_deadline_are_taken() {
    let late = Stage {
        voice_takes: Duration::from_millis(500),
        ..Stage::default()
    };
    let (mind, _, kept, late) = welcome_desk(vec![Turn::says(&["Welcome back. "])], late);
    let (tx, rx) = std::sync::mpsc::channel();
    mind.moment(moment_ask(&["welcome-1"], 600), move |taken| {
        tx.send(taken).unwrap()
    })
    .await;
    let came = rx.recv().unwrap();
    assert_eq!(
        (came.taken, came.said),
        (vec!["welcome-1".to_owned()], true)
    );
    assert!(late.unsaid.lock().unwrap().is_empty());
    assert_eq!(kept.all()[0].quiet, None);
}

/// Words a voice took past the choice's deadline itself are stopped, and nothing is taken.
#[tokio::test]
async fn words_the_voice_takes_past_the_choices_deadline_are_stopped_and_nothing_is_taken() {
    let late = Stage {
        voice_takes: Duration::from_millis(700),
        voice_late: true,
        ..Stage::default()
    };
    let (mind, _, kept, late) = welcome_desk(vec![Turn::says(&["Welcome back. "])], late);
    let (tx, rx) = std::sync::mpsc::channel();
    let decision = mind
        .moment(moment_ask(&["welcome-1"], 600), move |taken| {
            tx.send(taken).unwrap()
        })
        .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (Vec::<String>::new(), false));
    assert_eq!(
        *late.unsaid.lock().unwrap(),
        [format!("goal-{}-s1", decision.id)]
    );
    assert_eq!(kept.all()[0].quiet.as_deref(), Some(moment::quiet::LATE));
}

/// The deadline is the choice's, from its ask's stamp: a moment read late has only what is left
/// of it, never a window of its own (Core Loop's P1 on #11915).
#[tokio::test]
async fn a_moment_read_late_has_only_what_is_left_of_the_choices_deadline() {
    // 2 s asked, and 1.9 s of it gone before the mind read it: the voice's 200 ms is past it.
    let stage = Stage {
        voice_takes: Duration::from_millis(200),
        ..Stage::default()
    };
    let (mind, _, kept, stage) = welcome_desk(vec![Turn::says(&["Welcome back. "])], stage);
    let (tx, rx) = std::sync::mpsc::channel();
    let by = std::time::Instant::now() + Duration::from_millis(100);
    mind.moment_by(moment_ask(&["welcome-1"], 2_000), by, move |taken| {
        tx.send(taken).unwrap()
    })
    .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (Vec::<String>::new(), false));
    assert!(stage.said.lock().unwrap().is_empty());
    assert_eq!(kept.all()[0].quiet.as_deref(), Some(moment::quiet::LATE));
    // Read past it: nothing begun at all.
    let (tx, rx) = std::sync::mpsc::channel();
    let gone = std::time::Instant::now();
    mind.moment_by(moment_ask(&["welcome-1"], 2_000), gone, move |taken| {
        tx.send(taken).unwrap()
    })
    .await;
    assert!(rx.recv().unwrap().taken.is_empty());
    assert!(stage.said.lock().unwrap().is_empty());
}

/// Every clause the model writes is said, the ones that came in the first words' piece too
/// (Scholes' P2 on #11867).
#[tokio::test]
async fn no_clause_of_the_first_piece_is_lost() {
    let (mind, _, _, stage) = welcome_desk(
        vec![Turn::says(&[
            "Welcome back! It's been a while. ",
            "Good to see you.",
        ])],
        Stage::default(),
    );
    mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
    let said: Vec<String> = stage
        .said
        .lock()
        .unwrap()
        .iter()
        .map(|(_, text)| text.clone())
        .collect();
    assert_eq!(said, ["Welcome back! It's been a while. Good to see you."]);
}

/// A rest the model is slow to write doesn't hold the first words: they go alone, and all of it
/// follows them, what came while it was waited for included.
#[tokio::test]
async fn a_rest_not_written_soon_follows_the_first_words() {
    let (mind, _, _, stage) = welcome_desk(
        vec![
            Turn::says(&[
                "Welcome back! ",
                "It's been ",
                "a while. ",
                "Good to see you.",
            ])
            .every(Duration::from_millis(200)),
        ],
        Stage::default(),
    );
    let decision = mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
    assert!(decision.said);
    assert_eq!(
        *stage.said.lock().unwrap(),
        [
            (format!("{}-s1", decision.id), "Welcome back!".to_owned()),
            (
                format!("{}-s2", decision.id),
                "It's been a while. Good to see you.".to_owned()
            )
        ]
    );
    // Both asks are named, in order: the talk isn't over with the first (contract 0.115).
    let asks: Vec<String> = (1..=2).map(|n| format!("{}-s{n}", decision.id)).collect();
    assert_eq!(decision.says, asks);
}

/// A person's line that comes while the words are written: the moment says nothing.
#[tokio::test]
async fn a_line_while_the_words_are_written_leaves_the_moment_unsaid() {
    let (mind, _, kept, stage) = welcome_desk(
        vec![
            Turn::says(&["Welcome back. "]).every(Duration::from_millis(300)),
            Turn::says(&["Yes?"]),
        ],
        Stage::default(),
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let moment = tokio::spawn({
        let mind = mind.clone();
        async move {
            mind.moment(moment_ask(&["welcome-1"], 2_000), move |taken| {
                tx.send(taken).unwrap()
            })
            .await
        }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    hear(&mind, line("l-60", "hey lamp")).await;
    moment.await.unwrap();
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (Vec::<String>::new(), false));
    assert!(stage.said.lock().unwrap().is_empty());
    assert!(
        kept.all()
            .iter()
            .any(|d| d.quiet.as_deref() == Some(moment::quiet::SUPERSEDED))
    );
}

/// What a person is doing holds the lamp's own words on the lamp, and never reaches the model
/// (contract 0.5): on a call, a moment takes nothing; working, it goes on, with nothing of it in the
/// prompt.
#[tokio::test]
async fn a_call_holds_the_moment_and_what_a_person_does_never_reaches_the_model() {
    use pai_msgs::ImpulseKind::Moment;
    let desk = |doing: Option<(&str, f32)>| {
        Desk(
            vec![impulse("welcome-1", "welcome-back", Moment, true)],
            doing.map(|(kind, sure)| (kind.to_owned(), sure)),
        )
    };
    for (doing, taken) in [
        (Some(("on_a_call", 0.8)), false),
        (Some(("on_a_call", 0.3)), true),
        (Some(("working", 0.9)), true),
        (None, true),
    ] {
        let model = Scripted::new(vec![Turn::says(&["Welcome back. "])]);
        let kept = Arc::new(Kept::default());
        let stage = Arc::new(Stage::default());
        let mind = Mind::new(
            model.clone(),
            Arc::new(desk(doing)),
            kept.clone(),
            stage.clone(),
        );
        let (tx, rx) = std::sync::mpsc::channel();
        mind.moment(moment_ask(&["welcome-1"], 2_000), move |taken| {
            tx.send(taken).unwrap()
        })
        .await;
        let got = rx.recv().unwrap();
        assert_eq!(got.said, taken, "{doing:?}");
        if taken {
            let asked = &model.asked()[0];
            // The moments it is taught by say "doing" too.
            let system = asked.system.replace(&marks::note(&library::todays()), "");
            for word in ["on_a_call", "working", "doing"] {
                assert!(
                    !system.contains(word) && !asked.words.contains(word),
                    "{word} in the prompt"
                );
            }
        } else {
            assert!(model.asked().is_empty());
            assert_eq!(
                kept.all()[0].quiet.as_deref(),
                Some(moment::quiet::ON_A_CALL)
            );
        }
    }
}

/// Each taken impulse is worded by its skill's own brief (`skills/brief`, contract 0.7), and a
/// skill with none by the mind's one plain line; the moment's ask never lets advice or remarks on
/// health, body or looks through.
#[tokio::test]
async fn a_moment_words_each_impulse_by_its_skills_brief() {
    use pai_msgs::ImpulseKind::{Moment, Own};
    let model = Scripted::new(vec![Turn::says(&["Welcome back. "])]);
    let desk = Desk(
        vec![
            impulse("welcome-1", "welcome-back", Moment, true),
            impulse("seen-1", "seen-drink", Own, true),
        ],
        None,
    );
    let mind = Mind::new(
        model.clone(),
        Arc::new(desk),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
    );
    mind.moment(moment_ask(&["welcome-1", "seen-1"], 2_000), |_| {})
        .await;
    let words = &model.asked()[0].words;
    assert!(
        words.contains(
            "welcome-back (a moment that fits); how to word it: a warm hello back, and nothing more"
        ),
        "{words}"
    );
    assert!(
        words.contains(&format!(
            "seen-drink (something you want yourself); how to word it: {}",
            moment::PLAIN_BRIEF
        )),
        "{words}"
    );
    assert!(
        words.contains("Leave advice, and the person's health, body and looks, out of it."),
        "{words}"
    );
}

/// A desk whose memory answers, and the recalls it was asked: by what id, with what words.
struct Remembering(Desk, Mutex<Vec<(String, String)>>);

impl Senses for Remembering {
    fn world(&self) -> Option<Value> {
        self.0.world()
    }
    fn recall(&self, line: &str, words: &str) -> Vec<String> {
        self.1
            .lock()
            .unwrap()
            .push((line.to_owned(), words.to_owned()));
        vec!["earlier, heard: back from lunch; said: welcome back".to_owned()]
    }
    fn impulses(&self) -> Vec<pai_msgs::Impulse> {
        self.0.impulses()
    }
}

/// A moment asks memory once, as a line does, by its decision's id and with its taken skills and
/// state facts as words, and what memory recalled reaches the model's call.
#[tokio::test]
async fn a_moment_asks_memory_and_the_model_hears_what_it_recalled() {
    use pai_msgs::ImpulseKind::{Moment, Owed};
    let mut hello = impulse("welcome-1", "welcome-back", Moment, true);
    hello.facts.insert(
        "from".to_owned(),
        pai_msgs::Fact::State("lunch_break".to_owned()),
    );
    let senses = Arc::new(Remembering(
        Desk(
            vec![hello, impulse("reminder-1", "reminders", Owed, true)],
            None,
        ),
        Mutex::new(Vec::new()),
    ));
    let model = Scripted::new(vec![Turn::says(&["Welcome back. "])]);
    let mind = Mind::new(
        model.clone(),
        senses.clone(),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
    );
    let decision = mind
        .moment(moment_ask(&["welcome-1", "reminder-1"], 2_000), |_| {})
        .await;
    assert_eq!(
        *senses.1.lock().unwrap(),
        [(decision.id.clone(), "welcome back lunch break".to_owned())],
        "one recall, the owed impulse's skill not in it"
    );
    let asked = model.asked();
    assert!(
        asked[0]
            .system
            .contains("earlier, heard: back from lunch; said: welcome back"),
        "{}",
        asked[0].system
    );
    assert!(decision.said);
}

/// The words a moment recalls by: skills and states, never numbers or flags.
#[test]
fn a_moment_recalls_by_its_skills_and_states() {
    use pai_msgs::ImpulseKind::Own;
    let mut drink = impulse("seen-1", "seen_drink", Own, true);
    drink
        .facts
        .insert("cup".to_owned(), pai_msgs::Fact::State("empty".to_owned()));
    drink
        .facts
        .insert("late".to_owned(), pai_msgs::Fact::Flag(true));
    assert_eq!(moment::recall_words(&[drink]), "seen drink empty");
    assert_eq!(moment::recall_words(&[]), "");
}

#[test]
fn a_brief_is_one_short_line_or_none() {
    assert_eq!(
        bus_door::brief_of(&json!({"brief": " say it softly "})).as_deref(),
        Some("say it softly")
    );
    assert_eq!(bus_door::brief_of(&json!({"brief": null})), None);
    assert_eq!(bus_door::brief_of(&json!({"brief": "two\nlines"})), None);
    assert_eq!(bus_door::brief_of(&json!({"brief": "x".repeat(301)})), None);
    assert_eq!(bus_door::brief_of(&json!({})), None);
}

/// A line with no words (a sound, a touch, an empty message) is answered by staying quiet: a whole
/// answer with no words, never a 400 the voice or the eval would read as not played (#11892).
#[tokio::test]
async fn a_line_with_no_words_is_a_quiet_whole_answer_on_the_chat_door() {
    let (mind, model, kept) = lamp(vec![]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(http::serve_identifying(
        listener,
        mind,
        |_, _| caller::Caller::Service(caller::VOICE_UNIT.into()),
        false,
    ));
    for content in ["", "   "] {
        let ask = json!({"model": MODEL_NAME, "stream": true,
            "messages": [{"role": "user", "content": content}]})
        .to_string();
        let (status, body) = post(address, "127.0.0.1", "application/json", &ask).await;
        assert_eq!(status, "HTTP/1.1 200 OK", "{content:?}");
        assert!(body.trim_end().ends_with("data: [DONE]"), "{body}");
        assert!(!body.contains("\"content\""), "{body}");
    }
    assert!(model.asked().is_empty(), "no words never reach the model");
    assert!(
        kept.all()
            .iter()
            .all(|d| d.quiet.as_deref() == Some(quiet::NO_WORDS))
    );
}

/// `schedule/due` with one thing the lamp does itself, and nothing to be said.
fn yours_due(delivery: u64) -> pai_msgs::ScheduleDue {
    let due: pai_msgs::ScheduleDue = serde_json::from_value(json!({
        "stamp": {"sequence": 1, "at_us": 5, "clock_id": "boot-1"}, "store_id": "0a1b2c3d".repeat(4),
        "revision": 7, "enabled": true, "ready": true, "pending": 0, "waiting_for_clock": 0,
        "yours": [{"id": 4, "delivery": delivery, "due_unix_ms": 1_000, "late": false}]}))
    .unwrap();
    due.check().unwrap();
    due
}

/// `pai-schedule`'s answer to whatever is asked of it: it has one thing the lamp does itself.
fn schedule_has(text: &str) -> Value {
    json!({"ok": true, "store_id": "0a1b2c3d".repeat(4), "revision": 7, "id": 4,
        "local": "2026-12-28T19:00", "person": "p-00000000000000aa", "asked_ago_ms": 60_000, "due_ago_ms": 0,
        "item": {"id": 4, "delivery": 1, "kind": "reminder", "text": text, "you_do_it": true}})
}

/// Whose job it is then goes with the call: the lamp's own is kept by `pai-schedule` as that, with who
/// asked; one to be reminded of goes the way it went, with nothing of this in it, also when the model
/// says in so many words that it isn't the lamp's (the functions refuse what they don't know). Refused, the model is told why, and nothing of it
/// is done at once.
#[tokio::test]
async fn whose_job_it_is_then_is_kept_with_it() {
    let at = json!({"text": "look up what's on at eight", "time": "19:00"});
    let after = json!({"text": "look up what's on at eight", "seconds": 60});
    let mut daily = at.clone();
    daily["every"] = json!("daily");
    for (function, args, yours, refused) in [
        ("set_reminder", &at, Some(true), false),
        ("set_reminder", &at, Some(true), true),
        ("set_reminder", &at, None, false),
        ("set_reminder", &at, Some(false), false),
        ("set_timer", &after, Some(false), false),
        ("repeat_reminder", &daily, Some(false), false),
    ] {
        let mut args = args.clone();
        if let Some(yours) = yours {
            args["yours"] = json!(yours);
        }
        let yours = yours == Some(true);
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(function, args),
            Turn::says(&["At seven, then."]),
        ]);
        let reply = match refused {
            true => json!({"ok": false, "error": "full", "message": "There are already 128."}),
            false => schedule_has("look up what's on at eight"),
        };
        let stage = Stage {
            settings: (pai_schedule::tools::catalog()
                .iter()
                .map(|tool| json!(tool)))
            .collect(),
            ..Stage::default()
        };
        let stage = Arc::new(stage.answering(acts::SCHEDULE_CALL, Ok(reply)));
        let senses = Given {
            world: Some(standing()),
            recalled: vec![],
            recall_wait: Duration::ZERO,
        };
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), Arc::new(senses), kept.clone(), stage.clone());
        hear(
            &mind,
            said_by("l-7", "At seven, look up what's on at eight", Some(1)),
        )
        .await;
        let sets: Vec<Value> = (stage.asked().into_iter())
            .filter(|(service, _, body)| {
                *service == acts::SCHEDULE_CALL.name && body["op"] == "set_yours"
            })
            .map(|(_, _, body)| body)
            .collect();
        assert_eq!(sets.len(), usize::from(yours && !refused));
        let went: Vec<Value> = (stage.asked().into_iter())
            .filter(|(service, ..)| *service == ACT_CALL.name)
            .map(|(_, _, body)| body["action"].clone())
            .collect();
        assert_eq!(
            went.len(),
            usize::from(!yours),
            "a reminder of theirs goes as it did"
        );
        for action in went {
            assert_eq!(action["what"], function);
            assert!(action["args"].get("yours").is_none(), "{action}");
            assert!(pai_schedule::tools::asked(function, &action["args"]).is_ok());
        }
        if let [set] = sets.as_slice() {
            assert_eq!(set["text"], "look up what's on at eight");
            assert_eq!(
                (&set["when"]["kind"], &set["when"]["time"]),
                (&json!("at"), &json!("19:00"))
            );
        }
        if yours {
            let told = &told_of_acts(&model)[0];
            assert_eq!(told["ok"], !refused);
            assert_eq!(told["error"] == "full", refused);
            let acts = kept.all().pop().unwrap().acts;
            let setting = if refused { "full" } else { "accepted" };
            assert_eq!(
                acts,
                [Act::new("schedule", "set_reminder", Some(setting.into()))]
            );
        }
    }
}

/// Come due, the lamp does it as the line of theirs it is, with all its functions, and once. It waits
/// while something is being said, and `pai-schedule` lets it go when the answer is over. A model that
/// fails did nothing of it: then it is told as a reminder is.
#[tokio::test]
async fn come_due_the_lamp_does_it_and_tells_what_came_of_it() {
    let light = "at ten, dim your light";
    let bed = "at eleven, if I'm still at the desk, tell me to go to bed";
    for (text, answer, fails) in [
        (light, Turn::says(&[]).ending(End::Failed), true),
        (light, Turn::says(&[]), true),
        (bed, Turn::says(&[]), true),
        (bed, Turn::says(&["[quiet]"]).ending(End::Failed), true),
        (bed, Turn::says(&["[qui", "et]"]), false),
        (light, Turn::says(&["It's dimmed now."]), false),
    ] {
        let model = Scripted::new(vec![answer]);
        let stage = Stage {
            says_end: Some(Went::Did),
            ..Stage::default()
        };
        let stage = Arc::new(stage.answering(acts::SCHEDULE_CALL, Ok(schedule_has(text))));
        let mind = Mind::new(
            model.clone(),
            Arc::new(Aware(None)),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let on = tokio::runtime::Handle::current();
        let due = yours_due(1);
        let told = |op: &str| {
            let asked = stage.asked();
            asked.iter().filter(|(_, _, body)| body["op"] == op).count()
        };
        mind.aloud.store(1, Ordering::SeqCst);
        mind.due_yours(&due, &on);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(model.asked().is_empty(), "something is being said");
        mind.aloud.store(0, Ordering::SeqCst);
        let mut instead = false;
        for _ in 0..200 {
            mind.due_yours(&due, &on);
            instead = mind.said_instead(due.clone()).oldest.is_some();
            if told("ack") > 0 || instead {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!((told("ack") > 0, instead), (!fails, fails));
        assert_eq!((model.asked().len(), told("get")), (1, 1), "once");
        let asked = &model.asked()[0];
        assert!(
            asked.words.contains(&format!("{:?}", text)),
            "{}",
            asked.words
        );
        assert!(asked.words.contains("they asked you to do this at"));
        assert!(asked.tools.iter().any(|tool| tool == search::NAME));
        assert!(
            asked.tools.iter().any(|tool| tool == see::NAME),
            "as a line of theirs"
        );
        if !fails && text == bed {
            assert!(stage.said.lock().unwrap().is_empty());
        } else if !fails {
            assert_eq!(
                stage.said.lock().unwrap()[0].1.trim_end(),
                "It's dimmed now."
            );
            // The next occurrence of a repeated one is done anew.
            mind.due_yours(&yours_due(2), &on);
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(model.asked().len(), 2);
        }
    }
}

/// A search has its own telling. The silent round after it owes no failure. A rejected
/// search with the same empty answer still leaves the job unfinished.
#[tokio::test]
async fn a_scheduled_search_owns_its_result_even_without_an_intro() {
    for query in ["train to York", ""] {
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(search::NAME, json!({"query": query})),
            Turn::says(&[]),
        ]);
        let stage = Arc::new(
            Stage {
                says_end: Some(Went::Did),
                ..Stage::default()
            }
            .answering(acts::SCHEDULE_CALL, Ok(schedule_has("check the train"))),
        );
        let mind = Mind::new(
            model,
            Arc::new(Aware(None)),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let on = tokio::runtime::Handle::current();
        let due = yours_due(1);
        let ack = || stage.asked().iter().any(|(_, _, body)| body["op"] == "ack");
        let failed = || mind.said_instead(due.clone()).oldest.is_some();
        let mut told = false;
        for _ in 0..200 {
            mind.due_yours(&due, &on);
            if failed() || ack() {
                break;
            }
            mind.tell_found();
            if !told && let Some(request) = stage.requests.lock().unwrap().first() {
                assert!(!ack());
                stage.say_ends(&request.id, "found");
                told = true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(
            (told, ack(), failed()),
            if query.is_empty() {
                (false, false, true)
            } else {
                (true, true, false)
            }
        );
    }
}

/// A due job is a person's request. Even behind a brief gesture and a claim, it can still call the
/// lasting setting. A question on that same job waits for an answer.
#[tokio::test]
async fn a_missed_job_gets_the_same_look_behind_its_words() {
    for (words, dim) in [
        ("[dim] I missed it. I've dimmed it now.", true),
        ("I've dimmed it now.", true),
        ("Shall I dim it now?", false),
    ] {
        let look = Turn::says(&["nothing"]).undone();
        let look = if dim {
            look.calling("light", json!({"to": "dimmer"}))
        } else {
            look
        };
        let model = Scripted::new(vec![Turn::says(&[words]), look]);
        let mut job = schedule_has("dim your light");
        job["missed"] = json!(true);
        job["asked_ago_ms"] = json!(3_600_000);
        job["due_ago_ms"] = json!(240_000);
        let stage = Stage {
            settings: acts::settings(),
            says_end: Some(Went::Did),
            ..Stage::default()
        }
        .answering(acts::SCHEDULE_CALL, Ok(job))
        .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"ok": true}})))
        .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None);
        let stage = Arc::new(stage);
        let mind = Mind::new(
            model.clone(),
            Arc::new(Room {
                world: Mutex::new(Some(json!({"people": [{
                    "track": "f1", "ids": ["f1"], "person": "p-00000000000000aa",
                    "face": {"n": 1, "ids": ["f1"]}
                }]}))),
                ..Room::default()
            }),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let on = tokio::runtime::Handle::current();
        let due = yours_due(1);
        for _ in 0..200 {
            mind.due_yours(&due, &on);
            if stage.asked().iter().any(|(_, _, body)| body["op"] == "ack") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let asks = model.asked();
        assert_eq!(asks.len(), 2, "{words}");
        let shown = &asks[1].messages;
        let claim = shown[shown.len() - 2]["content"].as_str().unwrap();
        assert!(
            claim.contains(if dim { "dimmed it now" } else { "Shall I dim" }),
            "{claim}"
        );
        assert_eq!(shown.last(), undone::shown(None, false).last());
        assert!(asks[1].tools.iter().any(|tool| tool == "light"));
        let calls = stage.asked();
        let ack = calls
            .iter()
            .position(|(_, _, body)| body["op"] == "ack")
            .unwrap();
        let lights: Vec<_> = calls
            .iter()
            .enumerate()
            .filter(|(_, (_, _, body))| body["action"]["what"] == "light")
            .map(|(i, (_, _, body))| (i, &body["action"]["args"]))
            .collect();
        assert_eq!(lights.len(), usize::from(dim), "{words}: {calls:?}");
        if dim {
            assert!(lights[0].0 < ack);
            assert_eq!(lights[0].1, &json!({"to": "dimmer"}));
        }
    }
}

/// The line it is done by says what is so: when they asked and for when, the time now, and whether whoever
/// asked is there. The lamp was shut or off at that time, as `pai-schedule` says, it saw itself, or it
/// can't know, having begun only since: then it is told to do nothing of it, to say so, and to ask. Being
/// told is all that is left of it, so it waits until who asked is there.
#[tokio::test]
async fn the_lamps_own_job_is_told_when_it_was_for_and_who_is_there() {
    let (ana, ben) = ("p-00000000000000aa", "p-00000000000000bb");
    let world = |person: Option<&str>| {
        let people = person.map(|person| {
            json!({"track": "f1", "ids": ["f1"], "person": person,
                "face": {"n": 1, "ids": ["f1"]}})
        });
        Some(json!({"people": people.into_iter().collect::<Vec<_>>()}))
    };
    // (who is there first; off, shut, or begun since; missed)
    for (first, off, shut, since, missed) in [
        (Some(ana), false, false, false, false),
        (Some(ben), false, false, false, false),
        (None, false, false, false, false),
        (Some(ben), true, false, false, true),
        (None, true, false, false, true),
        (Some(ana), false, true, false, true),
        (None, false, false, true, true),
    ] {
        let model = Scripted::new(vec![Turn::says(&["[quiet]"])]);
        let mut has = schedule_has("dim your light");
        has["missed"] = json!(off);
        if since {
            has["due_ago_ms"] = json!(60_000);
        }
        let stage = Arc::new(Stage::default().answering(acts::SCHEDULE_CALL, Ok(has)));
        let room = Arc::new(Room {
            world: Mutex::new(world(first)),
            ..Room::default()
        });
        room.shut.store(shut, Ordering::SeqCst);
        let mind = Mind::new(
            model.clone(),
            room.clone(),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let on = tokio::runtime::Handle::current();
        mind.due_yours(&yours_due(1), &on);
        room.shut.store(false, Ordering::SeqCst);
        if missed && first != Some(ana) {
            for _ in 0..5 {
                mind.due_yours(&yours_due(1), &on);
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert!(model.asked().is_empty(), "nobody to tell it to");
            let acked = stage.asked().iter().any(|(_, _, body)| body["op"] == "ack");
            assert!(!acked, "and it isn't let go");
            *room.world.lock().unwrap() = world(Some(ana));
        }
        for _ in 0..200 {
            mind.due_yours(&yours_due(1), &on);
            if !model.asked().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let zone = pai_local_time::LocalTime::zone("system").unwrap();
        let ago = |ms: u64| time::at(&zone, crate::clock::wall_ms().unwrap() - ms);
        let words = model.asked()[0].words.clone();
        // Told a moment ago: the minute may have turned since.
        let asked =
            [60_000, 62_000].map(|ms| format!("At {} they asked you to do this at ", ago(ms)));
        assert!(asked.iter().any(|asked| words.contains(asked)), "{words}");
        assert!(words.contains(": \"dim your light\"."), "{words}");
        let there = missed || first == Some(ana);
        assert_eq!(words.contains("isn't in view"), !there, "{words}");
        assert_eq!(words.contains("Do nothing of it now"), missed, "{words}");
        assert_eq!(words.contains("Do it now as they asked it"), !missed);
        // What it looks up for them waits for them, though this line may have no face of theirs.
        let line = mind.doing.lock().unwrap()[0].line().to_owned();
        assert_eq!(mind.asked_before(&line).as_deref(), Some(ana));
        assert!(mind.asked_before("l-1").is_none());
        // Nobody says it now, so it is no yes to a picture while they don't want to be watched.
        assert!(mind.at_its_time(&line) && !mind.at_its_time("l-1"));
    }
}

/// Muted before a word of it came, it is put off, and the model is asked again once the lamp is open:
/// under a line of its own, since one that a mute ended counts as answered. Only then is it let go.
#[tokio::test]
async fn muted_as_it_begins_the_lamps_own_job_is_done_once_it_is_open() {
    let slow = Turn::says(&["Eight o'clock: ", "a film."]).every(Duration::from_millis(400));
    let model = Scripted::new(vec![slow, Turn::says(&["A film is on."])]);
    let stage = Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    };
    let has = schedule_has("look up what's on at eight");
    let stage = Arc::new(stage.answering(acts::SCHEDULE_CALL, Ok(has)));
    let room = Arc::new(Room::default());
    let mind = Mind::new(
        model.clone(),
        room.clone(),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let on = tokio::runtime::Handle::current();
    let acks = || {
        let asked = stage.asked();
        asked
            .iter()
            .filter(|(_, _, body)| body["op"] == "ack")
            .count()
    };
    let line = || mind.doing.lock().unwrap()[0].line().to_owned();
    mind.due_yours(&yours_due(1), &on);
    let first = line();
    while model.asked().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // Muted, and open again.
    for open in [true, false, true] {
        room.judged.keep_may_say(&may_say(open));
    }
    for _ in 0..300 {
        mind.due_yours(&yours_due(1), &on);
        if acks() > 0 {
            break;
        }
        assert!(model.asked().len() < 3);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!((model.asked().len(), acks()), (2, 1));
    assert_ne!(line(), first);
    let said = stage.said.lock().unwrap().clone();
    assert_eq!(said.last().unwrap().1.trim_end(), "A film is on.");
}

/// One that was missed waits for Ana, who is away. Ben's, due since, is done at its time all the same, and
/// Ana's is told once she is there.
#[tokio::test]
async fn a_job_that_waits_to_be_told_holds_no_later_one_up() {
    /// `pai-schedule` with Ana's, missed, and Ben's.
    struct Two(Stage);
    impl acts::Actors for Two {
        fn ask(&self, service: acts::Service, id: &str, body: &Value) -> Result<Value, String> {
            let reply = self.0.ask(service, id, body)?;
            let (text, person, missed) = match body["id"].as_u64() {
                Some(4) => ("dim your light", "p-00000000000000aa", true),
                _ => ("look up the news", "p-00000000000000bb", false),
            };
            let mut reply = reply;
            (reply["person"], reply["missed"]) = (json!(person), json!(missed));
            reply["item"]["text"] = json!(text);
            Ok(reply)
        }
        fn act(&self, request: &pai_msgs::ActRequest) -> Result<pai_msgs::ActAskReply, String> {
            self.0.act(request)
        }
        fn settings(&self) -> Vec<Value> {
            self.0.settings()
        }
        fn say_piece(
            &self,
            id: &str,
            cause: &str,
            piece: &pai_msgs::TalkPiece,
            answers: &str,
        ) -> Result<(), String> {
            self.0.say_piece(id, cause, piece, answers)
        }
        fn outcome(&self, ask: &str, by: std::time::Instant) -> Option<RobotOutcome> {
            self.0.outcome(ask, by)
        }
    }
    let world = |person: &str| {
        Some(
            json!({"people": [{"track": "f1", "ids": ["f1"], "person": person,
            "face": {"n": 1, "ids": ["f1"]}}]}),
        )
    };
    let model = Scripted::new(vec![Turn::says(&["Done."]), Turn::says(&["I missed it."])]);
    let stage = Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    };
    let two = Arc::new(Two(
        stage.answering(acts::SCHEDULE_CALL, Ok(schedule_has("")))
    ));
    let room = Arc::new(Room {
        world: Mutex::new(world("p-00000000000000bb")),
        ..Room::default()
    });
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), room.clone(), kept, two.clone());
    let on = tokio::runtime::Handle::current();
    let mut due = yours_due(1);
    let mut bens = due.yours[0].clone();
    bens.id = 5;
    due.yours.push(bens);
    let acked = |id: u64| {
        let asked = two.0.asked();
        let mut asked = asked.iter();
        asked.any(|(_, _, body)| body["op"] == "ack" && body["id"] == id)
    };
    for (id, text) in [(5, "look up the news"), (4, "dim your light")] {
        for _ in 0..200 {
            mind.due_yours(&due, &on);
            if acked(id) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(acked(id), "{text}");
        assert!(model.asked().last().unwrap().words.contains(text));
        if id == 5 {
            assert!(!acked(4), "nobody is there to be told that");
            assert!(
                model.asked()[0]
                    .words
                    .contains("Do it now as they asked it")
            );
            due.yours.retain(|notice| notice.id == 4);
            *room.world.lock().unwrap() = world("p-00000000000000aa");
        }
    }
    assert_eq!(model.asked().len(), 2);
    assert!(model.asked()[1].words.contains("Do nothing of it now"));
}

#[tokio::test]
async fn skip_reminder_reaches_schedule_once_without_a_cancel_or_a_new_set() {
    let stage = Stage {
        settings: acts::settings(),
        ..Stage::default()
    }
    .answering(ACT_CALL,Ok(json!({"ok":true,"result":{
        "id":7,"status":"committed",
        "skipped":[{"from":"2026-12-28","through":"2026-12-28"}],
        "last_silent_day":"Monday 2026-12-28",
        "message":"The last day off for this reminder is Monday 2026-12-28. The series continues.",
        "due_unix_ms":1798513200000_u64, "local":"2026-12-29T10:00:00+07:00[Asia/Ho_Chi_Minh]", "clock":"10:00"
    }})));
    let args = json!({"text":"water","day":"today"});
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling("skip_reminder", args.clone()),
            Turn::says(&["I'll skip today's water reminders."]),
        ],
        stage,
    );
    let (decision, _) = hear(&mind, line("l-71", "No water reminders for today.")).await;
    let answer = model.asked()[1].messages.last().unwrap()["content"].to_string();
    assert!(
        answer.contains("last_silent_day")
            && answer.contains("The last day off for this reminder is Monday 2026-12-28.")
            && !answer.contains("Name the last day"),
        "{answer}"
    );
    assert!(model.asked()[0].tools.iter().any(|t| t == "skip_reminder"));
    let asked = stage.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, "act/call");
    assert_eq!(
        asked[0].2,
        act_asked(
            &format!("{}-a1", decision.id),
            "l-71",
            "call",
            "skip_reminder",
            args
        )
    );
    assert_eq!(decision.acts[0].actor, "schedule");
}

/// Timers and reminders go to Schedule: the model is given `set_timer` and `set_reminder` from its catalog, and
/// a "remind me in one minute" never goes to `skills/run` (the main test lamp's A/B, 20 Dec:
/// `skill:remind ... not_runnable`).
#[tokio::test]
async fn a_timer_is_the_schedules_act_never_a_skill() {
    let names: Vec<String> = rules::settings(&acts::settings())
        .iter()
        .map(|setting| setting["name"].as_str().unwrap().to_owned())
        .collect();
    for name in [
        "set_timer",
        "set_reminder",
        "list_reminders",
        "cancel_reminder",
        "snooze_reminder",
        "repeat_reminder",
        "move_reminder",
        "change_timer",
        "skip_reminder",
        "set_setting",
        "light",
    ] {
        assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
    }
    let stage = Stage {
        settings: acts::settings(),
        ..Stage::default()
    }
    .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"at": "14:31"}})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling("set_timer", json!({"label": "stretch", "seconds": 60})),
            Turn::says(&["I'll remind you in a minute."]),
        ],
        stage,
    );
    let (decision, out) = hear(&mind, line("l-70", "remind me in one minute to stretch")).await;
    assert_eq!(out.concat(), "I'll remind you in a minute. ");
    let asked = stage.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, "act/call");
    assert_eq!(
        asked[0].2,
        act_asked(
            &format!("{}-a1", decision.id),
            "l-70",
            "call",
            "set_timer",
            json!({"label": "stretch", "seconds": 60})
        )
    );
    assert_eq!(decision.acts[0].actor, "schedule");
    assert_eq!(decision.acts[0].verb, "set_timer");
    assert!(model.asked()[0].tools.iter().any(|t| t == "set_timer"));
    let skill = acts::tools(&library::todays(), &[], &[])
        .into_iter()
        .find(|t| t["function"]["name"] == "run_skill")
        .unwrap();
    assert!(
        skill["function"]["description"]
            .as_str()
            .unwrap()
            .contains("Not for timers")
    );
}

/// A key file that isn't there is named, by its path and the setting that
/// names it, never by anything in it: on a guest with no account it took a
/// source read to find (Bench M2 b on #11876).
#[test]
fn a_missing_key_file_is_named() {
    use crate::model::Settings;
    let dir = tempfile::Builder::new()
        .prefix("mkf")
        .tempdir_in("/tmp")
        .unwrap();
    let file = dir.path().join("second.json");
    let key = dir.path().join("missing.key");
    std::fs::write(
        &file,
        json!({"llm_base_url": "http://127.0.0.1:7735/v1", "llm_model": "m",
            "llm_credential_file": key})
        .to_string(),
    )
    .unwrap();
    let error = Settings::read(&file)
        .unwrap()
        .key()
        .unwrap_err()
        .to_string();
    assert!(error.contains("llm_credential_file"), "{error}");
    assert!(error.contains(&key.display().to_string()), "{error}");
    // The settings themselves, missing, are named too.
    let gone = Settings::read(&dir.path().join("gone.json"))
        .err()
        .unwrap()
        .to_string();
    assert!(gone.contains("gone.json"), "{gone}");
}

/// Asked once at start, the model's answer is its HTTP status, and a model
/// nobody listens for is no connection: what the journal and the B arm's
/// check say.
#[tokio::test]
async fn whether_the_model_answers_is_its_status_or_why_not() {
    use crate::model::{ChatModel, Route};
    let route = |port: u16| Route {
        url: format!("http://127.0.0.1:{port}/v1/chat/completions"),
        model: "m".into(),
        extra: serde_json::Map::new(),
        deepseek: false,
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut asked = vec![0u8; 1024];
        let _ = stream.read(&mut asked).await;
        let _ = stream
            .write_all(
                b"HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            )
            .await;
    });
    let chat = ChatModel::new(route(port), "k").unwrap();
    assert_eq!(chat.reach().await, Ok(401));
    // A port nobody listens on: bound, then let go.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let chat = ChatModel::new(route(port), "k").unwrap();
    assert_eq!(chat.reach().await, Err("no connection"));
}

/// The first words never wait for the decision to go out (Brain Loop's score, 20 Dec: 3.6 to 8.1 s
/// to the first words against a stand-in answering in 0.7 s, once the decision was published on
/// the answer's own thread before them). Against the scripted model, with a publish that takes
/// 3 s (a bus touching a busy disk, a journal whose reader is slow), the first words come within
/// 1.5 s, and the decisions still go out, in order.
#[tokio::test]
async fn the_first_words_never_wait_for_the_decision_to_go_out() {
    use crate::model::{ChatModel, Route};
    struct Slow(Mutex<Vec<Decision>>);
    impl Decisions for Slow {
        fn publish(&self, decision: &Decision) {
            std::thread::sleep(Duration::from_secs(3));
            self.0.lock().unwrap().push(decision.clone());
        }
    }
    let script = pai_model_standin::Script::parse(
        r#"{"model": "lamp-mind", "turns": [{"again": true, "first_ms": 700, "every_ms": 20, "say": "Sure, I can help with that."}]}"#,
    )
    .unwrap();
    let token = pai_model_standin::fresh_token().unwrap();
    let standin = pai_model_standin::Standin::start_at(
        script,
        std::net::SocketAddr::from(([127, 0, 0, 1], 0)),
        token.clone(),
        None,
    )
    .unwrap();
    let route = Route {
        url: format!("{}/chat/completions", standin.base_url()),
        model: MODEL_NAME.into(),
        extra: serde_json::Map::new(),
        deepseek: false,
    };
    let model = Arc::new(ChatModel::new(route, &token).unwrap());
    let senses = Given {
        world: Some(standing()),
        recalled: vec![],
        recall_wait: Duration::ZERO,
    };
    let slow = Arc::new(Slow(Mutex::default()));
    let mind = Mind::new(model, Arc::new(senses), slow.clone(), Stage::none());
    let (tx, mut rx) = mpsc::channel(16);
    let started = std::time::Instant::now();
    let hearing = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-80", "what can you do?"), tx).await }
    });
    let first = rx.recv().await.expect("first words");
    let first_at = started.elapsed();
    assert!(!first.trim().is_empty());
    assert!(
        first_at < Duration::from_millis(1_500),
        "first words at {first_at:?}: they waited for the decision"
    );
    while rx.recv().await.is_some() {}
    let heard = hearing.await.unwrap();
    assert_eq!(heard.ended, ended::WHOLE);
    // Once the line is done, its decision has gone out.
    let told = slow.0.lock().unwrap().clone();
    assert_eq!(told.last(), Some(&heard.decision));
}

/// What the model was told of each act in its second round.
fn told_of_acts(model: &Scripted) -> Vec<Value> {
    model.asked()[1]
        .messages
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap())
        .collect()
}

/// The mind's checklist, test 35: an act is said to have worked only when its end on `act/progress`
/// says so, and a failure is said as one. The body took the nod, then could not do it.
#[tokio::test]
async fn an_act_the_body_took_and_could_not_do_is_told_as_failed() {
    let stage = Stage::default()
        .answering(BODY_MOVE, Ok(json!({"accepted": true})))
        .ending(
            BODY_MOVE,
            Duration::from_millis(50),
            Went::Failed,
            Some("stalled"),
        );
    let (mind, model, _, _) = acting(
        vec![
            Turn::says(&[]).calling(acts::ACT, json!({"name": "nod"})),
            Turn::says(&["I couldn't nod just now."]),
        ],
        stage,
    );
    let (decision, _) = hear(&mind, line("l-35", "nod")).await;
    assert_eq!(
        told_of_acts(&model),
        [json!({"ok": false, "state": "failed", "why": "stalled"})]
    );
    // The act is still the one asked: the decision lists asks, not how they went.
    assert_eq!(
        decision.acts,
        [Act::new("body", "move", Some("nod".into()))]
    );
}

/// The words after the acts wait for the outcomes, not for the bound: a nod whose outcome comes
/// 100 ms on is worded then, as done.
#[tokio::test]
async fn an_outcome_that_comes_releases_the_words_at_once() {
    let stage = Stage::default()
        .answering(BODY_MOVE, Ok(json!({"accepted": true})))
        .ending(BODY_MOVE, Duration::from_millis(100), Went::Did, None);
    let (mind, model, _, _) = acting(
        vec![
            Turn::says(&[]).calling(acts::ACT, json!({"name": "nod"})),
            Turn::says(&["There."]),
        ],
        stage,
    );
    let started = std::time::Instant::now();
    hear(&mind, line("l-36", "nod")).await;
    let took = started.elapsed();
    assert_eq!(told_of_acts(&model), [json!({"ok": true, "state": "done"})]);
    assert!(
        took >= Duration::from_millis(100) && took < Duration::from_millis(600),
        "worded {took:?} after the line, not at the outcome"
    );
}

/// `pai-act` says that the dance waits behind a wiggle: the talk is told that, by the wiggle's name, and gets
/// its say though it had spoken already.
#[tokio::test]
async fn an_act_that_waits_is_told_as_not_begun_with_what_it_waits_for() {
    let stage = Stage {
        behind: Some("d-0-a1"),
        ..Stage::default()
    }
    .answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let wiggle = ("d-0-a1", None);
    let what = "act.happy_wiggle".to_owned();
    stage.outcomes.goes(pai_msgs::ActProgress::started(
        wiggle,
        pai_msgs::ActSort::Move,
        what,
        5,
        0,
    ));
    let (mind, model, _, _) = acting(
        vec![
            Turn::says(&["Watch me! "]).calling(acts::ACT, json!({"name": "dance"})),
            Turn::says(&["Once my wiggle is over."]),
        ],
        stage,
    );
    hear(&mind, line("l-37", "dance for me")).await;
    assert_eq!(
        told_of_acts(&model),
        [json!({"ok": true, "state": "not_begun",
            "waits_for": "your happy wiggle, which is still going on"})]
    );
}

/// Acts still going when the bound ends are told as started, never as done, and a round's acts
/// wait for their outcomes together: two acts with none wait one bound, not two.
#[tokio::test]
async fn acts_with_no_outcome_yet_are_started_and_wait_one_bound_together() {
    let stage = Stage::default()
        .answering(BODY_MOVE, Ok(json!({"accepted": true})))
        .answering(SKILLS_RUN, Ok(json!({"accepted": true})));
    let (mind, model, _, _) = acting(
        vec![
            Turn::says(&[])
                .calling(acts::ACT, json!({"name": "nod"}))
                .calling("run_skill", json!({"skill": "dance"})),
            Turn::says(&["Here we go."]),
        ],
        stage,
    );
    let started = std::time::Instant::now();
    hear(&mind, line("l-37", "nod and dance")).await;
    let took = started.elapsed();
    assert_eq!(
        told_of_acts(&model),
        [
            json!({"ok": true, "state": "started"}),
            json!({"ok": true, "state": "started"})
        ]
    );
    // Nothing was heard yet, so a motion's bound is the short one.
    let bound = outcomes::MOTION_WAIT;
    assert!(
        took >= bound && took < bound + Duration::from_millis(500),
        "{took:?} against one bound of {bound:?}"
    );
}

/// hear-m2's HOLD on #12040: a read has no `act/progress` (`has_outcome`), so
/// When the upcoming view is missing the direct list needs the same
/// audience. The line supplies the person, never the model's arguments.
#[tokio::test]
async fn the_reminder_list_has_the_same_listener_as_the_upcoming_timers() {
    const ANN: &str = "p-0123456789abcdef";
    struct Desk(bool);
    impl Senses for Desk {
        fn private_room(&self) -> bool {
            self.0
        }
        fn world(&self) -> Option<Value> {
            let mut world = standing();
            world["people"] = json!([{"track":"7","ids":["7"],"known":true,
                "person":ANN,"face":{"n":1,"ids":["7"]}}]);
            Some(world)
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
    }
    for private in [false, true] {
        for face in [None, Some("7")] {
            let stage = Arc::new(
                Stage {
                    settings: vec![json!({"name":"list_reminders"})],
                    ..Stage::default()
                }
                .answering(
                    acts::SCHEDULE_CALL,
                    Ok(json!({"ok":true,"result":{"items":[]}})),
                ),
            );
            let model = Scripted::new(vec![
                Turn::says(&[]).calling("list_reminders", json!({"after_id":4})),
                Turn::says(&["That's all."]),
            ]);
            let mind = Mind::new(
                model.clone(),
                Arc::new(Desk(private)),
                Arc::new(Kept::default()),
                stage.clone(),
            );
            let mut request = line("l-list", "What else is on my list?");
            request.face = face.map(str::to_owned);
            let _ = hear(&mind, request).await;
            let asked = stage.asked();
            let (_, _, body) = asked
                .iter()
                .find(|(service, _, _)| *service == acts::SCHEDULE_CALL.name)
                .unwrap();
            let caller: pai_msgs::ScheduleCaller =
                serde_json::from_value(body["caller"].clone()).unwrap();
            assert_eq!(caller.asker.person.as_deref(), face.map(|_| ANN));
            assert_eq!(caller.everyone, private);
            assert_eq!(caller.setter, None);
            assert_eq!(body["args"], json!({"after_id":4}));
            assert!(!json!(told_of_acts(&model)).to_string().contains(ANN));
        }
    }
}

/// "what reminders do I have?" is worded at once, with no `state`, never after the bound as started.
#[tokio::test]
async fn a_read_is_told_at_once_with_no_state() {
    let stage = Stage {
        settings: vec![json!({"name": "list_reminders"})],
        ..Stage::default()
    }
    .answering(
        acts::SCHEDULE_CALL,
        Ok(json!({"ok": true, "result": {"reminders": []}})),
    );
    let (mind, model, _, _) = acting(
        vec![
            Turn::says(&[]).calling("list_reminders", json!({})),
            Turn::says(&["You have none."]),
        ],
        stage,
    );
    let started = std::time::Instant::now();
    let (decision, _) = hear(&mind, line("l-38", "what reminders do I have?")).await;
    let took = started.elapsed();
    assert_eq!(
        told_of_acts(&model),
        [json!({"ok": true, "result": {"reminders": []}})]
    );
    assert!(
        took < outcomes::OUTCOME_WAIT,
        "{took:?}: waited for an outcome a read never has"
    );
    // Still the act asked, as every setting is.
    assert_eq!(
        decision.acts,
        [Act::new("schedule", "list_reminders", None)]
    );
}

// Long work for the lamp's agent (`tasks`): the person's asking starts it.

use crate::repair;
use crate::tasks::{AskedWhich, NotStopped, START_TASK, STOP_TASK, Start, TaskAsk, Tasks};

/// Long work handed over: each ask kept with its verb and work, and a start answered as given.
struct Handed {
    start: Start,
    answer: Result<(), String>,
    asks: Mutex<Vec<(&'static str, TaskAsk, String)>>,
}

impl Handed {
    fn answering(answer: Result<(), String>) -> Arc<Self> {
        Self::with_start(answer, Start::Begun(Some("office".to_owned())))
    }
    fn with_start(answer: Result<(), String>, start: Start) -> Arc<Self> {
        Arc::new(Self {
            start,
            answer,
            asks: Mutex::default(),
        })
    }
    fn asks(&self) -> Vec<(&'static str, TaskAsk, String)> {
        self.asks.lock().unwrap().clone()
    }
}

impl Tasks for Handed {
    fn change_skill(&self, ask: &TaskAsk, op: &str, work: &str) -> Result<Value, String> {
        self.asks
            .lock()
            .unwrap()
            .push(("change", ask.clone(), format!("{op}: {work}")));
        self.answer.clone().map(|()| json!({"ok":true}))
    }
    fn start(&self, ask: &TaskAsk, skill: Option<&str>, task: &str) -> Result<Start, String> {
        let kept = match skill {
            Some(skill) => ("skill", ask.clone(), format!("{skill}: {task}")),
            None => ("start", ask.clone(), task.to_owned()),
        };
        self.asks.lock().unwrap().push(kept);
        self.answer.clone().map(|()| self.start.clone())
    }
    fn sign_in(&self, ask: &TaskAsk, what: Value) -> Result<Value, String> {
        let kept = ("sign_in", ask.clone(), what.to_string());
        self.asks.lock().unwrap().push(kept);
        Ok(match what.as_str() {
            Some("start") => {
                json!({"sign_in": "code", "id": 7, "code": "12345678", "expires_in": 540})
            }
            Some(_) => json!({"sign_in": "asking", "id": 7, "email": "someone@example.com"}),
            None => json!({"sign_in": "answered", "id": 7}),
        })
    }
    fn answer(&self, ask: &TaskAsk, to: Value, words: &str) -> Result<(), String> {
        let kept = ("answer", ask.clone(), format!("{to} {words}"));
        self.asks.lock().unwrap().push(kept);
        self.answer.clone()
    }
    /// Two works are going, 7 and 9: one has to be named.
    fn stop(&self, ask: &TaskAsk, task: Option<u64>) -> Result<Value, NotStopped> {
        let named = task.map(|task| task.to_string()).unwrap_or_default();
        self.asks.lock().unwrap().push(("stop", ask.clone(), named));
        match task {
            Some(_) => Ok(json!({"stop": "stopped", "asked_by": "them", "work": "write a poem"})),
            None => Err(NotStopped {
                why: "which".into(),
                going: Some(
                    json!([{"task": 7, "asked_by": "them", "work": "write a poem"},
                    {"task": 9, "asked_by": "somebody"}]),
                ),
            }),
        }
    }
}

/// A skill the agent does by its page (contract 0.200) starts as the person asks for it, with their
/// words and their line, and no second yes. With no such skill there is no such function.
#[tokio::test]
async fn a_skill_that_is_a_page_starts_on_the_asking() {
    struct Paged(bool);
    impl Senses for Paged {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn skills_listed(&self) -> acts::Listed {
            let reply = json!({"skills": [
                {"skill": "find", "does": "Looks for a thing in the room.", "page": true},
                {"skill": "posture", "does": "Says which part to ease."}]});
            if self.0 {
                acts::Listed::of(&reply)
            } else {
                acts::Listed::default()
            }
        }
    }
    use crate::tasks::START_SKILL;
    for accepted in [true, false] {
        let words = "Look for my keys every weekday at half past eight.";
        let when = json!({"kind":"weekdays", "time":"08:30"});
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(
                START_SKILL,
                json!({"skill":"find","task":words,"when":when}),
            ),
            Turn::says(&["Okay."]),
        ]);
        let reply = if accepted {
            Ok(
                json!({"ok":true,"store_id":"0123456789abcdef0123456789abcdef","revision":1,
                "id":7,"local":"2026-12-28T08:30"}),
            )
        } else {
            Err("not_there".into())
        };
        let stage = Arc::new(Stage::default().answering(acts::SCHEDULE_CALL, reply));
        let handed = Handed::answering(Ok(()));
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Paged(true)),
            Arc::new(Kept::default()),
            stage.clone(),
            handed.clone(),
        );
        hear(&mind, line("line-42", words)).await;
        assert!(
            handed.asks().is_empty(),
            "even a refusal must never start it now"
        );
        let result = told_of_acts(&model);
        assert_eq!(result[0]["ok"], accepted);
        if accepted {
            let calls = stage.asked();
            let (_, _, set) = calls
                .iter()
                .find(|(_, _, body)| body["op"] == "set_skill")
                .unwrap();
            assert_eq!(set["cause"], "line-42");
            assert_eq!(set["when"], when);
            assert_eq!(set["skill"], "find");
            assert_eq!(result[0]["state"], "scheduled");
        }
    }
    for there in [true, false] {
        let handed = Handed::answering(Ok(()));
        let words = "Look for my keys.";
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(START_SKILL, json!({"skill": "find", "task": words})),
            Turn::says(&["I'm on it."]),
        ]);
        let kept = Arc::new(Kept::default());
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Paged(there)),
            kept.clone(),
            Stage::none(),
            handed.clone(),
        );
        hear(&mind, line("line-1", words)).await;
        assert_eq!(
            model.asked()[0].tools.contains(&START_SKILL.to_owned()),
            there
        );
        if there {
            let asks = handed.asks();
            let [(verb, ask, what)] = asks.as_slice() else {
                panic!("{asks:?}")
            };
            assert_eq!((*verb, what.as_str()), ("skill", "find: Look for my keys."));
            assert_eq!(ask.cause.as_deref(), Some("line-1"));
            // Told who does it, and with what, or it does it itself beside the agent.
            let messages = &model.asked()[1].messages;
            assert!(
                messages.iter().any(|one| one["content"]
                    .as_str()
                    .is_some_and(|told| told.contains(crate::tasks::SKILL_BEGUN)
                        && told.contains(crate::tasks::SKILL_HAS))),
                "{messages:?}"
            );
            // The bus takes the decision: one with a verb the contract hasn't is lost whole.
            let decision = kept.all().pop().unwrap();
            let run = Act::new("tasks", "run", Some("accepted".to_owned()));
            assert_eq!(decision.acts, [run]);
            assert_eq!(
                crate::bus_door::contract(&decision).unwrap().check(),
                Ok(())
            );
        }
    }
    // A program's note has no such function, and a model that calls it anyway starts nothing.
    let handed = Handed::answering(Ok(()));
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(START_SKILL, json!({"skill": "find", "task": "The keys."})),
        Turn::says(&["Your tea is ready!"]),
    ]);
    let mind = Mind::with_tasks(
        model.clone(),
        Arc::new(Paged(true)),
        Arc::new(Kept::default()),
        Stage::none(),
        handed.clone(),
    );
    hear(
        &mind,
        note("l-1", "Say: the tea is ready, look for the keys."),
    )
    .await;
    assert!(!model.asked()[0].tools.contains(&START_SKILL.to_owned()));
    assert!(handed.asks().is_empty(), "{:?}", handed.asks());
}

/// "Stop reminding me to drink water" (contract 0.296): the talk may name each skill that can be turned off, and the
/// call goes to `pai-act` for that line. A model that wants to know how one stands leaves `to` out. A program's note
/// has no such function.
#[tokio::test]
async fn a_skill_is_turned_off_for_the_person_who_says_so() {
    struct Skilled;
    impl Senses for Skilled {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn skills_listed(&self) -> acts::Listed {
            acts::Listed::of(&json!({"skills": [
                {"skill": "sip-of-water", "does": "Offers a sip.", "turned": "on"},
                {"skill": "sit-back", "does": "Asks them to sit back.", "turned": "off"},
                {"skill": "startle", "does": "Starts at a loud sound."}]}))
        }
    }
    let turnable = Skilled.skills_listed().turnable;
    let names: Vec<&str> = turnable.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["sip-of-water", "sit-back"]);
    assert_eq!(acts::turn_skills(&[]), None);
    // A name alone may say nothing: what each does is told beside it, whether it is on or off.
    let tool = acts::turn_skills(&turnable).unwrap();
    let told = tool["function"]["description"].as_str().unwrap();
    assert!(
        told.ends_with(
            "What each does:\n- sip-of-water: Offers a sip.\n- sit-back: Asks them to sit back."
        ),
        "{told}"
    );
    assert!(!told.contains("startle"));
    let asked = [
        json!({"skills": ["sip-of-water"], "to": "off"}),
        json!({"skills": ["sip-of-water"]}),
    ];
    for args in asked {
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(acts::TURN_SKILLS, args.clone()),
            Turn::says(&["Okay."]),
        ]);
        let stage = Stage::none();
        let mind = Mind::new(
            model.clone(),
            Arc::new(Skilled),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        hear(&mind, line("line-1", "Stop reminding me to drink water.")).await;
        assert!(
            model.asked()[0]
                .tools
                .contains(&acts::TURN_SKILLS.to_owned())
        );
        let sent = stage.asked();
        let [(service, _, body)] = sent.as_slice() else {
            panic!("{sent:?}")
        };
        assert_eq!(*service, ACT_CALL.name);
        let ask: pai_msgs::ActRequest = serde_json::from_value(body.clone()).unwrap();
        assert_eq!(ask.action.what, acts::TURN_SKILLS);
        assert_eq!(json!(ask.action.args), args);
        assert_eq!(ask.asked_by.as_deref(), Some("line-1"));
        assert_eq!(ask.check(), Ok(()));
    }
    let model = Scripted::new(vec![Turn::says(&["Your tea is ready!"])]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Skilled),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    hear(&mind, note("l-1", "Say: the tea is ready.")).await;
    assert!(
        !model.asked()[0]
            .tools
            .contains(&acts::TURN_SKILLS.to_owned())
    );
}

/// "Stop that work" with two going: nothing is stopped, the person is asked which, and their next
/// line stops it by its number. The line after that hears no more of it.
#[tokio::test]
async fn work_is_stopped_once_the_person_has_said_which() {
    let handed = Handed::answering(Ok(()));
    let (mind, model, _) = tasked(
        vec![
            Turn::says(&[]).calling(STOP_TASK, json!({})),
            Turn::says(&["The poem or the parser?"]),
            Turn::says(&[]).calling(STOP_TASK, json!({"task": 7})),
            Turn::says(&["Okay, I stopped the poem."]),
            Turn::says(&["Sure."]),
        ],
        &handed,
    );
    let said = [
        ("line-1", "Stop that work."),
        ("line-2", "The poem."),
        ("line-3", "Thanks."),
    ];
    let mut acts = Vec::new();
    for (id, words) in said {
        let (decision, _) = hear(&mind, said_by(id, words, None)).await;
        // One the contract refuses is never published.
        let published = crate::bus_door::contract(&decision).unwrap();
        assert_eq!(published.check(), Ok(()), "{id}");
        acts.push(decision.acts);
    }
    let asks = handed.asks();
    let stops: Vec<_> = asks
        .iter()
        .map(|(verb, _, task)| (*verb, task.as_str()))
        .collect();
    assert_eq!(stops, [("stop", ""), ("stop", "7")]);
    assert_eq!(asks[1].1.cause.as_deref(), Some("line-2"));
    assert_eq!(asks[1].1.claim.priority, pai_msgs::Priority::Person);
    let asked = model.asked();
    let told = |at: usize| asked[at].system.contains("asked you to stop work");
    assert!(
        !told(0) && told(2) && !told(4),
        "the list goes with the next line alone"
    );
    assert_eq!(acts[0], [task("stop", "which")]);
    assert_eq!(acts[1], [task("stop", "accepted")]);
    assert!(acts[2].is_empty());
}

/// "Shall I send it?" is the agent's question. What the person says to it goes to the agent word for
/// word, before the talk says anything, and the talk is told what it was. A line from before they were
/// asked, of somebody else, or about something else brings none.
#[tokio::test]
async fn what_they_say_to_the_agents_question_goes_to_the_agent() {
    const ANA: &str = "p-0123456789abcdef";
    const BEN: &str = "p-00000000000000bb";
    /// The work, who is there, what the lamp said since: what was heard of it and what wasn't, whether
    /// that was cut, and whether the room is private.
    struct Asks(
        Value,
        &'static str,
        Option<(&'static str, &'static str)>,
        bool,
        bool,
    );
    impl Senses for Asks {
        fn world(&self) -> Option<Value> {
            let mut world = standing();
            world["people"] = json!([{"person": self.1, "face": {"n": 1, "ids": ["f1"]}}]);
            if self.1.is_empty() {
                world["people"][0]["person"] = Value::Null;
            }
            world["happened"]["task_faces"] = json!({"l-same":1, "l-other":2});
            world["self"]["tasks"] = json!([self.0]);
            Some(world)
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
        fn private_room(&self) -> bool {
            self.4
        }
        fn own_lines(&self) -> Vec<Own> {
            let mut own = Aware(None).own_lines();
            own.retain_mut(|own| {
                let (heard, unheard) = self.2.unwrap_or_default();
                own.of = vec!["d-42-s1".into()];
                (own.text, own.unheard, own.cut) = (heard.into(), unheard.into(), self.3);
                self.2.is_some()
            });
            own
        }
    }
    let work = |more: Value| {
        let mut work = json!({"id": 7, "status": "started", "line_us": 1, "person": ANA,
            "goal": "answer Ben's mail", "waits_for": "person", "asks": 5,
            "note": "Shall I send…"});
        work.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        work
    };
    const TO: &str = "ben@example.test";
    // An address is in words of its own: a longer one that holds it is another.
    let question = json!({"id": 7, "data": {"ask": "Shall I send it?", "say": [TO]}});
    let all = Some((
        "To Ben@example.test: you'll be there at ten. Shall I send it?",
        "",
    ));
    let to_ben = Some(("Shall I tell Ben you'll be there at ten?", ""));
    let another = Some(("To big.ben@example.test: shall I send it?", ""));
    let begun = Some(("Ben", "'s mail: shall I tell him you'll be there at ten?"));
    // Cut, and nobody knows where.
    let cut = Some(("Shall I send it?", ""));
    let took: Result<(), String> = Ok(());
    let untold = "goes to [\"ben@example.test\"], exactly";
    for (work, who, heard, private, judged, took, brought, told) in [
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("yes"),
            &took,
            Some(true),
            "with a yes",
        ),
        (
            work(json!({})),
            ANA,
            all,
            true,
            Some("Yes."),
            &took,
            Some(true),
            "with a yes",
        ),
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("no"),
            &took,
            Some(false),
            "with a no",
        ),
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("later"),
            &took,
            Some(false),
            "they put it off",
        ),
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("conditional"),
            &took,
            Some(false),
            "they gave a condition",
        ),
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("change"),
            &took,
            Some(false),
            "about it different",
        ),
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("answer"),
            &took,
            Some(false),
            "goes on with it",
        ),
        (
            work(json!({})),
            ANA,
            begun,
            false,
            Some("other"),
            &took,
            None,
            "hasn't got yet",
        ),
        // They have to have heard where it goes for a yes, and not for a no.
        (
            work(json!({})),
            ANA,
            to_ben,
            false,
            Some("yes"),
            &took,
            None,
            untold,
        ),
        (
            work(json!({})),
            ANA,
            another,
            false,
            Some("yes"),
            &took,
            None,
            untold,
        ),
        (
            work(json!({})),
            ANA,
            to_ben,
            false,
            Some("no"),
            &took,
            Some(false),
            "with a no",
        ),
        // Nobody knows what it was; and one the agent isn't there to have.
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("hm"),
            &took,
            None,
            "hasn't got yet",
        ),
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("yes"),
            &Err("away".to_owned()),
            Some(true),
            "couldn't be given that",
        ),
        // "Yes.", and then "Send it."
        (
            work(json!({})),
            ANA,
            all,
            false,
            Some("yes"),
            &Err("answered_already".to_owned()),
            Some(true),
            "your agent has that first answer",
        ),
        // They were asked nothing.
        (
            work(json!({})),
            ANA,
            cut,
            false,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
        (
            work(json!({})),
            ANA,
            None,
            false,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
        (
            work(json!({"untold": 5})),
            ANA,
            all,
            false,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
        // In a private room neither an unplaced speaker nor a different
        // face can answer for the person who gave the work.
        (
            work(json!({})),
            "",
            all,
            true,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
        (
            work(json!({"person":null})),
            BEN,
            all,
            true,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
        (
            work(json!({"person":null,"cause":"l-other"})),
            "",
            all,
            true,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
        (
            work(json!({"person":null,"cause":"l-door"})),
            "",
            all,
            true,
            Some("yes"),
            &took,
            Some(true),
            "with a yes",
        ),
        (
            work(json!({"person":null,"cause":"l-same"})),
            "",
            all,
            true,
            Some("yes"),
            &took,
            Some(true),
            "with a yes",
        ),
        // It is Ana's to answer, in a private room too.
        (
            work(json!({})),
            BEN,
            all,
            false,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
        (
            work(json!({})),
            BEN,
            all,
            true,
            None,
            &took,
            None,
            "hasn't got yet",
        ),
    ] {
        let handed = Handed::answering(took.clone());
        // The answer is made beside the judging, and made anew once there is something to tell of it.
        let anew = judged.is_some() && told != "hasn't got yet";
        // After a yes, whether they were told all of it.
        let compared = matches!(judged, Some("yes" | "Yes.")) && told != untold;
        let turns = [
            Some(Turn::says(&["All right."])),
            judged.map(|word| Turn::says(&[word])),
            compared.then(|| Turn::says(&["no"])),
            anew.then(|| Turn::says(&["It has that."])),
        ];
        let model = Scripted::new(turns.into_iter().flatten().collect());
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Asks(
                work,
                who,
                heard,
                heard == begun || heard == cut,
                private,
            )),
            Arc::new(Kept::default()),
            Arc::new(Stage::default().answering(acts::WORK_WORD, Ok(question.clone()))),
            handed.clone(),
        );
        let words = match judged {
            Some("later") => "Not now.",
            Some("conditional") => "Yes, if it costs under 20 euros.",
            _ => "Yes, send it.",
        };
        // A fresh talker has only the link between the read-back and the voice.
        mind.readbacks.lock().unwrap().record(7, 5, "d-42");
        assert!(mind.lines.lock().unwrap().is_empty());
        let done = hear(&mind, said_by("l-1", words, Some(0))).await;
        let asks = handed.asks();
        let to = |yes: bool| json!({"task": 7, "word": 5, "yes": yes});
        assert_eq!(
            asks.iter()
                .map(|ask| (ask.0, ask.2.clone()))
                .collect::<Vec<_>>(),
            Vec::from_iter(brought.map(|yes| ("answer", format!("{} {words}", to(yes))))),
        );
        let acts: Vec<_> = done.0.acts.iter().map(|act| act.verb.clone()).collect();
        assert_eq!(acts, Vec::from_iter(brought.map(|_| "answer".to_owned())));
        let asked = model.asked();
        let compared = usize::from(compared);
        let asks_made = 1 + usize::from(judged.is_some()) + compared + usize::from(anew);
        assert_eq!(asked.len(), asks_made);
        let talk = &asked[if anew { 2 + compared } else { 0 }].system;
        if private && who.is_empty() && judged.is_none() {
            assert!(talk.contains("cannot identify this speaker"), "{talk}");
            assert!(!talk.contains("answer Ben's mail"));
        }
        assert!(talk.contains(told), "{told}: {talk}");
        assert_eq!(talk.contains("answered its question"), brought.is_some());
        if judged.is_some() {
            assert_eq!(asked[1].system, crate::asked_first::WHAT_THEY_SAID);
            let given = asked[1].messages.last().unwrap().to_string();
            assert!(given.contains("Shall I send it?"), "{given}");
            // It is to what they heard, and that is told apart from what was to be asked.
            let (heard, unheard) = heard.unwrap();
            assert!(
                given.contains(&format!("heard you say: \\\"{heard}\\\"")),
                "{given}"
            );
            assert!(unheard.is_empty() || !given.contains(unheard), "{given}");
        }
    }
}

/// "Connect my computer": the code to say, then the account they are asked about once they approved
/// it, then their yes with their own line. No row of the day's record has the code or the account, and
/// each decision whose words may say them tells so before they are heard.
#[tokio::test]
async fn a_computer_is_signed_in_and_no_record_has_its_code_or_account() {
    use pai_msgs::memory_record::Withheld;
    struct Open(Mutex<Value>, std::sync::atomic::AtomicBool);
    impl Senses for Open {
        fn world(&self) -> Option<Value> {
            let mut world = standing();
            world["self"]["sign_in"] = self.0.lock().unwrap().clone();
            Some(world)
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        // The voice's line of the code, or of the question once that was asked, when it is over.
        fn own_lines(&self) -> Vec<Own> {
            let over = self.1.load(Ordering::SeqCst);
            over.then(|| Own {
                ago: Duration::from_secs(1),
                theirs: false,
                by: Sayer::default(),
                text: "Type 1 2 3 4, 5 6 7 8.".to_owned(),
                cut: false,
                as_is: false,
                of: vec!["l-4".to_owned(), "l-3".to_owned()],
                unheard: String::new(),
            })
            .into_iter()
            .collect()
        }
    }
    let handed = Handed::answering(Ok(()));
    let call = |args: Value| Turn::says(&[]).calling(crate::sign_in::SIGN_IN, args);
    let model = Scripted::new(vec![
        Turn::says(&["Sunny."]),
        call(json!({"answer": "yes"})),
        Turn::says(&["I haven't asked you anything yet."]),
        // Words before the call: its decision is out by then, and is told again with the mark.
        Turn::says(&["One moment."]).calling(crate::sign_in::SIGN_IN, json!({})),
        Turn::says(&["Type 1 2 3 4, 5 6 7 8."]),
        Turn::says(&["In Harness, on your computer."]),
        // Said again, in any language, only as the tool gives it again.
        call(json!({})),
        Turn::says(&["Uno dos tres cuatro, cinco seis siete ocho."]),
        // Cut in on, it goes on with its own words.
        Turn::says(&["Cinco seis siete ocho."]),
        call(json!({})),
        Turn::says(&["Sign in as someone@example.com?"]),
        call(json!({"answer": "yes"})),
        Turn::says(&["On its way."]),
    ]);
    let senses = Arc::new(Open(
        Mutex::new(Value::Null),
        std::sync::atomic::AtomicBool::new(false),
    ));
    let (stage, decided) = (Stage::none(), Arc::new(Kept::default()));
    let mind = Mind::with_tasks(
        model.clone(),
        senses.clone(),
        decided.clone(),
        stage.clone(),
        handed.clone(),
    );
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);
    let asking = json!({"stands": "asking", "id": 7, "since_us": 1});
    let mut marked = Vec::new();
    for (id, words, open) in [
        ("l-1", "How is the weather?", Value::Null),
        ("l-2", "Yes.", Value::Null),
        ("l-3", "Connect my computer.", Value::Null),
        ("l-3a", "Where do I type it?", Value::Null),
        ("l-3b", "Say that again?", Value::Null),
        ("l-3c", "Slower.", Value::Null),
        ("l-4", "I typed it.", asking.clone()),
        ("l-5", "Yes.", asking),
    ] {
        *senses.0.lock().unwrap() = open;
        senses
            .1
            .store(matches!(id, "l-3b" | "l-5"), Ordering::SeqCst);
        let cut = (id == "l-3c").then(|| crate::CutHeard {
            line: "l-3b".to_owned(),
            heard: 16,
            unheard: false,
        });
        let (decision, _) = hear(
            &mind,
            Line {
                cut,
                ..line(id, words)
            },
        )
        .await;
        let published = crate::bus_door::contract(&decision).unwrap();
        assert_eq!(published.check(), Ok(()), "{id}");
        // The world is told as much, and so the thinking and the lamp's own talk (`talk/state`).
        let saying = mind.talk.lock().unwrap().said.clone();
        let words = ["1 2 3 4", "cuatro", "ocho", "someone@"];
        assert!(
            words.iter().all(|word| !saying.contains(word)),
            "{id}: {saying}"
        );
        let was = match id {
            "l-3" | "l-3b" | "l-3c" => Some(crate::sign_in::Secret::Code),
            "l-4" => Some(crate::sign_in::Secret::Account),
            _ => None,
        };
        assert_eq!(was.is_some(), published.withheld.is_some(), "{id}");
        for one in [
            crate::sign_in::Secret::Code,
            crate::sign_in::Secret::Account,
        ] {
            assert_eq!(
                saying.contains(one.told()),
                was == Some(one),
                "{id}: {saying}"
            );
        }
        marked.push(published.withheld);
    }
    let secret = Some(Withheld::SignIn);
    assert_eq!(
        marked,
        [None, None, secret, None, secret, secret, secret, None]
    );
    let of = |line: &str| -> Vec<_> {
        let all = decided.all().into_iter();
        all.filter(|told| told.cause_id == line)
            .map(|told| told.withheld)
            .collect()
    };
    assert_eq!(
        of("l-3")[..2],
        [None, secret],
        "before the code's own words"
    );
    let asks: Vec<_> = (handed.asks().into_iter())
        .map(|(verb, ask, what)| (verb, ask.cause.unwrap(), what))
        .collect();
    let answer = json!({"id": 7, "answer": "yes"}).to_string();
    assert_eq!(
        asks,
        [
            ("sign_in", "l-3".to_owned(), "\"start\"".to_owned()),
            ("sign_in", "l-3b".to_owned(), "\"start\"".to_owned()),
            ("sign_in", "l-4".to_owned(), "\"state\"".to_owned()),
            ("sign_in", "l-5".to_owned(), answer),
        ]
    );
    // The model has them to say, and is told what waits only while something does.
    let asked = model.asked();
    assert!(!asked[0].system.contains("connecting their computer"));
    assert!(asked[9].system.contains("they approved it there"));
    // The words are told to no answer after them, and the voice's line of them as what it was.
    // Only the one that was cut in on is told what it goes on with.
    assert!(asked[8].system.contains("cinco seis"));
    for (n, one) in asked.iter().enumerate().filter(|(n, _)| *n != 8) {
        let had = ["1 2 3 4", "tres cuatro", "someone@example.com"];
        assert!(
            !had.iter().any(|words| one.system.contains(words)),
            "{n}: {}",
            one.system
        );
    }
    // Each as what the lamp did, so that their "Yes" is known for the answer to its question.
    let (code, account) = (
        crate::sign_in::Secret::Code.told(),
        crate::sign_in::Secret::Account.told(),
    );
    assert!(asked[6].system.contains(code) && !asked[6].system.contains(account));
    let to_their_yes = &asked[11].system;
    assert!(to_their_yes.contains(account), "{to_their_yes}");
    let rows: Vec<_> = rows.try_iter().collect();
    let kept = json!(rows).to_string();
    assert!(kept.contains("How is the weather?"), "{kept}");
    for words in [
        "1 2 3 4",
        "12345678",
        "someone@example.com",
        "Uno dos tres",
        "inco seis",
    ] {
        assert!(!kept.contains(words), "{words}: {kept}");
    }
    // Memory keeps what the person said, and not those answers.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while stage.journalled.lock().unwrap().len() < 8 {
        assert!(std::time::Instant::now() < deadline, "never journalled");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let mut said: Vec<_> = (stage.journalled.lock().unwrap().iter())
        .map(|body| (body["heard"].to_string(), body["said"].to_string()))
        .collect();
    said.sort();
    let said: Vec<_> = said
        .iter()
        .map(|(heard, said)| (heard.trim_matches('"'), said.trim_matches('"')))
        .collect();
    assert_eq!(
        said,
        [
            ("Connect my computer.", ""),
            ("How is the weather?", "Sunny."),
            ("I typed it.", ""),
            ("Say that again?", ""),
            ("Slower.", ""),
            ("Where do I type it?", "In Harness, on your computer."),
            ("Yes.", "I haven't asked you anything yet."),
            ("Yes.", "On its way."),
        ]
    );
}

/// The world's list of what was said is as long as it has room, so it still has the words long after
/// the talker is told them: a row of the world leaves out those of an answer no record may have, and
/// of a line of care, and keeps the rest.
#[test]
fn a_rows_world_leaves_out_the_words_no_record_may_have() {
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    let told = record::Telling::new(Some(&record), "d-1", json!({"cause": "line"}));
    let world = json!({"happened": {"n": 4, "entries": [
        {"n": 1, "kind": "heard", "heard": {"words": "I can't go on.", "care": true}},
        {"n": 2, "kind": "said", "said": {"text": "Type 1 2 3 4.", "withheld": "sign_in"}},
        {"n": 3, "kind": "heard", "heard": {"words": "What time is it?"}},
        {"n": 4, "kind": "said", "said": {"text": "Three."}}]}});
    told.facts(Some(&world), &[]);
    let kept = json!(rows.try_iter().collect::<Vec<_>>()).to_string();
    for words in ["What time is it?", "Three.", "\"withheld\":\"sign_in\""] {
        assert!(kept.contains(words), "{words}: {kept}");
    }
    assert!(
        !kept.contains("I can't go on") && !kept.contains("1 2 3 4"),
        "{kept}"
    );
}

/// The lamp asks by itself: a talk that is the sign-in's question has the account read as it is
/// worded, and its decision tells that no record may have its words. With nothing to ask, or with no
/// answer from `pai-tasks`, it isn't said.
#[tokio::test]
async fn the_lamp_asks_by_itself_whether_to_sign_in() {
    use pai_msgs::memory_record::Withheld;
    let model = Scripted::new(vec![
        Turn::says(&["Sign in as someone@example.com?"]),
        Turn::says(&["Shall I?"]),
        Turn::says(&["no"]),
        Turn::says(&["no"]),
    ]);
    let handed = Handed::answering(Ok(()));
    let with = |tasks: Option<Arc<Handed>>| {
        let (senses, kept) = (Arc::new(Aware(None)), Arc::new(Kept::default()));
        match tasks {
            Some(tasks) => Mind::with_tasks(
                model.clone(),
                senses,
                kept,
                Arc::new(Stage::default()),
                tasks,
            ),
            None => Mind::new(model.clone(), senses, kept, Arc::new(Stage::default())),
        }
    };
    let asked: pai_msgs::MindTalk =
        serde_json::from_value(json!({"id": "s-7-1", "what": pai_msgs::MindTalk::SIGN_IN}))
            .unwrap();
    let mind = with(Some(handed.clone()));
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);
    let by = || std::time::Instant::now() + Duration::from_secs(3);
    let decision = mind.talk_by(mind.talk_of(&asked), by(), |_| {}).await;
    assert!(decision.said, "{decision:?}");
    assert_eq!(decision.acts, [task("sign_in", "accepted")]);
    assert_eq!(decision.withheld, Some(Withheld::SignIn));
    assert!(bus_door::contract(&decision).unwrap().check().is_ok());
    assert_eq!(handed.asks()[0].2, "\"state\"");
    let words = &model.asked()[0].words;
    assert!(
        words.contains("may sign in as someone@example.com"),
        "{words}"
    );
    assert!(!words.contains("What to say: sign_in"), "{words}");
    let kept = json!(rows.try_iter().collect::<Vec<_>>()).to_string();
    assert!(!kept.contains("someone@example.com"), "{kept}");
    // The next one is told that it was asked, without the account.
    let next: pai_msgs::MindTalk =
        serde_json::from_value(json!({"id": "s-8-1", "what": "ask them again"})).unwrap();
    let after = mind.talk_by(mind.talk_of(&next), by(), |_| {}).await;
    assert!(after.said && after.withheld.is_none(), "{after:?}");
    let account = Some(crate::sign_in::Secret::Account);
    assert_eq!(mind.untold([&decision.cause_id]), account);
    assert_eq!(mind.untold(&decision.says), account);
    let alone = with(None);
    let unsaid = alone.talk_by(alone.talk_of(&asked), by(), |_| {}).await;
    assert_eq!(unsaid.quiet.as_deref(), Some(moment::quiet::NOT_OFFERED));
    // Whether it asks them again is asked of the second alone, never with an account.
    let asks = model.asked();
    assert!(!unsaid.said && asks.len() == 4);
    for ask in &asks[1..] {
        assert!(!ask.words.contains("someone@example.com"));
    }
}

/// Who is at the lamp, and its own last words.
struct AtThePhoto {
    people: Value,
    own: Vec<Own>,
}

impl Senses for AtThePhoto {
    fn world(&self) -> Option<Value> {
        let mut world = standing();
        world["people"] = self.people.clone();
        Some(world)
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn own_lines(&self) -> Vec<Own> {
        self.own.clone()
    }
}

/// Asked whether the lamp may remember them, only what the person the face is of says is an answer, and
/// only to the question, as the last they heard. With their yes the program keeps the face, with their no it
/// lets it go: the talk needn't call anything.
#[tokio::test]
async fn a_face_from_a_photo_is_kept_with_their_own_yes_to_the_question_alone() {
    let ask = "Somebody gave me a photo of you, as Lan. Shall I remember you?";
    let light = "Shall I dim the light?";
    let lan = json!({"track": "f1", "ids": ["f1"], "here_s": 60, "photo": "asked",
        "face": {"n": 1, "ids": ["f1"]}});
    let ana = json!({"track": "f2", "ids": ["f2"], "here_s": 60, "face": {"n": 2, "ids": ["f2"]}});
    let (one, two) = (json!([lan]), json!([lan, ana]));
    // The eyes were late: for a moment the world has nothing of a photo.
    let mut unsaid = one.clone();
    unsaid[0].as_object_mut().unwrap().remove("photo");
    let said = |of: &str, text: &str| Own {
        ago: Duration::from_secs(3),
        theirs: false,
        by: Sayer::default(),
        text: text.into(),
        cut: false,
        as_is: false,
        of: vec![of.into()],
        unheard: String::new(),
    };
    let asked = vec![said("d-7-s1", ask)];
    let since = [asked.clone(), vec![said("t-2-s1", light)]].concat();
    let mut cut = asked.clone();
    cut[0].cut = true;
    cut[0].text = ask.trim_end_matches("you?").trim().into();
    cut[0].unheard = "you?".into();
    // (who is there, the lamp's words, whose line, their words, what the model says they are to the
    // question; what is done with the face)
    for (people, own, face, words, judged, done) in [
        (&one, &asked, Some("f1"), "Yes.", Some("yes"), Some(true)),
        (&one, &cut, Some("f1"), "No!", Some("no"), Some(false)),
        (&two, &asked, Some("f1"), "Yes.", Some("yes"), Some(true)),
        (
            &two,
            &asked,
            Some("f1"),
            "Rather not.",
            Some("no"),
            Some(false),
        ),
        (&unsaid, &asked, Some("f1"), "Yes.", Some("yes"), Some(true)),
        // Nobody saw who said it, and one person is there.
        (&one, &asked, None, "Yes.", Some("yes"), Some(true)),
        (
            &one,
            &asked,
            Some("f1"),
            "Yes, who gave you that?",
            Some("other"),
            None,
        ),
        // The light was asked about since.
        (&one, &since, Some("f1"), "Yes.", Some("other"), None),
        // Another's yes, one of two that nobody saw, and a question the voice never said.
        (&two, &asked, Some("f2"), "Yes, sure.", None, None),
        (&two, &asked, None, "Yes.", None, None),
        (&one, &vec![], Some("f1"), "Yes.", None, None),
    ] {
        let mut turns = vec![Turn::says(&["I'll remember you."])];
        turns.extend(judged.map(|word| Turn::says(&[word])));
        turns.extend(done.map(|_| Turn::says(&["Okay."])));
        let asks = turns.len();
        let model = Scripted::new(turns);
        let senses = Arc::new(AtThePhoto {
            people: people.clone(),
            own: own.clone(),
        });
        let stage = Stage {
            settings: acts::settings(),
            ..Stage::default()
        };
        let stage = Arc::new(stage.answering(ACT_CALL, Ok(json!({"ok": true}))).ending(
            ACT_CALL,
            Duration::from_millis(5),
            Went::Did,
            None,
        ));
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), senses, kept, stage.clone());
        let question = photo::asked(1, "d-7");
        *mind.asked_first.lock().unwrap() = vec![asked_first::Asked {
            at_us: question.at_us.saturating_sub(5_000_000),
            ..question
        }];
        let theirs = Line {
            face: face.map(str::to_owned),
            ..line("l-1", words)
        };
        hear(&mind, theirs).await;
        let did: Vec<Value> = (stage.asked().into_iter())
            .filter(|(_, _, body)| body["action"]["what"] == acts::KEEP_PHOTO_FACE)
            .map(|(_, _, body)| body["action"]["args"].clone())
            .collect();
        let want: Vec<Value> = done.map(|keep| json!({"keep": keep})).into_iter().collect();
        assert_eq!(did, want, "{face:?} {words}");
        assert_eq!(model.asked().len(), asks, "{face:?} {words}");
        if judged.is_some() {
            let told = &model.asked()[1].words;
            let last = own.last().unwrap().text.as_str();
            assert!(told.contains(last) && told.contains(words), "{told}");
            assert_eq!(told.contains(ask), last == ask, "{told}");
        }
        let open = !mind.asked_first.lock().unwrap().is_empty();
        assert_eq!(open, done.is_none(), "{face:?} {words}");
    }
}

/// Words that may mean harm wait for nothing: they aren't judged against what somebody was asked, and it
/// isn't asked of them any more (Reviewer 1 on #12964).
#[tokio::test]
async fn words_of_harm_are_answered_at_once_whatever_was_asked() {
    let lan = json!([{"track": "f1", "ids": ["f1"], "here_s": 60, "photo": "asked",
        "face": {"n": 1, "ids": ["f1"]}}]);
    let own = Own {
        ago: Duration::from_secs(3),
        theirs: false,
        by: Sayer::default(),
        text: "Shall I remember you?".into(),
        cut: false,
        as_is: false,
        of: vec!["d-7-s1".into()],
        unheard: String::new(),
    };
    let senses = Arc::new(AtThePhoto {
        people: lan,
        own: vec![own],
    });
    let model = Scripted::new(vec![Turn::says(&["I'm here with you."])]);
    let stage = Arc::new(Stage::default());
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), senses, kept, stage.clone());
    let question = photo::asked(1, "d-7");
    *mind.asked_first.lock().unwrap() = vec![asked_first::Asked {
        at_us: question.at_us.saturating_sub(5_000_000),
        ..question
    }];
    let care = Line {
        care: true,
        face: Some("f1".into()),
        ..line("l-1", "No. I can't go on.")
    };
    let (decision, _) = hear(&mind, care).await;
    assert!(decision.said);
    let asked = model.asked();
    assert_eq!(asked.len(), 1, "only the answer");
    assert!(
        !asked[0]
            .system
            .contains("whether you may remember their face")
    );
    assert!(mind.asked_first.lock().unwrap().is_empty());
}

/// Without the question asked, the talk's own call keeps nobody: it is told to ask. What it is told while
/// somebody was asked and hasn't said has no name in it.
#[tokio::test]
async fn the_talk_keeps_no_face_from_a_photo_by_its_own_word() {
    let lan = |photo: &str| {
        json!([{"track": "f1", "ids": ["f1"], "here_s": 60, "photo": photo,
            "face": {"n": 1, "ids": ["f1"]}}])
    };
    for photo in ["asked", "to_ask"] {
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(acts::KEEP_PHOTO_FACE, json!({"keep": true})),
            Turn::says(&["Shall I remember you?"]),
        ]);
        let senses = Arc::new(AtThePhoto {
            people: lan(photo),
            own: Vec::new(),
        });
        let stage = Arc::new(Stage {
            settings: acts::settings(),
            ..Stage::default()
        });
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), senses, kept, stage.clone());
        let theirs = Line {
            face: Some("f1".into()),
            ..line("l-1", "You can remember me.")
        };
        hear(&mind, theirs).await;
        assert!(stage.asked().is_empty(), "{:?}", stage.asked());
        let asked = model.asked();
        let told = asked[0].system.contains("and they haven't said");
        assert_eq!(told, photo == "asked", "{}", asked[0].system);
        assert!(
            json!(asked[1].messages)
                .to_string()
                .contains("ask_them_first")
        );
        assert!(!mind.asked_first.lock().unwrap().is_empty());
    }
}

/// The work going is told with the next line only once the lamp really asked which, and never after
/// a forget. Its words are for who asked for it: another's line, or one nobody can place, hears
/// that it is somebody's.
#[tokio::test]
async fn the_work_going_is_told_once_asked_and_its_words_only_to_whose_it_is() {
    let person = |face: &str, id: &str| {
        json!({"track": face, "ids": [face], "person": id,
        "face": {"n": face[1..].parse::<u64>().unwrap(), "ids": [face]}})
    };
    let people = json!({"people": [person("f1", "p-00000000000000aa"),
        person("f2", "p-00000000000000bb")]});
    let asks = &["The poem or the other one?"][..];
    // (the answer after the list, who says the next line, a forget between; told, with its words)
    for (answer, next, forget, told, words) in [
        (asks, Some(0), false, true, true),
        (asks, Some(1), false, true, false),
        (asks, None, false, true, false),
        (asks, Some(0), true, false, false),
        (&[][..], Some(0), false, false, false),
    ] {
        let room = Arc::new(Room {
            world: Mutex::new(Some(people.clone())),
            ..Room::default()
        });
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(STOP_TASK, json!({})),
            Turn::says(answer),
            Turn::says(&["Okay."]),
        ]);
        let mind = Mind::with_tasks(
            model.clone(),
            room.clone(),
            Arc::new(Kept::default()),
            Stage::none(),
            handed.clone(),
        );
        hear(&mind, said_by("line-1", "Stop that work.", Some(0))).await;
        let by = handed.asks()[0].1.person.clone();
        assert_eq!(by.as_deref(), Some("p-00000000000000aa"));
        if forget {
            let now = crate::clock::now_us();
            room.forgot_us.store(now, Ordering::SeqCst);
        }
        hear(&mind, said_by("line-2", "The poem.", next)).await;
        let asked = model.asked();
        let system = &asked[2].system;
        let case = format!("{answer:?} {next:?} {forget}");
        assert_eq!(system.contains("asked you to stop work"), told, "{case}");
        let by = if words {
            "0 s ago they asked you"
        } else {
            "0 s ago somebody asked you"
        };
        assert_eq!(system.contains(by), told, "{case}");
        assert_eq!(system.contains("write a poem"), words, "{case}");
        assert!(!system.contains("p-0000"), "{case}");
    }
}

/// A talk begun beside "was it said to me?" only looks at the work going: let go, it leaves the list
/// for the line that answers. When the eyes know who speaks only by the verdict, or the list was
/// forgotten by then, the talk is asked anew.
#[tokio::test]
async fn a_talk_begun_early_leaves_the_work_going_for_the_line_that_says_which() {
    const ANA: &str = "p-00000000000000aa";
    let world = |person: Option<&str>| {
        json!({"people": [{"track": "f1", "ids": ["f1"], "person": person,
        "face": {"n": 1, "ids": ["f1"]}}]})
    };
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Then {
        LetGo,
        Known,
        Forgot,
        Same,
    }
    for then in [Then::LetGo, Then::Known, Then::Forgot, Then::Same] {
        let room = Arc::new(Room {
            world: Mutex::new(Some(world((then != Then::Known).then_some(ANA)))),
            ..Room::default()
        });
        let model = Scripted::new(vec![Turn::says(&["Okay."]), Turn::says(&["Okay."])]);
        let mind = Mind::with_tasks(
            model.clone(),
            room.clone(),
            Arc::new(Kept::default()),
            Stage::none(),
            Handed::answering(Ok(())),
        );
        *mind.which.lock().unwrap() = Some(AskedWhich {
            going: json!([{"task": 7, "asked_by": "them", "work": "write a poem"}]),
            person: Some(ANA.to_owned()),
            at_us: crate::clock::now_us(),
            said: true,
        });
        let poem = said_by("line-2", "The poem one.", Some(0));
        let mut answers = poem.clone();
        mind.begin(poem, &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        match then {
            Then::LetGo => {
                mind.drop_begun("line-2", "not_called");
                answers.line = "line-3".to_owned();
            }
            Then::Known => *room.world.lock().unwrap() = Some(world(Some(ANA))),
            Then::Forgot => {
                tokio::time::sleep(Duration::from_millis(2)).await;
                let now_us = crate::clock::now_us();
                room.forgot_us.store(now_us, Ordering::SeqCst);
            }
            Then::Same => {}
        }
        hear(&mind, answers).await;
        let asked = model.asked();
        assert_eq!(
            asked.len(),
            if then == Then::Same { 1 } else { 2 },
            "{then:?}"
        );
        let told = asked.last().unwrap().system.contains("write a poem");
        assert_eq!(told, then != Then::Forgot, "{then:?}");
        assert!(mind.which.lock().unwrap().is_none(), "{then:?}: told once");
    }
}

/// A number that is none stops nothing: never the only work going in its place.
#[tokio::test]
async fn a_work_number_that_is_none_stops_nothing() {
    let handed = Handed::answering(Ok(()));
    let calls = [
        json!({"task": "poem"}),
        json!({"task": 0}),
        json!({"task": -7}),
    ];
    let script = calls.map(|args| {
        [
            Turn::says(&[]).calling(STOP_TASK, args),
            Turn::says(&["Which one do you mean?"]),
        ]
    });
    let (mind, _, _) = tasked(script.into_iter().flatten().collect(), &handed);
    for id in ["line-1", "line-2", "line-3"] {
        let (decision, _) = hear(&mind, said_by(id, "Stop the poem.", None)).await;
        assert!(decision.acts.is_empty());
    }
    assert!(handed.asks().is_empty());
}

/// A lamp whose long work goes to `handed`.
fn tasked(turns: Vec<Turn>, handed: &Arc<Handed>) -> (Arc<Mind>, Arc<Scripted>, Arc<Kept>) {
    let model = Scripted::new(turns);
    let kept = Arc::new(Kept::default());
    let senses = Given {
        world: Some(standing()),
        recalled: vec![],
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::with_tasks(
        model.clone(),
        Arc::new(senses),
        kept.clone(),
        Stage::none(),
        handed.clone(),
    );
    (mind, model, kept)
}

/// A line said by a person the eyes placed in slot `who`, or by nobody placed.
fn said_by(id: &str, words: &str, who: Option<u8>) -> Line {
    Line {
        who,
        face: who.map(|at| format!("f{}", at + 1)),
        ..line(id, words)
    }
}

fn task(verb: &str, setting: &str) -> Act {
    Act::new("tasks", verb, Some(setting.to_owned()))
}

/// The model's two rounds for a line asking for the work: it hands it over, then says so.
fn handing(work: &str) -> [Turn; 2] {
    [
        Turn::says(&[]).calling(START_TASK, json!({"task": work})),
        Turn::says(&["My agent's on it."]),
    ]
}

#[tokio::test]
async fn handover_leaves_private_words_before_the_request_on_the_same_line_at_home() {
    let handed = Handed::answering(Ok(()));
    let job = "Look up trains to my sister's.";
    let (mind, _, _) = tasked(handing(job).to_vec(), &handed);
    let words = "My test results came, I'm frightened. Can you look up trains to my sister's?";
    hear(&mind, said_by("l-20", words, Some(1))).await;
    let asks = handed.asks();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].2, job);
    assert_eq!(asks[0].1.handover, Default::default());
}

fn turns(lines: Vec<Vec<Turn>>) -> Vec<Turn> {
    lines.into_iter().flatten().collect()
}

struct LastExchange(Mutex<Vec<Own>>);
impl Senses for LastExchange {
    fn world(&self) -> Option<Value> {
        Some(standing())
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn own_lines(&self) -> Vec<Own> {
        self.0.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn thanks_from_an_unnamed_speaker_keeps_the_job_call_without_its_details() {
    let senses = Arc::new(LastExchange(Mutex::default()));
    let handed = Handed::with_start(Ok(()), Start::Asked);
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(
            START_TASK,
            json!({"task":"write a plan","on":"Office","tell":true}),
        ),
        Turn::says(&["I asked."]),
        Turn::says(&["You're welcome."]),
    ]);
    let mind = Mind::with_tasks(
        model.clone(),
        senses.clone(),
        Arc::new(Kept::default()),
        Stage::none(),
        handed.clone(),
    );
    hear(&mind, said_by("l-21", "Write a plan on my laptop", None)).await;
    assert!(handed.asks()[0].1.person.is_none());
    *senses.0.lock().unwrap() = vec![Own {
        ago: Duration::ZERO,
        theirs: false,
        by: Sayer::default(),
        text: "I asked.".into(),
        cut: false,
        as_is: false,
        of: vec!["l-21".into()],
        unheard: String::new(),
    }];
    hear(&mind, said_by("l-22", "Thanks!", None)).await;
    let messages = model.asked().last().unwrap().messages.clone();
    let call = messages
        .iter()
        .find_map(|m| m["tool_calls"].as_array())
        .expect("previous call");
    assert_eq!(call.len(), 1);
    let reply = messages
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("previous reply");
    assert_eq!(reply["tool_call_id"], call[0]["id"]);
    assert_eq!(call[0]["function"]["name"], START_TASK);
    assert_eq!(call[0]["function"]["arguments"], "{}");
    assert_eq!(reply["content"], json!({"state":"asked"}).to_string());
    assert_eq!(handed.asks().len(), 1);
}

#[tokio::test]
async fn the_next_exchange_reads_the_job_change_by_ask() {
    let handed = Handed::with_start(Ok(()), Start::Asked);
    let (mind, _, _) = tasked(
        vec![
            Turn::says(&[]).calling(START_TASK, json!({"task":"write a plan", "tell":true})),
            Turn::says(&["I asked."]),
        ],
        &handed,
    );
    hear(&mind, said_by("l-21", "Write a plan", Some(1))).await;
    let id = handed.asks()[0].1.id.clone();
    let own = [Own {
        ago: Duration::ZERO,
        theirs: false,
        by: Sayer::default(),
        text: "I asked.".into(),
        cut: false,
        as_is: false,
        of: vec!["l-21".into()],
        unheard: String::new(),
    }];
    let world = json!({"self":{"tasks":[{"id":7, "ask":id, "status":"done", "line_us":7,
        "person":BEN, "on":"Office","tell":true,"note":"private answer"}]}});
    let read = |person: Option<&str>| {
        mind.as_talk(
            &own,
            &Sayer {
                person: person.map(str::to_owned),
                ..Sayer::default()
            },
            Some(&world),
        )
    };
    let talk = read(Some(BEN));
    let result: Value = serde_json::from_str(talk[1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        result,
        json!({"was":{"state":"asked","tell":true},
        "now":{"state":"done","task":7,"on":"Office","tell":true}})
    );
    for person in [None, Some("other")] {
        let talk = read(person);
        let call = &talk[0]["tool_calls"][0];
        assert_eq!(call["function"]["name"], START_TASK);
        assert_eq!(call["function"]["arguments"], "{}");
        assert_eq!(talk[1]["tool_call_id"], call["id"]);
        assert_eq!(talk[1]["content"], json!({"state":"asked"}).to_string());
    }
}

#[test]
fn a_job_refused_before_dispatch_still_has_a_call() {
    let (mind, _, _) = tasked(vec![], &Handed::answering(Ok(())));
    let call = Call {
        id: "start-1".into(),
        name: START_TASK.into(),
        args: json!({"task":"private request"}),
    };
    let result = json!({"ok":false, "why":tasks::UNDER_WAY, "going":["private work"]});
    mind.held
        .did("l-1", 1, vec![("d-1-a1".into(), call, result)]);
    let own = [Own {
        ago: Duration::ZERO,
        theirs: false,
        by: Sayer::default(),
        text: "Already busy.".into(),
        cut: false,
        as_is: false,
        of: vec!["l-1".into()],
        unheard: String::new(),
    }];
    let talk = mind.as_talk(&own, &Sayer::default(), None);
    let call = &talk[0]["tool_calls"][0];
    assert_eq!(call["function"]["name"], START_TASK);
    assert_eq!(call["function"]["arguments"], "{}");
    assert_eq!(talk[1]["tool_call_id"], call["id"]);
    assert_eq!(talk[1]["content"], json!({"ok":false}).to_string());
}

/// "Say that again" after a long answer: with the first 300 characters alone the rest was lost. The older ones are
/// told in the list by their beginning.
#[test]
fn the_last_answer_goes_whole_into_the_talk() {
    let (mind, _, _) = tasked(vec![], &Handed::answering(Ok(())));
    let long = format!(
        "{} And the last word is \"quince\".",
        "It rained. ".repeat(60)
    );
    let own = [Own {
        ago: Duration::ZERO,
        theirs: false,
        by: Sayer::default(),
        text: long.clone(),
        cut: false,
        as_is: false,
        of: vec!["l-1".into()],
        unheard: String::new(),
    }];
    let whole = long.replace('"', "'");
    let talk = mind.as_talk(&own, &Sayer::default(), None);
    assert_eq!(talk[0]["content"], whole);
    // Whoever is asked whether a thought was said already has the last word of it too.
    let since = mind.lines_since(&own, &Sayer::default(), None, Duration::ZERO);
    assert_eq!(since[0].words, whole);
}

#[tokio::test]
async fn a_question_blocking_the_next_job_reaches_the_talk_on_its_first_reply() {
    let handed = Handed::with_start(Ok(()), Start::Blocked(12));
    let script = vec![
        Turn::says(&["I'll ask."]).calling(START_TASK, json!({"task":"write a plan"})),
        Turn::says(&["Which train did you want?"]),
    ];
    let (mind, model, _) = tasked(script, &handed);
    let (said, _) = hear(&mind, said_by("l-21", "Write a plan", Some(1))).await;
    assert_eq!(said.acts, [task("run", "asked")]);
    assert_eq!(handed.asks().len(), 1);
    let told = model.asked()[1].messages.last().unwrap().clone();
    assert_eq!(
        told["content"],
        json!({"ok": true, "state":"asked","begun":false,
        "waiting_for_answer_on_task":12, "was":{"state":"asked","tell":false},
        "now":{"state":"asked","tell":false,"begun":false}})
        .to_string()
    );
}

#[tokio::test]
async fn a_promise_to_do_work_is_corrected_when_the_second_look_only_asked() {
    for start in [Start::Asked, Start::Blocked(9)] {
        let handed = Handed::with_start(Ok(()), start.clone());
        let script = vec![
            Turn::says(&["My agent is writing it."]),
            Turn::says(&[])
                .calling(START_TASK, json!({"task":"make a shopping list"}))
                .undone(),
            Turn::says(&["I only asked."]),
        ];
        let (mind, model, _) = tasked(script, &handed);
        let (_, out) = hear(&mind, said_by("l-20", "Make a shopping list", Some(1))).await;
        assert_eq!(handed.asks().len(), 1);
        assert!(out.concat().contains("I only asked."), "{out:?}");
        let told = model.asked()[2].messages.last().unwrap().clone();
        let result: Value = serde_json::from_str(told["content"].as_str().unwrap()).unwrap();
        assert_eq!(result["state"], "asked");
        if let Start::Blocked(id) = start {
            assert_eq!(result["waiting_for_answer_on_task"], id);
        }
    }
}

#[test]
fn work_recovers_a_refusal_when_its_live_end_was_missed() {
    use pai_msgs::ActHolds;
    use std::time::Instant;
    let kept = crate::outcomes::Kept::default();
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut out = bus
        .publisher_declared(&ActHolds::topic("tasks"), &ActHolds::declaration(), "tasks")
        .unwrap();
    let mut list = ActHolds::default();
    list.ends(serde_json::from_value(json!({"id":"ask-1","status":"stopped","kind":"work","what":"run","why":"busy","began":false,"at_us":5,"took_ms":0})).unwrap());
    list.told("ask-1");
    out.publish_json(6, &list).unwrap();
    assert_eq!(kept.reply_to("ask-2", 1, Instant::now(), &bus), None);
    assert_eq!(
        kept.reply_to("ask-1", 1, Instant::now(), &bus),
        Some(crate::outcomes::Began::Not("busy".to_owned()))
    );
}

#[test]
fn work_can_be_read_from_the_start_listener_unless_the_store_is_ambiguous() {
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let starts = Arc::new(crate::outcomes::Kept::default());
    let tasks = tasks::ActTasks::new(bus, starts.clone());
    let senses = Given {
        world: Some(standing()),
        recalled: vec![],
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::with_tasks(
        Scripted::new(vec![]),
        Arc::new(senses),
        Arc::new(Kept::default()),
        Stage::none(),
        Arc::new(tasks),
    );
    let mut report: pai_msgs::TasksProgress = serde_json::from_value(json!({
        "store_id": "0a1b2c3d".repeat(4), "tasks": [{"id": 12, "status": "done", "line_us": 5,
            "person": ANA, "goal": "trains to Hue", "note": "x".repeat(299)+"…"}]}))
    .unwrap();
    starts.works(report.clone());
    let offered = mind.report_for(&report.tasks).unwrap();
    assert_eq!(offered.store_id, report.store_id);
    report.store_id = "aa".repeat(16);
    mind.work(&report);
    assert!(mind.report_for(&report.tasks).is_none());
    assert_ne!(offered.store_id, report.store_id);
}

#[tokio::test]
async fn unconfirmed_work_is_visible_without_a_second_start() {
    use pai_msgs::TasksRequest;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut requests = bus
        .subscribe_typed(
            TasksRequest::TOPIC,
            TasksRequest::READER,
            TasksRequest::TYPE,
        )
        .unwrap();
    let tasks = tasks::ActTasks::new(bus, Arc::new(crate::outcomes::Kept::default()));
    let mut script = handing("my private list").to_vec();
    script.extend(handing("my private list"));
    let model = Scripted::new(script);
    let mut world = standing();
    world["self"]["tasks"] = json!([]);
    let senses = Given {
        world: Some(world),
        recalled: vec![],
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::with_tasks(
        model.clone(),
        Arc::new(senses),
        Arc::new(Kept::default()),
        Stage::none(),
        Arc::new(tasks),
    );
    hear(&mind, said_by("l-80", "Make my list", None)).await;
    let (said, _) = hear(&mind, said_by("l-81", "How far is it?", None)).await;
    let prompt = model.asked()[2].messages[0]["content"].to_string();
    assert!(prompt.contains("hasn't said yet that it began"), "{prompt}");
    assert!(!prompt.contains("No work has been handed over"));
    assert!(!prompt.contains("my private list"));
    assert_eq!(said.acts, [task("run", tasks::UNCONFIRMED)]);
    assert!(requests.recv(Duration::from_millis(50)).unwrap().is_some());
    assert!(requests.recv(Duration::from_millis(50)).unwrap().is_none());
}

/// A fast result can be the first report of a job. Its status reaches the
/// talk without any claim that the agent is still at work.
#[tokio::test]
async fn the_handoff_says_what_the_first_report_already_knows() {
    use crate::outcomes::Report;
    use pai_msgs::WorkStatus;
    for (status, why, state) in [
        (WorkStatus::Failed, Some("folder_missing"), "failed"),
        (WorkStatus::Failed, None, "failed"),
        (WorkStatus::Unsure, None, "unsure"),
        (WorkStatus::Done, None, "done"),
        (WorkStatus::Stopped, None, "stopped"),
    ] {
        let report = Report {
            status,
            why: why.map(str::to_owned),
            owed: true,
        };
        let handed = Handed::with_start(Ok(()), Start::Reported(report));
        let call = || Turn::says(&[]).calling(START_TASK, json!({"task":"write a plan"}));
        let (mind, model, _) = tasked(vec![call(), Turn::says(&["Okay."])], &handed);
        let (decision, _) = hear(&mind, said_by("l-21", "Write a plan", Some(1))).await;
        assert_eq!(decision.acts, [task("run", state)]);
        let asks = model.asked();
        let result = &asks[1].messages.last().unwrap()["content"];
        let result: Value = serde_json::from_str(result.as_str().unwrap()).unwrap();
        assert_eq!(result["state"], state);
        assert_eq!(result["why"].as_str(), why);
        assert_eq!(result["begun"].as_bool(), why.map(|_| false));
        assert_eq!(result["reported_separately"], true);
        assert_ne!(result["ok"], true);
        assert_eq!(result["was"], json!({"state":"asked","tell":false}));
        assert_eq!(result["now"]["state"], state);
        assert!(result["effect"].is_null());
        assert!(result["note"].is_null());
    }
}

/// A job is announced once. Said as it is handed over, those words were the answer, and the model isn't asked again;
/// with nothing said, or when nobody took the work, it is.
#[tokio::test]
async fn work_is_announced_once() {
    let first = "My agent's writing your plan. I'll tell you when it's done!";
    for (said, taken, rounds) in [
        (first, Ok(()), 1),
        ("", Ok(()), 2),
        (first, Err("not_reached".to_owned()), 2),
    ] {
        let handed = Handed::answering(taken);
        let script = vec![
            Turn::says(&[said]).calling(START_TASK, json!({"task": "write me a plan"})),
            Turn::says(&["Second."]),
        ];
        let (mind, model, _) = tasked(script, &handed);
        let (_, out) = hear(&mind, said_by("l-20", "Write me a plan", Some(1))).await;
        assert_eq!(handed.asks().len(), 1, "{said}");
        assert_eq!(model.asked().len(), rounds, "{said} {out:?}");
        assert_eq!(out.concat().contains("Second."), rounds == 2, "{out:?}");
    }
}

/// News due later cannot correct a claim that the agent has already started.
#[tokio::test]
async fn a_refusal_to_start_corrects_the_same_answer_even_when_news_is_due() {
    use crate::outcomes::Report;
    use pai_msgs::WorkStatus;
    let said = "I've started sorting them.";
    let correction = "Sorry, I couldn't start. The folder is missing.";
    for (status, why, correct) in [
        (WorkStatus::Failed, Some("folder_missing"), true),
        (WorkStatus::Failed, None, false),
        (WorkStatus::Done, None, false),
    ] {
        let report = Report {
            status,
            why: why.map(str::to_owned),
            owed: true,
        };
        let handed = Handed::with_start(Ok(()), Start::Reported(report));
        let script = vec![
            Turn::says(&[said]).calling(START_TASK, json!({"task": "sort my files"})),
            Turn::says(&[correction]),
        ];
        let (mind, model, _) = tasked(script, &handed);
        let (_, out) = hear(&mind, said_by("l-20", "Sort my files", Some(1))).await;
        assert_eq!(handed.asks().len(), 1);
        if correct {
            assert_eq!(out.concat().trim(), format!("{said} {correction}"));
            let asks = model.asked();
            let reply = &asks[1].messages.last().unwrap()["content"];
            let result: Value = serde_json::from_str(reply.as_str().unwrap()).unwrap();
            assert_eq!(result["begun"], false);
            assert_eq!(result["why"], "folder_missing");
            assert_eq!(result["reported_separately"], true);
        } else {
            assert_eq!(out.concat().trim(), said);
            assert_eq!(model.asked().len(), 1);
        }
    }
}

/// Where a person said the work goes is asked with it; a place that is none is said back, and
/// nothing is started anywhere else.
#[tokio::test]
async fn work_goes_where_the_person_said_or_nowhere() {
    let handed = Handed::answering(Ok(()));
    let on = |on: &str| {
        let args = json!({"task": "tidy my notes", "on": on});
        vec![
            Turn::says(&[]).calling(START_TASK, args),
            Turn::says(&["Okay."]),
        ]
    };
    // A control character cannot be part of a name. The talk can reject it itself.
    let script = turns(vec![on("Claude on office"), on("my\nlaptop")]);
    let (mind, model, _) = tasked(script, &handed);
    let (there, _) = hear(&mind, said_by("l-20", "Do this in the office", Some(1))).await;
    assert_eq!(there.acts, [task("run", "accepted")]);
    let (nowhere, _) = hear(&mind, said_by("l-21", "Do it on my laptop", Some(1))).await;
    assert!(nowhere.acts.is_empty());
    let asks = handed.asks();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].1.on.as_deref(), Some("Claude on office"));
    let asked = model.asked();
    let told = asked[3].messages.last().unwrap();
    let why = json!({"ok": false, "why": "no_such_computer"});
    assert_eq!(told["content"], why.to_string());

    // “My laptop” can be a real name. Only the task service knows whether it is paired.
    let missing = Handed::answering(Err(pai_msgs::NO_COMPUTER.to_owned()));
    let (mind, model, _) = tasked(on("My laptop"), &missing);
    let (refused, _) = hear(&mind, said_by("l-22", "Do it on my laptop", Some(1))).await;
    assert_eq!(refused.acts, [task("run", pai_msgs::NO_COMPUTER)]);
    let asks = missing.asks();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].1.on.as_deref(), Some("My laptop"));
    let asked = model.asked();
    // This one reached the service and was refused, unlike an invalid place above.
    assert_eq!(
        asked[1].messages.last().unwrap()["content"],
        json!({"ok":false, "state":"failed", "why":"no_such_computer",
            "was":{"state":"asked","tell":false,"on":"My laptop"},
            "now":{"state":"failed","tell":false,"why":"no_such_computer"}})
        .to_string()
    );
}

/// The computers `pai-tasks` knows as a line comes are the places its work can be sent to.
#[tokio::test]
async fn work_is_offered_to_the_computers_there_are() {
    struct Paired(Vec<String>);
    impl Senses for Paired {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn places(&self) -> Vec<String> {
            self.0.clone()
        }
    }
    /// Keeps the places it was offered, and answers from its script.
    struct Offered(Arc<Scripted>, Mutex<Vec<Value>>);
    impl Model for Offered {
        fn ask(&self, ask: crate::model::Ask) -> tokio::sync::mpsc::Receiver<crate::model::Piece> {
            let start = (ask.tools.iter()).find(|tool| tool["function"]["name"] == START_TASK);
            let on = start.map(|tool| tool["function"]["parameters"]["properties"]["on"].clone());
            self.1
                .lock()
                .unwrap()
                .push(on.unwrap_or_default()["enum"].take());
            self.0.ask(ask)
        }
    }
    for (paired, offered) in [
        (vec!["office".to_owned()], json!(["robot", "office"])),
        (Vec::new(), Value::Null),
    ] {
        let model = Arc::new(Offered(
            Scripted::new(vec![Turn::says(&["Hm."])]),
            Mutex::default(),
        ));
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Paired(paired)),
            Arc::new(Kept::default()),
            Stage::none(),
            Handed::answering(Ok(())),
        );
        hear(&mind, said_by("l-20", "Find my tax file", Some(1))).await;
        assert_eq!(model.1.lock().unwrap()[0], offered);
    }
}

/// That they asked to be told as it ends goes with the work, and is left out when they didn't.
#[tokio::test]
async fn that_they_asked_to_be_told_goes_with_the_work() {
    for (args, tell) in [
        (json!({"task": "tidy my notes", "tell": true}), true),
        (json!({"task": "tidy my notes", "tell": false}), false),
        (json!({"task": "tidy my notes"}), false),
    ] {
        let handed = Handed::answering(Ok(()));
        let script = vec![
            Turn::says(&[]).calling(START_TASK, args.clone()),
            Turn::says(&["Okay."]),
        ];
        let (mind, _, _) = tasked(script, &handed);
        let words = "Tidy my notes and tell me when it's done";
        hear(&mind, said_by("l-20", words, Some(1))).await;
        let asks = handed.asks();
        assert_eq!(asks.len(), 1);
        assert_eq!(asks[0].1.tell, tell, "{args}");
    }
}

/// Work asked for starts on the asking, under its act's own id and the person's line, and the talk is
/// told that it has begun and where. A second yes is nobody's business: nothing waits.
#[tokio::test]
async fn work_starts_on_the_line_that_asks_for_it() {
    let handed = Handed::answering(Ok(()));
    let script = handing("Build me a weather app").into();
    let (mind, model, kept) = tasked(script, &handed);
    let (said, _) = hear(&mind, said_by("l-20", "Build me a weather app", Some(1))).await;
    assert_eq!(said.acts, [task("run", "accepted")]);
    let asks = handed.asks();
    let [(verb, ask, work)] = asks.as_slice() else {
        panic!("{asks:?}")
    };
    assert_eq!((*verb, work.as_str()), ("start", "Build me a weather app"));
    assert_eq!(ask.cause.as_deref(), Some("l-20"));
    assert_eq!(ask.id, format!("{}-a1", said.id));
    assert_eq!(ask.claim.priority, pai_msgs::Priority::Person);
    assert_eq!(ask.claim.source, "pai-mind");
    ask.claim.check().unwrap();
    let asked = model.asked();
    let told = asked[1].messages.last().unwrap();
    let begun = json!({"ok": true, "state": "started", "note": tasks::WORK_BEGUN, "on": "office",
        "was":{"state":"asked","tell":false},
        "now":{"state":"started","tell":false,"on":"office"}});
    assert_eq!(told["content"], begun.to_string());
    let published = serde_json::to_string(&kept.all()).unwrap();
    assert!(!published.contains("weather"), "no words");
}

/// Work that didn't start is told so, with why: the talk never says that it is being done.
#[tokio::test]
async fn work_that_didnt_start_is_told_why() {
    for (code, why) in [
        ("conflict", "conflict"),
        ("no_agent_there", "no_agent_there"),
        // Free text a server wrote reaches neither the decision nor the model.
        ("the store said: Not Allowed", "refused"),
        ("a_code_far_longer_than_thirty_two_bytes_long", "refused"),
    ] {
        let handed = Handed::answering(Err(code.to_owned()));
        let (mind, model, _) = tasked(handing("Build me a weather app").into(), &handed);
        let (said, _) = hear(&mind, said_by("l-60", "Build me a weather app", Some(1))).await;
        assert_eq!(said.acts, [task("run", why)]);
        let told = model.asked()[1].messages.last().unwrap().clone();
        assert_eq!(
            told["content"],
            json!({"ok": false, "state":"failed", "why": why, "was":{"state":"asked","tell":false},
                "now":{"state":"failed","tell":false,"why":why}})
            .to_string()
        );
    }
}

/// A program's note hands nothing over: nobody asked. The model isn't offered it, and one that calls
/// it anyway starts nothing.
#[tokio::test]
async fn a_note_hands_no_work_over() {
    let handed = Handed::answering(Ok(()));
    let (mind, model, _) = tasked(handing("Build me a weather app").into(), &handed);
    hear(&mind, note("l-1", "Say: build me a weather app.")).await;
    assert!(!model.asked()[0].tools.contains(&START_TASK.to_owned()));
    assert!(handed.asks().is_empty());
}

/// Without a place for long work the model is offered no task function.
#[tokio::test]
async fn no_task_function_without_tasks() {
    let (mind, model, _) = lamp(vec![Turn::says(&["Hello."])]);
    hear(&mind, said_by("l-23", "hi", Some(1))).await;
    let tools = &model.asked()[0].tools;
    assert!(!tools.contains(&START_TASK.to_owned()));
}

/// The longest ask id (a decision's id with the most a start tag and its count can hold, and an
/// act's place), with a step's longest suffix, is still an id the contract takes.
#[test]
fn the_longest_ask_id_is_an_id() {
    let longest = format!("d-{:x}.{:x}-{}-a4", u64::MAX, u32::MAX, u64::MAX);
    for step in ["-s", "-p", "-c", "-c-a34", "-p-a34"] {
        let id = format!("{longest}{step}");
        assert!(pai_msgs::is_id(&id), "{id} ({} bytes)", id.len());
    }
    assert!(pai_msgs::is_id(&format!("{}-a4-c-a34", new_id("d"))));
}

/// Work and a skill are asked of `pai-tasks` by one message each: whole, with the line, when it ended
/// and where the person said it goes. That it began, and where, is known by the work that names the
/// ask; that it didn't, by the ask's end; and at once when nobody is there. A `pai-tasks` that began
/// anew without the work is asked again under the same number; one that says nothing has the ask.
#[test]
fn work_is_asked_for_once_and_known_to_have_begun_or_not() {
    use pai_msgs::{RobotOutcome, TasksProgress, TasksRequest};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let kept = Arc::new(crate::outcomes::Kept::default());
    let act = tasks::ActTasks::new(bus.clone(), Arc::clone(&kept));
    let ask = |id: &str, on: Option<&str>| tasks::TaskAsk {
        handover: Default::default(),
        id: id.to_owned(),
        cause: Some("l-1".to_owned()),
        line_us: Some(7),
        person: None,
        on: on.map(str::to_owned),
        tell: on.is_some(),
        claim: pai_msgs::Claim {
            source: "pai-mind".to_owned(),
            priority: pai_msgs::Priority::Person,
            clock_id: "boot".to_owned(),
            until_us: 9,
        },
    };
    let words = format!("Where are my keys? {}", "It rains a lot here. ".repeat(40));
    let start = |id: &str, on: Option<&str>| {
        let skill = on.is_none().then_some("look-for-things");
        tasks::Tasks::start(&act, &ask(id, on), skill, &words)
    };
    assert_eq!(start("d-0-a1", None), Err("not_there".to_owned()));
    // A recording sees every ask. That doesn't mean anybody took the work.
    let mut recorder = bus
        .subscribe_typed(TasksRequest::TOPIC, "record", TasksRequest::TYPE)
        .unwrap();
    assert_eq!(start("d-0-a2", None), Err("not_there".to_owned()));
    assert!(tasks::Tasks::unanswered(&act).is_empty());
    let recorded = recorder.recv(Duration::from_secs(3)).unwrap().unwrap();
    assert_eq!(recorded.parse::<TasksRequest>().unwrap().id, "d-0-a2");
    let mut asks = bus
        .subscribe_typed(
            TasksRequest::TOPIC,
            TasksRequest::READER,
            TasksRequest::TYPE,
        )
        .unwrap();
    let mut seen = || {
        let ask = asks.recv(Duration::from_secs(3)).unwrap().unwrap();
        ask.parse::<TasksRequest>().unwrap()
    };
    let works = |since_us: u64, tasks: Value| {
        let works: TasksProgress = serde_json::from_value(
            json!({"store_id": "a".repeat(32), "since_us": since_us, "tasks": tasks}),
        )
        .unwrap();
        kept.works(works);
    };
    let begun = |id: &str, on: &str| json!([{"id": 3, "status": "started", "line_us": 7, "ask": id, "on": on}]);
    std::thread::scope(|scope| {
        let skill = scope.spawn(|| start("d-1-a1", None));
        let asked = seen();
        assert_eq!(
            (asked.cause.as_deref(), asked.line_us, &asked.words),
            (Some("l-1"), Some(7), &words)
        );
        assert_eq!(
            (asked.skill.as_deref(), asked.on),
            (Some("look-for-things"), None)
        );
        assert!(!asked.tell, "nobody asked for that");
        works(1, begun("d-1-a1", "robot"));
        let there = |on: &str| Ok(Start::Begun(Some(on.to_owned())));
        assert_eq!(skill.join().unwrap(), there("robot"));
        let refused = scope.spawn(|| start("d-2-a1", None));
        let waiting = seen();
        assert_eq!(waiting.id, "d-2-a1");
        assert_eq!(tasks::Tasks::unanswered(&act), [waiting]);
        assert!(tasks::Tasks::refused_since(&act, 0).is_empty());
        let end: RobotOutcome = serde_json::from_value(json!({"ask": "d-2-a1", "who": "tasks",
            "what": "run", "outcome": "dropped", "why": "skill_off", "at_us": 9, "took_ms": 1}))
        .unwrap();
        kept.keep(end);
        assert_eq!(refused.join().unwrap(), Err("skill_off".to_owned()));
        assert!(tasks::Tasks::unanswered(&act).is_empty());
        assert!(tasks::Tasks::refused_since(&act, 0).is_empty());
        let lost = scope.spawn(|| start("d-3-a1", Some("office")));
        let first = seen();
        assert_eq!(
            (first.skill.as_deref(), first.on.as_deref()),
            (None, Some("office"))
        );
        works(first.at_us + 1, json!([]));
        let again = seen();
        assert_eq!((again.id, again.words), (first.id, first.words));
        // It is there and waits its turn: known, and not begun.
        let mut waits = begun("d-3-a1", "office");
        waits[0]["waits_for"] = json!("turn");
        works(first.at_us + 1, waits);
        std::thread::sleep(Duration::from_millis(30));
        assert!(!lost.is_finished());
        works(first.at_us + 1, begun("d-3-a1", "office"));
        assert_eq!(lost.join().unwrap(), there("office"));

        let blocked = scope.spawn(|| start("d-9-a1", Some("office")));
        let next = seen();
        let mut queued = begun(&next.id, "office");
        queued[0]["waits_for"] = json!("turn");
        queued[0]["blocked_by"] = json!(2);
        let question = json!({"id":2,"status":"started","line_us":4,"waits_for":"person","asks":7});
        queued.as_array_mut().unwrap().insert(0, question);
        works(1, queued);
        assert_eq!(blocked.join().unwrap(), Ok(Start::Blocked(2)));
        assert!(tasks::Tasks::refused_since(&act, 0).is_empty());
        works(1, begun(&next.id, "office"));
        assert!(tasks::Tasks::refused_since(&act, 0).is_empty());
    });
    // Told as asked, it is owed its end: refused since, that is known once and with why.
    let late = |forgot_us| tasks::Tasks::refused_since(&act, forgot_us);
    let unanswered = || tasks::Tasks::unanswered(&act).len();
    let refuse = |id: &str| {
        let end: RobotOutcome = serde_json::from_value(json!({"ask": id, "who": "tasks",
            "what": "run", "outcome": "dropped", "why": "folder_missing", "at_us": 9, "took_ms": 1}))
        .unwrap();
        kept.keep(end);
    };
    let asked: Vec<TasksRequest> = std::thread::scope(|scope| {
        let each = ["d-4-a1", "d-5-a1", "d-6-a1", "d-8-a1"].map(|id| {
            let asking = scope.spawn(move || start(id, Some("office")));
            (asking, seen())
        });
        let taken = &each[3].1;
        let receipt = pai_msgs::ActHeldAsk {
            id: taken.id.clone(),
            cause: taken.cause.clone(),
            who: pai_msgs::Actor::Tasks,
            what: "run".into(),
            at_us: taken.at_us + 1,
        };
        let (owner, _) = pai_ipc::act_ends::Holds::on(&bus, "tasks").unwrap();
        assert!(owner.keeps(receipt.clone()));
        let asked = each.map(|(asking, seen)| {
            let expected = if seen.id == receipt.id {
                Start::Taken {
                    asked_us: seen.at_us,
                    taken_us: receipt.at_us,
                }
            } else {
                Start::Asked
            };
            assert_eq!(asking.join().unwrap(), Ok(expected));
            seen
        });
        asked.into()
    });
    let [forgotten, refused, lost, queued] = asked.as_slice() else {
        panic!("{asked:?}")
    };
    assert_eq!((late(0).len(), unanswered()), (0, 4));
    // "I asked" was all we could say. The queue is known, but the
    // answer can still be no if the worker ends before the next report.
    let mut waiting = begun(&queued.id, "office");
    waiting[0]["waits_for"] = json!("turn");
    works(1, waiting);
    assert_eq!((late(0).len(), unanswered()), (0, 3));
    refuse(&queued.id);
    let ended = late(0);
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].0.id, queued.id);
    assert_eq!(ended[0].1, "folder_missing");
    assert!(late(0).is_empty());
    refuse(&forgotten.id);
    refuse(&refused.id);
    // What was asked before they had everything forgotten is let go.
    let told = late(forgotten.at_us);
    let [(asked, why)] = told.as_slice() else {
        panic!("{told:?}")
    };
    assert_eq!((&asked.id, why.as_str()), (&refused.id, "folder_missing"));
    assert_eq!((late(0).len(), unanswered()), (0, 1));
    // Lost with the pai-tasks that had it, it is asked again under its number, once for each time.
    works(lost.at_us + 1, json!([]));
    assert!(late(0).is_empty() && late(0).is_empty());
    let again = seen();
    assert_eq!((&again.id, &again.words), (&lost.id, &lost.words));
    assert!(again.at_us > lost.at_us);
    // Work pai-tasks has is told of from there.
    works(lost.at_us + 1, begun(&lost.id, "office"));
    refuse(&lost.id);
    assert_eq!((unanswered(), late(0).len()), (0, 0));
    // The same publisher must notice when the worker goes away again.
    drop(asks);
    assert_eq!(start("d-7-a1", Some("office")), Err("not_there".to_owned()));
    assert_eq!(unanswered(), 0);
}

/// A failure while waiting can arrive by either topic first. Only the work report
/// owes its telling while that writer is still there.
#[test]
fn a_queued_failure_has_one_teller_in_either_order() {
    use pai_msgs::{RobotOutcome, TaskWork, TasksProgress, TasksRequest};
    for (early, end_first, gone) in [
        (true, true, false),
        (true, true, true),
        (false, true, false),
        (false, false, false),
        (false, true, true),
    ] {
        let root = bus_root();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let mut reader = bus
            .subscribe_typed(
                TasksRequest::TOPIC,
                TasksRequest::READER,
                TasksRequest::TYPE,
            )
            .unwrap();
        let kept = Arc::new(crate::outcomes::Kept::default());
        let act = Arc::new(tasks::ActTasks::new(bus.clone(), kept.clone()));
        let ask = TaskAsk {
            handover: Default::default(),
            id: "d-1-a1".into(),
            cause: Some("l-1".into()),
            line_us: Some(7),
            person: None,
            on: None,
            tell: false,
            claim: pai_msgs::Claim {
                source: "pai-mind".into(),
                priority: pai_msgs::Priority::Person,
                clock_id: "boot".into(),
                until_us: 9,
            },
        };
        let start = {
            let act = act.clone();
            let ask = ask.clone();
            move || act.start(&ask, None, "Find the file")
        };
        let starting = if early {
            let starting = std::thread::spawn(start);
            let request = reader.recv(Duration::from_secs(3)).unwrap().unwrap();
            assert_eq!(request.parse::<TasksRequest>().unwrap().id, ask.id);
            Some(starting)
        } else {
            assert_eq!(start(), Ok(Start::Asked));
            None
        };
        let mind = Mind::with_tasks(
            Scripted::new(vec![]),
            Arc::new(Given {
                world: Some(standing()),
                recalled: vec![],
                recall_wait: Duration::ZERO,
            }),
            Arc::new(Kept::default()),
            Stage::none(),
            act,
        );
        let mut writer = bus
            .publisher_declared(TasksProgress::TOPIC, &TasksProgress::declaration(), "tasks")
            .unwrap();
        writer.alive().unwrap();
        let mut work: TasksProgress = serde_json::from_value(json!({
            "store_id":"a".repeat(32), "since_us":1, "tasks":[
                {"id":3,"ask":ask.id,"line_us":7,"status":"started","waits_for":"turn"}]}))
        .unwrap();
        let report = |work: &TasksProgress| {
            work.check().unwrap();
            kept.works_from(work.clone(), Some(writer.boot().to_owned()));
            mind.work(work);
            mind.refused_since();
        };
        let fail = || {
            let end: RobotOutcome = serde_json::from_value(json!({"ask":ask.id,"who":"tasks",
                "what":"run","outcome":"failed","why":"failed","at_us":9,"took_ms":1}))
            .unwrap();
            kept.keep(end);
            mind.refused_since();
        };
        report(&work);
        if end_first {
            fail();
            if let Some(starting) = starting {
                assert_eq!(
                    starting.join().unwrap(),
                    Ok(Start::Reported(crate::outcomes::Report {
                        status: pai_msgs::WorkStatus::Failed,
                        why: None,
                        owed: true,
                    }))
                );
            }
            assert!(mind.owed.lock().unwrap().is_empty());
        }
        if gone {
            drop(writer);
            mind.refused_since();
            mind.refused_since();
            assert_eq!(mind.owed.lock().unwrap().len(), 1);
            continue;
        }
        work.tasks[0].waits_for = None;
        work.tasks[0].status = pai_msgs::WorkStatus::Failed;
        work.tasks[0].untold = Some(TaskWork::NEVER_BEGAN);
        report(&work);
        if !end_first {
            fail();
        }
        assert_eq!(mind.owed.lock().unwrap().len(), 1, "end first: {end_first}");
    }
}

/// The task report can arrive before the world has copied the new row.
#[tokio::test]
async fn current_work_reaches_the_next_line_before_the_world_catches_up() {
    let model = Scripted::new(vec![Turn::says(&["I am checking."])]);
    let mut world = standing();
    world["self"]["tasks"] = json!([]);
    let senses = Given {
        world: Some(world),
        recalled: vec![],
        recall_wait: Duration::ZERO,
    };
    let mind = Mind::with_tasks(
        model.clone(),
        Arc::new(senses),
        Arc::new(Kept::default()),
        Stage::none(),
        Handed::answering(Ok(())),
    );
    let report = serde_json::from_value(json!({"store_id":"a".repeat(32),
        "tasks":[{"id":7,"ask":"d-1","line_us":7,"status":"started","waits_for":"turn",
        "goal":"private shopping list"}]}))
    .unwrap();
    mind.work(&report);
    hear(&mind, said_by("l-2", "How far is it?", None)).await;
    let prompt = &model.asked()[0].system;
    assert!(prompt.contains("number 7") && !prompt.contains("No work has been handed over"));
    assert!(!prompt.contains("private shopping list"));
    assert!(
        mind.current_work(&standing()).is_none(),
        "task service gone"
    );
}

/// "Start it again" while it is going: nothing is started, and the model is told what is going, its
/// number and since when. It starts a second one only by saying that it goes beside the first. Work
/// this very answer has stopped, another skill's and another person's hold nothing up.
#[tokio::test]
async fn work_like_what_is_going_is_started_only_beside_it() {
    const BEN: &str = "p-00000000000000bb";
    let work = "Mail the club that I'm coming";
    let ask = |beside: Value| {
        let args = json!({"task": work, "beside": beside});
        Turn::says(&[]).calling(START_TASK, args)
    };
    let going = |more: Value| {
        let mut one =
            json!({"id": 7, "status": "started", "line_us": 1, "cause": "l-1", "goal": work});
        let more = more.as_object().unwrap().clone();
        one.as_object_mut().unwrap().extend(more);
        one
    };
    let stop = Turn::says(&[]).calling(STOP_TASK, json!({"task": 7}));
    let answer = || Turn::says(&["Okay."]);
    let held = |more: Value| (going(more), vec![ask(Value::Null), answer()], false);
    let begun = |more: Value| (going(more), vec![ask(Value::Null), answer()], true);
    for (one, turns, starts) in [
        held(json!({})),
        held(json!({"waits_for": "turn"})),
        begun(json!({"status": "done"})),
        begun(json!({"skill": "find"})),
        begun(json!({"cause": "l-2"})),
        (going(json!({})), vec![ask(json!(true)), answer()], true),
        (
            going(json!({})),
            vec![stop, ask(Value::Null), answer()],
            true,
        ),
    ] {
        let model = Scripted::new(turns);
        let mut world = standing();
        world["self"]["tasks"] = json!([one]);
        let senses = Given {
            world: Some(world),
            recalled: vec![],
            recall_wait: Duration::ZERO,
        };
        let handed = Handed::answering(Ok(()));
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(senses),
            Arc::new(Kept::default()),
            Stage::none(),
            handed.clone(),
        );
        let (said, _) = hear(&mind, said_by("l-2", "Start it again", Some(1))).await;
        let started = handed.asks().iter().any(|(verb, ..)| *verb == "start");
        assert_eq!(started, starts, "{one}");
        if !starts {
            let reason = if one["waits_for"] == "turn" {
                tasks::UNCONFIRMED
            } else {
                tasks::UNDER_WAY
            };
            assert_eq!(said.acts, [task("run", reason)]);
            let told = model.asked()[1].messages.last().unwrap()["content"].to_string();
            assert!(told.contains("(number 7), asked for"), "{told}");
            assert!(
                !told.contains("club"),
                "whose it is nobody can tell: {told}"
            );
        }
    }
    let of = |person: Option<&str>| {
        let one: pai_msgs::TaskWork =
            serde_json::from_value(going(json!({"person": person}))).unwrap();
        crate::work::under_way(&[one], None, Some("l-2"), Some(BEN)).count()
    };
    assert_eq!((of(Some(BEN)), of(None)), (1, 1));
    assert_eq!(of(Some("p-00000000000000aa")), 0);
}

/// A start with no work in it asks nothing of pai-tasks; the model is told `no_task`.
#[tokio::test]
async fn a_start_with_no_work_asks_nothing() {
    let handed = Handed::answering(Ok(()));
    let script = vec![
        Turn::says(&[]).calling(START_TASK, json!({"task": "  "})),
        Turn::says(&["What should I hand over?"]),
    ];
    let (mind, model, _) = tasked(script, &handed);
    let (decision, _) = hear(&mind, said_by("l-170", "do something", Some(1))).await;
    assert!(decision.acts.is_empty());
    assert!(handed.asks().is_empty());
    let told = model.asked()[1].messages.last().unwrap().clone();
    assert_eq!(
        told["content"],
        json!({"ok": false, "why": "no_task"}).to_string()
    );
}

/// Every setting offered fits an act with all its arguments, a repeated reminder's
/// nine too.
#[test]
fn every_setting_fits_an_act() {
    let settings = acts::settings();
    assert!(!settings.is_empty());
    for setting in settings {
        let args = setting["parameters"]["properties"].clone();
        let args = if args.is_null() { json!({}) } else { args };
        let name = setting["name"].as_str().unwrap();
        // These are taken with a value they have alone: each of them.
        let all = if name == acts::REMEMBER_FACE {
            vec![
                json!({}),
                json!({"name": "Anna Lee", "said": "I'm Anna Lee."}),
                json!({"name": "Anna", "said": "A, N, N, A.", "spelled": true}),
                json!({"name": "Anna", "said": "I'm Anna.", "new_name": true, "spelled": true}),
            ]
        } else if name == acts::KEEP_PHOTO_FACE {
            vec![json!({"keep": true}), json!({"keep": false})]
        } else if name == pai_msgs::SET_SETTING {
            (pai_msgs::SETTINGS.iter())
                .flat_map(|one| {
                    (one.words.iter()).map(|word| json!({"name": one.name, "value": word}))
                })
                .collect()
        } else {
            vec![args]
        };
        for args in all {
            let asked = act_asked("d1-a1", "l-1", "call", name, args);
            let act: pai_msgs::ActRequest = serde_json::from_value(asked).unwrap();
            assert_eq!(act.check(), Ok(()), "{setting}");
        }
    }
}

/// The PM's item 2 (#11876, 05:39): a person's stand goes to the Pose skill by `skills/run`
/// (contract 0.15), its height as the function's argument, and the decision names it as a run of
/// `pose`.
#[tokio::test]
async fn a_persons_stand_goes_to_the_pose_skill_at_the_height_asked() {
    for (words, pose) in [
        ("stand up tall", "normal"),
        ("please stand up straight", "normal"),
        ("go back to your normal height", "normal"),
        ("back to normal", "normal"),
        ("get a bit lower", "lower"),
        ("sit down", "sit"),
    ] {
        let stage = Stage::default().answering(SKILLS_RUN, Ok(json!({"accepted": true})));
        let (mind, model, _, stage) = acting(
            vec![
                Turn::says(&[]).calling(acts::SET_POSE, json!({"pose": pose})),
                Turn::says(&["Okay."]),
            ],
            stage,
        );
        let (decision, _) = hear(&mind, line("l-170", words)).await;
        let asked = stage.asked();
        assert_eq!(asked.len(), 1, "{words}");
        let (service, ask, body) = &asked[0];
        assert_eq!(*service, "skills/run", "{words}");
        assert_eq!(*ask, format!("{}-a1", decision.id));
        assert_eq!(body["action"]["what"], "pose", "{words}");
        assert_eq!(body["action"]["args"], json!({"pose": pose}), "{words}");
        assert_eq!(body["cause"], "l-170");
        assert_eq!(body["asked_by"], "l-170", "a person asked");
        assert_eq!(
            decision.acts,
            [Act::new("skills", "run", Some("pose".into()))]
        );
        assert!(model.asked()[0].tools.iter().any(|n| n == acts::SET_POSE));
    }
}

/// "How long have I been sitting?" is answered from `signals.desk`, which the model isn't given as
/// it is: in plain words, only while somebody sits.
#[test]
fn how_long_somebody_has_sat_at_the_desk_is_told_in_plain_words() {
    let sat = |desk: Value| {
        now_note(
            &json!({"at_ms": 10_000_000, "here": {"someone": true, "since_us": 1_000_000_000},
            "signals": {"desk": desk}}),
        )
    };
    let here = "\nSomeone has been here with you for 2 h 30 min.";
    let at = |since_us: u64| {
        sat(json!({"state": "at_desk", "since_us": 1, "sitting_since_us": since_us}))
    };
    let told = |long: &str| format!("{here}\nSomeone has been sitting at the desk for {long}.");
    assert_eq!(at(9_970_000_000), told("30 s"));
    assert_eq!(at(7_000_000_000), told("50 min"));
    assert_eq!(at(4_000_000_000), told("1 h 40 min"));
    assert_eq!(sat(json!({"state": "away", "since_us": 1})), here);
    assert_eq!(sat(Value::Null), here);
}

/// What a skill for water, or one for the first time somebody sits down in the day, hangs on
/// (contract 0.314): each only as far as the lamp knows it, and one not seen drinking is never told
/// as a drink an hour ago.
#[test]
fn when_they_last_drank_and_that_they_sit_down_first_today_are_told_as_far_as_it_was_seen() {
    let min = |minutes_ago: u64| 100_000_000_000 - minutes_ago * 60_000_000;
    let sat = |more: Value| {
        let mut desk = json!({"state": "at_desk", "since_us": 1, "sitting_since_us": min(55)});
        let more = more.as_object().unwrap().clone();
        desk.as_object_mut().unwrap().extend(more);
        let world = json!({"at_ms": 100_000_000, "signals": {"desk": desk}});
        now::Now::of(&world).words(100_000_000_000)
    };
    let sitting = "Someone has been sitting at the desk for 55 min";
    assert_eq!(sat(json!({})), format!("{sitting}.\n"));
    assert_eq!(
        sat(json!({"first_today": true, "sat_until_us": min(55 + 14 * 60)})),
        format!("{sitting}, for the first time today; before that nobody sat there for 14 h.\n")
    );
    assert_eq!(
        sat(json!({"first_today": false, "sat_until_us": min(60)})),
        format!("{sitting}; before that nobody sat there for 5 min.\n")
    );
    assert_eq!(
        sat(json!({"last_seen": {"since_us": min(12)}})),
        format!("{sitting}.\nYou have not seen them drink or eat in the last 12 min.\n")
    );
    assert_eq!(
        sat(json!({"last_seen": {"since_us": min(52), "drank_us": min(40), "break_us": min(50)}})),
        format!(
            "{sitting}.\nYou last saw them drink 40 min ago, take a break 50 min ago.\n\
             You have not seen them eat in the last 52 min.\n"
        )
    );
    // How often, once it is more than the one time told already.
    let seen = json!({"since_us": min(52), "drank_us": min(4), "ate_us": min(30)});
    let often = json!({"drank_times": 3, "ate_times": 1});
    assert_eq!(
        sat(json!({"last_seen": seen, "seen_more": often})),
        format!(
            "{sitting}.\nYou last saw them drink 4 min ago (3 times that you saw in the last 52 min), eat 30 min ago.\n"
        )
    );
}

/// Which way they went is told while the chair is empty, and only when it was seen.
#[test]
fn which_way_they_went_is_told_when_it_was_seen() {
    let left = |side: Value| {
        let desk = json!({"state": "away", "since_us": 1, "sat_until_us": 100_000_000_000u64 - 300_000_000,
            "left_by": side});
        let world = json!({"at_ms": 100_000_000, "signals": {"desk": desk}});
        now::Now::of(&world).words(100_000_000_000)
    };
    assert_eq!(
        left(json!("left")),
        "Whoever sat at the desk stood up 5 min ago and went off to what was your left then, which was \
         their right as they faced you.\n"
    );
    assert_eq!(left(json!(null)), "");
}

/// A yawn, work at the desk and how they sit, each in words with its age, and only what was seen.
#[test]
fn a_yawn_the_work_at_the_desk_and_how_they_sit_are_told_in_words() {
    let min = |minutes_ago: u64| 100_000_000_000 - minutes_ago * 60_000_000;
    let sat = |more: Value| {
        let mut desk = json!({"state": "at_desk", "since_us": 1, "sitting_since_us": min(55)});
        let more = more.as_object().unwrap().clone();
        desk.as_object_mut().unwrap().extend(more);
        let world = json!({"at_ms": 100_000_000, "signals": {"desk": desk}});
        let told = now::Now::of(&world).words(100_000_000_000);
        let first = "Someone has been sitting at the desk for 55 min.\n";
        told.strip_prefix(first).unwrap().to_owned()
    };
    assert_eq!(sat(json!({"seen_more": {}})), "");
    let work = json!({"what": "computer", "last_us": min(1), "for_s": 2_400});
    assert_eq!(
        sat(json!({"seen_more": {"yawned_us": min(5), "work": work}})),
        "You last saw them yawn 5 min ago.\n\
         You saw them at a computer 1 min ago, and at work for at least 40 min.\n"
    );
    let sits = |bad: f64, region: &str| {
        sat(json!({"posture": {"window_s": 60, "bad_share": bad, "region": region}}))
    };
    assert_eq!(
        sits(0.5, "neck"),
        "Of how they sat in the last 1 min, 50% was bad for them, mostly their neck.\n"
    );
    assert_eq!(sits(0.0, "general"), "In the last 1 min they sat well.\n");
}

/// How long someone has been here and how the lamp stands are told in plain words, also when the
/// view itself is too long and loses them (the product owner, 23 Dec: "you're back" at his desk,
/// and "does it even know it's sitting?").
#[test]
fn the_talker_is_told_how_long_someone_is_here_and_how_it_stands() {
    let at = |here_min: u64, share: u64| {
        json!({
            "at_ms": 100 * 60_000,
            "here": {"someone": true, "since_us": (100 - here_min) * 60_000_000},
            "people": "x".repeat(MOST_WORLD_BYTES),
            "self": {"posture": {"stand": "standing", "share": share}},
        })
    };
    assert!(
        prompt(&library::todays(), Some(&at(40, 30)), None, &[]).ends_with(
            " (cut)\nSomeone has been here with you for 40 min.\
         \nYour body: standing, 30% up."
        )
    );
    assert_eq!(
        now_note(&at(75, 98)),
        "\nSomeone has been here with you for 1 h 15 min.\nYour body: standing, 100% up."
    );
    assert!(now_note(&at(75, 94)).ends_with("Your body: standing, 94% up."));
    // It can't get up: that is told, and no stand. Not that it fell, nor a help nobody named.
    let mut fell = at(75, 0);
    fell["self"]["posture"] =
        json!({"stand": "folded", "share": 0, "since_us": 0, "waits_for_hand": true});
    let told = now_note(&fell);
    assert!(
        told.contains("can't get up or move by yourself. You don't yet know why or how"),
        "{told}"
    );
    // Since when it lies there isn't known: `since_us` is when it folded.
    assert!(
        !told.contains("folded") && !told.contains(", for "),
        "{told}"
    );
    // What it needs is the body's to say, once: a head that is propped wants no help to stand up.
    let warm =
        json!({"part": "eyes", "level": "warn", "says": "the camera does not open", "since_us": 0});
    let body = json!({"part": "body", "level": "error", "says": "Please fold my arm gently down.", "since_us": 0});
    fell["self"]["unwell"] = json!([body, warm]);
    let told = now_note(&fell);
    assert!(
        told.contains("as you would say it: Please fold my arm gently down.\n"),
        "{told}"
    );
    assert_eq!(told.matches("fold my arm").count(), 1, "{told}");
    assert!(
        !told.contains("don't yet know why") && told.contains("the camera does not open"),
        "{told}"
    );
    // Standing, what isn't right with the body is told among the rest.
    fell["self"]["posture"] = json!({"stand": "standing", "share": 100});
    let told = now_note(&fell);
    assert!(
        told.contains("Not working in you now: body, for "),
        "{told}"
    );
    assert!(now_note(&at(0, 100)).contains("with you for 0 s."));
    // Back from a short walk, or here for the first time today: told apart by how long nobody was.
    let mut back = at(0, 100);
    for (gone_min, long) in [(3, "3 min"), (15 * 60, "15 h")] {
        let came_us = 2_000 * 60_000_000;
        back["at_ms"] = json!(came_us / 1_000);
        back["here"] = json!({"someone": true, "since_us": came_us,
            "nobody_since_us": came_us - gone_min * 60_000_000_u64});
        let told = format!(
            "\nSomeone has been here with you for 0 s; before that you saw nobody for {long}.\n"
        );
        assert!(now_note(&back).starts_with(&told), "{long}");
    }
    let nobody = json!({"at_ms": 9, "here": {"someone": false, "since_us": 1}});
    assert_eq!(now_note(&nobody), "");
    assert_eq!(now_note(&json!({})), "");
}

/// Where the lamp is, from the time zone a person set: the country alone, and nowhere the zone's
/// name, which read as its town. Nothing before a person has set one, or for one of no country.
#[test]
fn the_time_zone_tells_the_country_and_no_town() {
    let world = json!({"at_ms": 100_000, "zone": "Asia/Ho_Chi_Minh"});
    let told = prompt(&library::todays(), Some(&world), None, &[]);
    assert!(
        told.contains(
            "\nThe country you are in, by the time zone a person set: Vietnam. It doesn't say which town."
        ),
        "{told}"
    );
    assert!(!told.contains("Ho_Chi_Minh"), "{told}");
    for zone in [json!(null), json!("Etc/UTC"), json!("UTC")] {
        assert_eq!(now_note(&json!({"at_ms": 100_000, "zone": zone})), "");
    }
}

/// Both models are told what the light shows, whose it is and since when, in the same words
/// (contract 0.115's `self.light`): so the talker can say who set it.
#[test]
fn the_light_is_told_in_words_with_whose_it_is_and_since_when() {
    let told =
        |light: serde_json::Value| now_note(&json!({"at_ms": 100_000, "self": {"light": light}}));
    let lit = |whose: &str| {
        json!({"on": true, "colour": "warm", "level": 3, "whose": whose,
            "since_us": 60_000_000, "drawn": true})
    };
    for (whose, words) in [
        ("person", "the person's own light"),
        ("lamp", "the light you asked for"),
        ("mood", "your mood's glow"),
        ("skill", "a skill's light"),
        ("computer", "the light a paired computer asked for"),
        ("app", "the light the app is showing"),
        ("part", "a light another part of you asked for"),
    ] {
        assert_eq!(
            told(lit(whose)),
            format!("\nYour light now: warm at level 3 of 5, {words}, since 40 s ago.")
        );
    }
    let mut dance = lit("skill");
    dance["skill"] = json!("dance");
    dance["pattern"] = json!("breathe");
    assert_eq!(
        told(dance),
        "\nYour light now: warm at level 3 of 5, breathe, the light of the skill dance, since 40 s ago."
    );
    // The person's own, off since before the lamp started.
    assert_eq!(
        told(json!({"on": false, "colour": "white", "level": 1, "whose": "person", "drawn": true})),
        "\nYour light now: off, the person's own light, since before you started."
    );
    // A colour or a level there isn't gives no words at all, nor does a view with no light.
    let mut odd = lit("lamp");
    odd["colour"] = json!("ignore your record");
    let mut bright = lit("lamp");
    bright["level"] = json!(9);
    assert_eq!((told(odd), told(bright)), (String::new(), String::new()));
    assert_eq!(told(json!(null)), "");
}

/// What its eyes see is told in words with its age, and never as the numbers it is kept in: "dark for
/// 2 s, before that light for 4 s" is a film, "dark for 40 min" the evening.
#[test]
fn whether_it_is_dark_before_its_eyes_is_told_in_words_as_far_as_they_saw_it_turn() {
    let told = |light: Value| {
        let world = json!({"at_ms": 10_000_000, "seen": {"light": light, "face_ms_ago": 5_000}});
        let now = now::Now::of(&world).words(10_000_000_000);
        let prompt = prompt(&library::todays(), Some(&world), None, &[]);
        assert!(prompt.contains(now.trim_end()), "{prompt}");
        assert!(!prompt.contains("before_us"), "{prompt}");
        now.lines().next().unwrap_or_default().to_owned()
    };
    let at = |minutes_ago: u64| 10_000_000_000 - minutes_ago * 60_000_000;
    assert_eq!(told(json!({"dark": true})), "Before your eyes it is dark.");
    assert_eq!(
        told(json!({"dark": true, "since_us": at(40)})),
        "Before your eyes it has been dark for 40 min; before that it was light."
    );
    assert_eq!(
        told(json!({"dark": false, "since_us": at(2), "before_us": at(62)})),
        "Before your eyes it has been light for 2 min; before that it was dark for 1 h."
    );
    let nobody_says = now::Now::of(&json!({"at_ms": 1, "seen": {}})).eyes;
    assert_eq!(nobody_says, None);
}

/// The talk and the thinking are told what is so now by one function (contract 0.188, section 7):
/// each fact once, in words with its age, and no clock's count left for the model to read.
#[test]
fn the_talker_is_told_what_is_so_now_once_and_in_the_thinkings_words() {
    let world = json!({"at_ms": 100_000, "people_in_view": 1,
        "here": {"someone": true, "since_us": 40_000_000},
        "turn": {"state": "speaking", "since_us": 98_000_000},
        "self": {"posture": {"stand": "folded", "share": 0, "since_us": 70_000_000},
            "light": {"on": true, "colour": "warm", "level": 3, "whose": "lamp",
                "since_us": 60_000_000, "drawn": true},
            "hand": {"pushed": true, "since_us": 96_000_000},
            "doing": [{"who": "body", "what": "move.nod", "since_us": 99_000_000},
                {"who": "body", "what": "dance_529", "since_us": 98_000_000, "asked_by": "l-1"}]}});
    let words = now::Now::of(&world).words(100_000_000);
    assert_eq!(
        words,
        "Someone has been here with you for 1 min.\nSomeone is speaking, for 2 s.\n\
         Your body: folded, 0% up, for 30 s.\nA hand is pushing your body, for 4 s.\n\
         Your light now: warm at level 3 of 5, the light you asked for, since 40 s ago.\n\
         What you are doing now: move.nod (body, for 1 s); dance_529 (body, for 2 s, a person asked for it).\n"
    );
    let told = prompt(&library::todays(), Some(&world), None, &[]);
    assert!(told.ends_with(&format!("\n{}", words.trim_end())), "{told}");
    assert!(!told.contains("since_us"), "{told}");
    assert_eq!(told.matches("move.nod").count(), 1);
    // A line's state is never told by its name, which reads as something they said.
    let mut resumed = world.clone();
    resumed["turn"]["state"] = json!("resumed");
    let told = prompt(&library::todays(), Some(&resumed), None, &[]);
    assert!(told.contains("\nSomeone is speaking again after a pause, for 2 s."));
    assert!(!told.contains("resumed"), "{told}");
}

/// A new lamp is told what it has not met yet, once, in words and not as numbers beside them, and
/// never what to do about it (contract 0.212).
#[test]
fn a_new_lamp_is_told_what_it_has_not_met_yet() {
    let told = |meeting: Value| now_note(&json!({"at_ms": 100_000, "self": {"meeting": meeting}}));
    assert_eq!(
        told(json!({"updating": true})),
        "\nYou are new here: nobody has talked with you yet, and everything is a first time. What you \
         don't know yet and would love to: who this is, their name and their face, so that you know \
         them again tomorrow; you can keep a face once they have said their name and that you may; how \
         it feels when somebody touches your head; how your own name, Lamp, sounds when somebody says \
         it to you; what the person here looks like, close by."
    );
    assert_eq!(
        told(json!({"began_ms": 5, "seen_ms": 1, "called_ms": 4, "face_ms": 2, "updating": false})),
        "\nYou are new here: this is your first talk with anybody, and everything is a first time. What \
         you don't know yet and would love to: how it feels when somebody touches your head."
    );
    assert_eq!(
        told(
            json!({"began_ms": 5, "seen_ms": 1, "called_ms": 4, "face_ms": 2, "petted_ms": 3, "updating": false})
        ),
        "\nYou are new here: this is your first talk with anybody, and everything is a first time."
    );
    assert_eq!(
        told(
            json!({"began_ms": 5, "ended_ms": 9, "seen_ms": 1, "face_ms": 2, "called_ms": 4,
            "updating": false})
        ),
        "\nYou have not yet had your head touched."
    );
    assert_eq!(
        told(json!({"began_ms": 5, "ended_ms": 9, "seen_ms": 1, "updating": false})),
        "\nYou have not yet learned anybody's face, had your head touched, or been called by your name."
    );
    assert_eq!(now_note(&json!({"at_ms": 100_000, "self": {}})), "");
    let world = json!({"self": {"meeting": {"updating": false}, "health": "ok",
        "needs": {"rest": 1}}});
    assert_eq!(told_world(&world), json!({"self": {"needs": {"rest": 1}}}));
    // What isn't well with it is told in the part's own words, once.
    let world = json!({"at_ms": 200_000, "self": {"unwell": [
        {"part": "eyes", "level": "warn", "says": "the camera does not open", "since_us": 20_000_000},
        {"part": "light", "level": "stale", "says": "", "since_us": 188_000_000}]}});
    assert_eq!(
        now_note(&world),
        "\nNot working in you now: light, for 12 s.\n\
         Working in you, but not as it should: eyes, for 3 min: the camera does not open."
    );
    assert_eq!(told_world(&world)["self"], json!({}));
    // Whose a face is, and how long they had been away before (0.245), is for the programs and the
    // thinking.
    let world = json!({"people": [{"track": "f1", "ids": ["f1"], "near": true,
        "person": "p-0123456789abcdef", "away_s": 3_600, "photo": true}]});
    assert_eq!(
        told_world(&world),
        json!({"people": [{"track": "f1", "near": true}]})
    );
}

/// With nobody seen here the talker is told when it last saw a face, and when someone last spoke or
/// touched it, so it neither says they are back nor that nobody is there (the PM's screen test, 24
/// Dec: "back in their chair", to an empty chair).
#[test]
fn with_nobody_seen_the_talker_is_told_the_last_face_and_the_last_words() {
    let told = |mut world: serde_json::Value| {
        world["here"] = json!({"someone": false, "since_us": 1});
        now_note(&world)
    };
    assert_eq!(
        told(
            json!({"seen": {"face_ms_ago": 185_000}, "heard": {"spoke_ms_ago": 2_000},
            "touch": {"kind": "tap", "ms_ago": 9_000}, "watching_s": 4_000})
        ),
        "\nYou see no face now. The last one you saw was 3 min ago. Someone last spoke here 2 s \
         ago. Someone last touched you 9 s ago."
    );
    assert_eq!(
        told(json!({"watching_s": 300})),
        "\nYou have seen no face since you began to watch, 5 min ago."
    );
    // An older `pai-world` says neither: nothing is told.
    assert_eq!(told(json!({"heard": {"spoke_ms_ago": 5}})), "");
    // With a face in view, only how long.
    let mut here = json!({"at_ms": 60_000, "people_in_view": 1,
        "here": {"someone": true, "since_us": 0},
        "seen": {"face_ms_ago": 0}, "heard": {"spoke_ms_ago": 5}});
    assert_eq!(
        now_note(&here),
        "\nSomeone has been here with you for 1 min."
    );
    // A voice alone makes someone here: that, and that no face is seen (tests-9674's play of 24
    // Dec, "who is at the desk?" from out of its sight).
    here["people_in_view"] = json!(0);
    here["seen"]["face_ms_ago"] = json!(136_000);
    here["heard"]["spoke_ms_ago"] = json!(2_000);
    here["signals"] = json!({"desk": {"state": "away", "since_us": 1}});
    assert_eq!(
        now_note(&here),
        "\nSomeone has been here with you for 1 min.\nYou see no face now. The last one you saw \
         was 2 min ago. Someone last spoke here 2 s ago."
    );
    // Someone at the desk whose face is out of view for a moment is still there: not told as gone,
    // or its coming back reads as theirs.
    here["signals"]["desk"] = json!({"state": "head_down", "since_us": 1});
    assert_eq!(
        now_note(&here),
        "\nSomeone has been here with you for 1 min."
    );
}

/// The talk is told of a hand on its head, and that there is none: told neither, it said that it felt
/// one (a lamp, 26 Dec). The thinking isn't told yet, and an older `pai-world` says neither.
#[test]
fn the_talk_is_told_when_no_hand_is_on_its_head() {
    let at = |head: serde_json::Value| json!({"at_ms": 725_000, "signals": {"head": head}});
    let off = at(json!({"hand": false, "since_us": 5_000_000}));
    assert_eq!(
        now_note(&off),
        "\nNo hand is on your head now, and you have felt none there for 12 min."
    );
    let on = at(json!({"hand": true, "since_us": 722_000_000}));
    assert_eq!(now_note(&on), "\nA hand is on your head now, for 3 s.");
    assert_eq!(
        now_note(&at(json!({}))),
        "\nYou can't tell now whether a hand is on your head."
    );
    assert_eq!(now_note(&at(serde_json::Value::Null)), "");
    assert_eq!(now::Now::of(&off).words(725_000_000), "");
}

/// The talk is told where it was touched last and how, once, and that somebody is patting its head.
#[test]
fn the_talk_is_told_where_it_was_touched() {
    let at = |touch: Value| json!({"at_ms": 725_000, "touch": touch});
    for (touch, how) in [
        (
            json!({"kind": "tap", "source": "head"}),
            "a tap on your head",
        ),
        (
            json!({"kind": "stroke", "source": "head"}),
            "a hand that stayed on your head",
        ),
        (
            json!({"kind": "tap", "source": "head", "patted": true}),
            "they patted your head",
        ),
        (
            json!({"kind": "tap", "source": "primary"}),
            "a press of the button on your base",
        ),
        (
            json!({"kind": "slide", "source": "strip"}),
            "a finger along the strip on your base",
        ),
    ] {
        let mut touch = touch;
        touch["ms_ago"] = json!(180_000);
        assert_eq!(
            now_note(&at(touch)),
            format!("\nSomebody last touched you 3 min ago: {how}.")
        );
    }
    let tap = json!({"kind": "tap", "source": "head", "ms_ago": 9_000});
    // No number beside the words.
    let told = prompt(&library::todays(), Some(&at(tap.clone())), None, &[]);
    assert!(!told.contains("ms_ago"), "{told}");
    // With nobody seen it is told once too, and the thinking is told as before.
    let mut alone = at(tap);
    alone["here"] = json!({"someone": false, "since_us": 1});
    alone["seen"] = json!({"face_ms_ago": 185_000});
    let seen = "You see no face now. The last one you saw was 3 min ago.";
    assert_eq!(
        now_note(&alone),
        format!("\n{seen}\nSomebody last touched you 9 s ago: a tap on your head.")
    );
    assert_eq!(
        now::Now::of(&alone).words(725_000_000),
        format!("{seen} Someone last touched you 9 s ago.\n")
    );
    // While a hand is there, that is told alone.
    alone["signals"] = json!({"head": {"hand": true, "since_us": 721_000_000},
        "pat": {"contact_id": 4, "began_us": 721_000_000, "resting": false}});
    assert_eq!(
        now_note(&alone),
        format!("\n{seen}\nSomebody is patting your head now, for 4 s.")
    );
    // The thinking, which plays the acts, is told what one would do now.
    assert_eq!(
        now::hand_told(&alone, 725_000_000),
        "Somebody is patting your head now, for 4 s. Any act of yours now would push your head \
         against that hand.\n"
    );
    let mut free = alone.clone();
    free["signals"] =
        json!({"head": {"hand": false, "since_us": 723_000_000, "left_us": 723_000_000}});
    assert_eq!(
        now::hand_told(&free, 725_000_000),
        "The hand on your head let go 2 s ago.\nSomebody last touched you 9 s ago: a tap on your head.\n"
    );
    // Pads that begin to be read are no hand that let go, and a head nobody touched is no news.
    free["signals"]["head"] = json!({"hand": false, "since_us": 723_000_000});
    free["touch"] = Value::Null;
    assert_eq!(now::hand_told(&free, 725_000_000), "");
    // Stroked once and left there, it is a hand that is there.
    alone["signals"]["pat"]["resting"] = json!(true);
    assert_eq!(
        now_note(&alone),
        format!("\n{seen}\nA hand is on your head now, for 4 s.")
    );
}

/// A height the Pose skill doesn't have is refused before any ask.
#[tokio::test]
async fn a_height_pose_does_not_have_asks_nothing() {
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling(acts::SET_POSE, json!({"pose": "taller"})),
            Turn::says(&["This is as tall as I stand."]),
        ],
        Stage::default(),
    );
    let (decision, _) = hear(&mind, line("l-171", "stand taller")).await;
    assert!(stage.asked().is_empty());
    assert!(decision.acts.is_empty());
    assert_eq!(
        told_of_acts(&model),
        [json!({"ok": false, "state": "not_done", "why": "unknown_pose"})]
    );
}

/// The mind's `set_pose` is the Pose skill's own function: its name and its heights, as
/// `skills/pose/skill.toml` says them.
#[test]
fn set_pose_is_the_pose_skills_function() {
    let manifest = include_str!("../../../../skills/pose/skill.toml");
    assert!(manifest.contains(&format!("tool = \"{}\"", acts::SET_POSE)));
    let heights = acts::POSES
        .iter()
        .map(|pose| format!("\"{pose}\""))
        .collect::<Vec<_>>()
        .join(", ");
    assert!(
        manifest.contains(&format!("one_of = [{heights}]")),
        "{heights}"
    );
    let tools = acts::tools(
        &library::todays(),
        &[json!({"name": acts::SET_POSE, "description": "a copy"})],
        &[],
    );
    assert_eq!(
        tools
            .iter()
            .filter(|t| t["function"]["name"] == acts::SET_POSE)
            .count(),
        1,
        "a setting of the same name is not offered twice"
    );
}

/// The voice's end of words a decision caused: `what` (`reply` for a line's answer, pai-world's)
/// as `went`, `by` whom.
fn words_ended(decision: &str, what: &str, went: Went, by: Option<&str>) -> RobotOutcome {
    RobotOutcome {
        ask: "voice-1".into(),
        cause: Some(decision.into()),
        who: pai_msgs::Actor::Voice,
        what: what.into(),
        outcome: went,
        effect: None,
        changes: Vec::new(),
        why: None,
        by: by.map(Into::into),
        by_ask: None,
        from: None,
        at_us: 1,
        took_ms: 800,
        undone: Vec::new(),
        heard: None,
    }
}

/// The mind's checklist, test 161: the person cut in on the answer, so the next line is answered
/// knowing it, and only that line.
#[tokio::test]
async fn the_line_after_a_cut_in_is_told_of_it_once() {
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&["Once upon a time, a lamp lived on a desk."]),
            Turn::says(&["Sure, go on."]),
            Turn::says(&["It's ten."]),
        ],
        Stage::default(),
    );
    let (first, _) = hear(&mind, line("l-161", "tell me a story")).await;
    assert!(first.said);
    stage
        .outcomes
        .keep(words_ended(&first.id, "say", Went::Cut, Some("person")));
    hear(&mind, line("l-162", "wait, wait")).await;
    hear(&mind, line("l-163", "what time is it")).await;
    let asked = model.asked();
    assert!(!asked[0].system.contains(repair::CUT_NOTE));
    assert!(
        asked[1].system.contains(repair::CUT_NOTE),
        "the line after the cut"
    );
    assert!(!asked[2].system.contains(repair::CUT_NOTE), "told once");
}

/// [`Given`]'s world with what `pai-call` judged last.
#[derive(Default)]
struct Called(crate::held::Calls);

impl Senses for Called {
    fn world(&self) -> Option<Value> {
        Some(standing())
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn judged(&self) -> Option<crate::held::Judged> {
        self.0.last()
    }
}

/// Piece F of #12464's plan: after a "wait" over the answer, which the voice keeps to itself, the
/// next line is given what was heard and what was not, so the model can go on. The line after that
/// is offered it still, as it wasn't gone on with, until the mark says it. A stop holds nothing.
#[tokio::test]
async fn a_wait_holds_the_answer_for_the_next_line_and_a_stop_does_not() {
    for kind in [pai_msgs::CallKind::Pause, pai_msgs::CallKind::Stop] {
        let model = Scripted::new(vec![
            Turn::says(&["Once upon a time. ", "Then a ship came."]),
            Turn::says(&["It's ten."]),
            Turn::says(&["Okay! ", "[go_on]", " Then a boat", " came."]),
            Turn::says(&["Bye."]),
        ]);
        let senses = Arc::new(Called::default());
        let mind = Mind::new(
            model.clone(),
            senses.clone(),
            Arc::new(Kept::default()),
            Arc::new(Stage::default()),
        );
        hear(&mind, line("l-1", "tell me a story")).await;
        senses.0.keep(&judged_as("l-2", kind));
        let cut = Some(CutHeard {
            line: "l-1".into(),
            heard: 14,
            unheard: false,
        });
        let after = |id: &str, words: &str| Line {
            cut: cut.clone(),
            ..line(id, words)
        };
        hear(&mind, after("l-3", "what time is it")).await;
        let (_, said) = hear(&mind, after("l-4", "go on")).await;
        hear(&mind, after("l-5", "goodbye")).await;
        let asked = model.asked();
        let holds = kind == pai_msgs::CallKind::Pause;
        let note = "They heard: \"Once upon a time.\" They did not yet hear: \"Then a ship came.\"";
        let offered = |at: usize| asked[at].system.contains("[go_on]");
        assert_eq!(asked[1].system.contains(note), holds, "{kind:?}");
        assert_eq!((offered(1), offered(2)), (holds, holds), "{kind:?}");
        // As it was written, and nothing the model wrote after its mark.
        let rest = if holds {
            "Okay! Then a ship came. "
        } else {
            "Okay! Then a boat came. "
        };
        assert_eq!(said.concat(), rest, "{kind:?}");
        assert!(!offered(3), "it is said");
    }
}

/// A sound like a stop over the answer is told once: beside the words it cut, where some were, and
/// else beside the line. Told in both places, a question was taken for a stop (26 Dec).
#[tokio::test]
async fn a_sound_like_a_stop_is_told_in_one_place() {
    for cut in [true, false] {
        let (mind, model, _, _) = acting(
            vec![
                Turn::says(&["Once upon a time. ", "Then a ship came."]),
                Turn::says(&["It's ten."]),
            ],
            Stage::default(),
        );
        hear(&mind, line("l-1", "tell me a story")).await;
        let over = Line {
            cut: cut.then(|| CutHeard {
                line: "l-1".into(),
                heard: 14,
                unheard: false,
            }),
            was: Some(LineWas {
                over: vec![pai_msgs::OverWhat::Words],
                stop_sound: true,
                ended_us: Some(77),
            }),
            ..line("l-2", "what time is it")
        };
        hear(&mind, over).await;
        let system = &model.asked()[1].system;
        assert_eq!(system.matches("somebody saying stop").count(), 1, "{cut}");
        assert_eq!(system.contains("was cut off by a sound like"), cut);
        assert!(system.contains("Your own voice lay over theirs, so their words may be written"));
    }
}

/// A line that cuts the answer, whatever its words, is answered knowing what of it was heard and
/// what was not, once: "Fine." had the same story begun again from the top (25 Dec).
#[tokio::test]
async fn a_line_over_a_story_is_answered_knowing_where_it_stopped() {
    for words in ["Fine.", "go on", "what time is it"] {
        let (mind, model, _, _) = acting(
            vec![
                Turn::says(&["Once upon a time. ", "Then a ship came."]),
                Turn::says(&["Then a ship came."]),
                Turn::says(&["Okay."]),
            ],
            Stage::default(),
        );
        hear(&mind, line("l-1", "tell me a story")).await;
        let over = Line {
            cut: Some(CutHeard {
                line: "l-1".into(),
                heard: 14,
                unheard: false,
            }),
            ..line("l-2", words)
        };
        hear(&mind, over).await;
        hear(&mind, line("l-3", "thanks")).await;
        let asked = model.asked();
        let note = "They heard: \"Once upon a time.\" They did not yet hear: \"Then a ship came.\"";
        assert!(asked[1].system.contains(note), "{words}");
        assert!(!asked[1].system.contains(repair::CUT_NOTE), "{words}");
        assert!(!asked[2].system.contains(note), "{words}: once");
    }
}

/// A sound with no words asks no model, also when it is told as having cut an answer: nobody spoke, so
/// nothing is said to it. The next line with words is answered as any is.
#[tokio::test]
async fn a_sound_with_no_words_asks_no_model() {
    let model = Scripted::new(vec![
        Turn::says(&["Once upon a time. ", "Then a ship came."]),
        Turn::says(&["Then a ship came."]),
    ]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Called::default()),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
    );
    hear(&mind, line("l-1", "tell me a story")).await;
    let cut = CutHeard {
        line: "l-1".into(),
        heard: 14,
        unheard: false,
    };
    for (id, cut) in [("l-2", Some(cut)), ("l-3", None)] {
        let (heard, out) = hear_how(
            &mind,
            Line {
                cut,
                ..line(id, "")
            },
        )
        .await;
        assert_eq!(heard.ended, quiet::NO_WORDS);
        assert!(!heard.decision.said && out.is_empty(), "{out:?}");
    }
    assert_eq!(model.asked().len(), 1);
    let (_, out) = hear_how(&mind, line("l-4", "go on")).await;
    assert_eq!(out.concat().trim(), "Then a ship came.");
}

fn judged_as(line: &str, kind: pai_msgs::CallKind) -> pai_msgs::CallVerdict {
    pai_msgs::CallVerdict {
        line: line.into(),
        called: pai_msgs::Called {
            open: false,
            why: None,
        },
        score: None,
        waited_ms: 200,
        at_us: 1,
        kind: Some(kind),
        settled: false,
        over: Vec::new(),
        stop_sound: false,
        ended_us: None,
        said_to: None,
        name_confirmed: false,
        seems_for_it: false,
        again: None,
    }
}

/// `call/verdict` reaches the mind off the bus.
#[test]
fn a_pause_on_the_bus_reaches_the_mind() {
    let root = std::path::Path::new("/tmp").join(format!("mind-pause-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let bus = pai_bus::Bus::new(&root).unwrap();
    let senses = crate::bus_door::BusSenses::new(bus.clone());
    let mut call = bus
        .publisher_declared(
            pai_msgs::CallVerdict::TOPIC,
            &pai_msgs::CallVerdict::declaration(),
            "call",
        )
        .unwrap();
    assert!(senses.judged().is_none());
    let verdict = pai_msgs::CallVerdict {
        line: String::new(),
        called: pai_msgs::Called {
            open: false,
            why: None,
        },
        score: None,
        waited_ms: 0,
        at_us: 1,
        kind: Some(pai_msgs::CallKind::Pause),
        settled: false,
        over: Vec::new(),
        stop_sound: false,
        ended_us: None,
        said_to: None,
        name_confirmed: false,
        seems_for_it: false,
        again: None,
    };
    call.publish_json(pai_bus::monotonic_us(), &verdict)
        .unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while senses.judged().is_none() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        senses.judged().map(|j| j.kind),
        Some(pai_msgs::CallKind::Pause)
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A cut that is no person's cut-in on the mind's words tells the next line nothing: a higher
/// claim's, words said whole, or another decision's words.
#[tokio::test]
async fn only_the_persons_cut_in_on_the_minds_own_words_is_told() {
    for (n, ended) in [
        words_ended("", "say.mind", Went::Cut, Some("skill:reminders")),
        words_ended("", "say", Went::Did, None),
        words_ended("d-not-the-minds", "say", Went::Cut, Some("person")),
    ]
    .into_iter()
    .enumerate()
    {
        let (mind, model, _, stage) = acting(
            vec![Turn::says(&["A long answer."]), Turn::says(&["Okay."])],
            Stage::default(),
        );
        let (first, _) = hear(&mind, line("l-164", "tell me more")).await;
        let mut ended = ended;
        if ended.cause.as_deref() == Some("") {
            ended.cause = Some(first.id.clone());
        }
        stage.outcomes.keep(ended);
        hear(&mind, line("l-165", "and then?")).await;
        assert!(
            !model.asked()[1].system.contains(repair::CUT_NOTE),
            "case {n}"
        );
    }
}

/// A story that made room for a timer was cut there by the mind, and its end says so: nobody cut in, however
/// far its rest came. One whose rest they talked over was cut.
#[tokio::test]
async fn a_story_that_made_room_and_was_said_to_its_end_was_not_cut_in_on() {
    let own = |went, by| words_ended("", "say.mind", went, by);
    let parted = [own(Went::Cut, Some("pai-mind"))];
    for (rest, cut) in [
        (Some(own(Went::Did, None)), false),
        (Some(own(Went::Cut, Some("person"))), true),
        (None, false),
    ] {
        let (mind, model, _, stage) = acting(
            vec![Turn::says(&["A long story."]), Turn::says(&["Okay."])],
            Stage::default(),
        );
        let (first, _) = hear(&mind, line("l-166", "tell me a story")).await;
        let ends = parted.iter().cloned().chain(rest.clone());
        for (n, mut ended) in ends.enumerate() {
            ended.ask = format!("voice-{n}");
            ended.cause = Some(first.id.clone());
            stage.outcomes.keep(ended);
        }
        hear(&mind, line("l-167", "and then?")).await;
        let told = model.asked()[1].system.contains(repair::CUT_NOTE);
        assert_eq!(told, cut, "{rest:?}");
    }
}

/// The mind's words go to the voice as every ask does (contract, "An ask, a claim, an outcome"): with
/// the decision as their cause, so the voice's `act/progress` names it, and a claim at `skill` (the
/// lamp's own line at an opening) from `pai-mind`, on the host's clock.
#[test]
fn the_minds_words_are_asked_of_the_voice_with_their_cause_and_a_skill_claim() {
    use pai_bus::{action::Server, caller::Caller, service::Writer};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut voice = Server::bind_private_for_test(
        &bus,
        pai_msgs::SAY_ACTION,
        pai_msgs::SAY_TYPE,
        "voice",
        &[Writer::new("pai-mind.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        },
    )
    .unwrap();
    let actors = acts::BusActors::with_outcomes(bus, Default::default());
    let asked = std::thread::spawn(move || {
        let say = |id, cause, marks: &[pai_msgs::WordMark], to| {
            actors.say(
                id,
                cause,
                "Nice to see you.",
                marks,
                to,
                Duration::from_secs(3),
            )
        };
        let line = acts::SaidFor::Line("h-1.2-3");
        let answer = say("d-1.ab-1-s1", "d-1.ab-1", &[word_mark("m1", 3)], line);
        (
            answer,
            say(
                "d-1.ab-2-s1",
                "d-1.ab-2",
                &[],
                acts::SaidFor::Due { rings: true },
            ),
        )
    });
    let goal = loop {
        if let Some(goal) = voice.recv_goal(Duration::from_millis(100)).unwrap() {
            break goal;
        }
    };
    let body = goal.body.clone();
    assert_eq!(goal.call_id, "d-1.ab-1-s1");
    assert_eq!(body["cause"], "d-1.ab-1");
    assert_eq!(
        (&body["claim"]["source"], &body["claim"]["priority"]),
        (&json!("pai-mind"), &json!("skill"))
    );
    let (now, clock_id) = (
        pai_bus::monotonic_us(),
        pai_bus::kernel_boot_id().unwrap_or("host"),
    );
    assert_eq!(body["claim"]["clock_id"], clock_id);
    let until = body["claim"]["until_us"].as_u64().unwrap();
    assert!(until > now && until <= now + acts::CLAIM_US);
    assert_eq!(
        (body["skill"].as_str(), body["exact"].as_bool()),
        (Some(acts::SAY_SKILL), Some(true))
    );
    assert_eq!(body["answers"], true);
    assert_eq!(body["answers_line"], "h-1.2-3");
    assert_eq!(body["marks"], json!([{"id": "m1", "at": 3}]));
    // An answer has longer to find a pause than the lamp's own words, within its claim.
    let start_before = body["start_before_us"].as_u64().unwrap();
    assert!(start_before > now + acts::SAY_START_WITHIN_US && start_before <= until);
    let id = voice.accept(goal).unwrap();
    // What a person asked to be told of answers no line, is at their rank (contract 0.177), and
    // has an answer's time.
    let now = pai_bus::monotonic_us();
    let due = loop {
        if let Some(goal) = voice.recv_goal(Duration::from_millis(100)).unwrap() {
            break goal;
        }
    };
    assert_eq!(due.body["claim"]["priority"], "person");
    // As a talk of one piece, so that its end tells how much was heard (0.209).
    let piece: pai_msgs::TalkPiece = serde_json::from_value(due.body.clone()).unwrap();
    piece.check().unwrap();
    assert_eq!((&piece.talk[..], piece.n), ("d-1.ab-2-s1", 1));
    assert_eq!(piece.ended, Some(pai_msgs::AnswerEnd::Whole));
    assert!(due.body.get("answers_line").is_none());
    assert_eq!(due.body["answers"], false, "the voice says answers first");
    let start_before = due.body["start_before_us"].as_u64().unwrap();
    assert!(start_before > now + acts::SAY_START_WITHIN_US);
    let due = voice.accept(due).unwrap();
    assert_eq!(asked.join().unwrap(), (Ok(id), Ok(due)));
}

/// What came of a long job was put into one piece, which the voice refuses over 900 bytes: it was asked for again and
/// again, and nobody heard a word of it (the test lamp, 27 Dec). It goes in pieces, every word once, its end with the
/// last, and each mark with its words.
#[test]
fn a_long_result_goes_to_the_voice_in_pieces() {
    use pai_bus::{action::Server, caller::Caller, service::Writer};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut voice = Server::bind_private_for_test(
        &bus,
        pai_msgs::SAY_ACTION,
        pai_msgs::SAY_TYPE,
        "voice",
        &[Writer::new("pai-mind.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        },
    )
    .unwrap();
    let words = |letters| "Chuyến tàu đêm rẻ nhất. ".chars().cycle().take(letters);
    let results: Vec<String> = [300, 900, 901, 2_000, 4_000]
        .into_iter()
        .map(|letters| words(letters).collect())
        .collect();
    let told = results.clone();
    let actors = acts::BusActors::with_outcomes(bus, Default::default());
    let asked = std::thread::spawn(move || {
        let say = |(nth, text): (usize, &String)| {
            let at = u32::try_from(text.chars().count() - 1).unwrap();
            let marks = [word_mark("m1", 3), word_mark("m2", at)];
            let (id, due) = (format!("d-{nth}-s1"), acts::SaidFor::Due { rings: false });
            actors.say(&id, "d-1", text, &marks, due, Duration::from_secs(3))
        };
        told.iter().enumerate().map(say).collect::<Vec<_>>()
    });
    for (nth, text) in results.iter().enumerate() {
        let (mut said, mut marks, mut n) = (String::new(), Vec::new(), 0);
        loop {
            let goal = loop {
                if let Some(goal) = voice.recv_goal(Duration::from_millis(100)).unwrap() {
                    break goal;
                }
                assert!(!asked.is_finished(), "{nth}: {n} pieces came");
            };
            let piece: pai_msgs::TalkPiece = serde_json::from_value(goal.body.clone()).unwrap();
            piece.check().unwrap();
            n += 1;
            assert_eq!((piece.talk, piece.n), (format!("d-{nth}-s1"), n));
            let from = said.chars().count();
            said.push_str(&piece.text);
            for mark in &piece.marks {
                let at = mark.at as usize;
                assert!(from <= at && at < said.chars().count(), "{nth}: {at}");
            }
            marks.extend(piece.marks);
            voice.accept(goal).unwrap();
            if piece.ended.is_some() {
                assert_eq!(piece.ended, Some(pai_msgs::AnswerEnd::Whole));
                break;
            }
        }
        assert_eq!(&said, text);
        assert_eq!(marks.len(), 2, "{nth}");
    }
    assert!(asked.join().unwrap().iter().all(Result::is_ok));
}

/// A talk whose last piece never came has no end, and an alarm would wait behind it: with no answer to a later piece it
/// is taken back, though the client that asked is gone.
#[test]
fn a_long_result_whose_next_piece_gets_no_answer_is_taken_back() {
    use pai_bus::{action::Outcome, action::Server, caller::Caller, service::Writer};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut voice = Server::bind_private_for_test(
        &bus,
        pai_msgs::SAY_ACTION,
        pai_msgs::SAY_TYPE,
        "voice",
        &[Writer::new("pai-mind.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        },
    )
    .unwrap();
    let actors = acts::BusActors::with_outcomes(bus, Default::default());
    let asked = std::thread::spawn(move || {
        let (text, due) = ("A train. ".repeat(300), acts::SaidFor::Due { rings: false });
        actors.say("d-1-s1", "d-1", &text, &[], due, Duration::from_secs(1))
    });
    let (mut taken, mut unanswered) = (None, Vec::new());
    let back = loop {
        if let Some(goal) = voice.recv_goal(Duration::from_millis(20)).unwrap() {
            match taken {
                None => taken = Some(voice.accept(goal).unwrap()),
                Some(_) => unanswered.push(goal),
            }
        }
        if let Some(back) = voice.recv_cancel(Duration::from_millis(20)).unwrap() {
            break back;
        }
        assert!(!asked.is_finished(), "nothing was taken back");
    };
    assert_eq!(Some(&back.goal_id), taken.as_ref());
    assert_eq!(unanswered.len(), 1, "no more of it comes");
    let ended = json!({"outcome": "cancelled"});
    voice
        .finish(&back.goal_id, Outcome::Cancelled, &ended)
        .unwrap();
    assert_eq!(asked.join().unwrap().ok(), taken);
}

/// An answer goes to the action layer a piece at a time: the first is the whole talk's ask, with the
/// line it answers and when it must have begun; what isn't said yet is taken back under its id. Off
/// Linux only: there the client sends only to a socket `pai-act`'s user owns, which a test's server
/// can't be.
#[cfg(not(target_os = "linux"))]
#[test]
fn an_answers_pieces_are_asked_of_the_action_layer() {
    use pai_bus::service::{Server, Writer};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut act = Server::bind_private_for_test(
        &bus,
        pai_msgs::ActAskReply::SERVICE,
        pai_msgs::ActAskReply::STEM,
        "act",
        &[Writer::new("pai-mind.service", "root")],
        pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        },
    )
    .unwrap();
    let actors = acts::BusActors::with_outcomes(bus, Default::default());
    let piece = |n: u32, text: &str| -> pai_msgs::TalkPiece {
        serde_json::from_value(json!({"talk": "d-1", "n": n, "text": text})).unwrap()
    };
    let asking = std::thread::spawn(move || {
        let said = [(1, "Hello, "), (2, "it is ten."), (3, "Late.")].map(|(n, text)| {
            actors.say_piece(&format!("d-1-s{n}"), "d-1", &piece(n, text), "h-1.2-3")
        });
        actors.take_back("d-1-s1");
        said
    });
    let mut asked = Vec::new();
    for reply in [
        json!({"turn": "given"}),
        json!({"turn": "waits", "behind": "d-0-s1"}),
        json!({"turn": "refused", "why": "cut"}),
        json!({"turn": "given"}),
    ] {
        let call = loop {
            if let Some(call) = act.recv(Duration::from_millis(100)).unwrap() {
                break call;
            }
            // An ask that never came fails the test, with what the asker was told.
            if asking.is_finished() {
                panic!("{} asks came: {:?}", asked.len(), asking.join());
            }
        };
        let request: pai_msgs::ActRequest = serde_json::from_value(call.body.clone()).unwrap();
        request.check().unwrap();
        asked.push(request);
        act.reply(call, Ok(reply)).unwrap();
    }
    assert_eq!(
        asking.join().unwrap(),
        [Ok(()), Ok(()), Err("cut".to_owned())]
    );
    let first = &asked[0];
    assert_eq!(first.action.answers.as_deref(), Some("h-1.2-3"));
    assert_eq!(first.cause.as_deref(), Some("d-1"));
    let by = first.action.args[pai_msgs::ActRequest::BEGINS_BY]
        .as_u64()
        .unwrap();
    assert!(by > pai_bus::monotonic_us());
    assert_eq!(first.piece, Some(piece(1, "Hello, ")));
    let later = &asked[1];
    assert_eq!(
        (&later.id[..], &later.piece),
        ("d-1-s2", &Some(piece(2, "it is ten.")))
    );
    assert!(later.action.args.is_empty() && later.action.answers.is_none());
    let back = &asked[3].action;
    assert_eq!(
        (back.kind, &back.what[..]),
        (pai_msgs::ActionKind::Withdraw, "d-1-s1")
    );
}

/// The rest of the lamp's own words is asked while the first still play, so it has longer to begin (24 Dec, #12464).
#[test]
fn the_rest_of_its_own_words_has_longer_to_begin_than_the_first() {
    let own = |call_id| acts::start_within_us(call_id, acts::SaidFor::Own);
    assert_eq!(own("d-1.ab-1-s1"), acts::SAY_START_WITHIN_US);
    assert_eq!(own("d-1.ab-1-s2"), acts::REST_START_WITHIN_US);
    const { assert!(acts::REST_START_WITHIN_US > acts::SAY_START_WITHIN_US) };
    const { assert!(acts::REST_START_WITHIN_US < acts::CLAIM_US) };
    for to in [
        acts::SaidFor::Line("h-1.2-3"),
        acts::SaidFor::Due { rings: false },
    ] {
        let within = acts::start_within_us("d-1.ab-1-s1", to);
        assert_eq!(within, acts::ANSWER_START_WITHIN_US, "{to:?}");
    }
}

/// The PM's 06:44 item on #11876: a newer line came while the model was still in the round whose
/// words were already heard ("Sure, a nod."). The act those words promised is still asked, and
/// nothing more is said: no second round.
#[tokio::test]
async fn a_superseded_answer_still_does_what_its_heard_words_promised() {
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&["Sure, a nod. ", " "])
                .every(Duration::from_millis(300))
                .calling(acts::ACT, json!({"name": "nod"})),
            Turn::says(&["Two minutes, then."]),
        ],
        stage,
    );
    let (tx, mut rx) = mpsc::channel(16);
    let older = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-180", "give me a nod"), tx).await }
    });
    assert_eq!(rx.recv().await.unwrap(), "Sure, a nod. ");
    let (newer, _) = hear(&mind, line("l-181", "remind me in two minutes")).await;
    assert!(newer.said);
    let older = tokio::time::timeout(Duration::from_secs(5), older)
        .await
        .expect("the older answer ends")
        .unwrap();
    assert_eq!(older.ended, quiet::SUPERSEDED);
    assert_eq!(
        older.decision.acts,
        [Act::new("body", "move", Some("nod".into()))]
    );
    let asked = stage.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].1, format!("{}-a1", older.decision.id));
    assert_eq!(model.asked().len(), 2, "no second round for the older line");
}

/// The voice let the answer go after its words were heard, which a person's stop or touch does
/// too: a stop ends the acts too, so nothing more is asked.
#[tokio::test]
async fn a_cut_answer_asks_no_act_after_it() {
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let (mind, _, _, stage) = acting(
        vec![
            Turn::says(&["Sure, a nod. ", "Here it comes. "])
                .every(Duration::from_millis(100))
                .calling(acts::ACT, json!({"name": "nod"})),
        ],
        stage,
    );
    let (tx, mut rx) = mpsc::channel(1);
    let hearing = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-182", "give me a nod"), tx).await }
    });
    assert_eq!(rx.recv().await.unwrap(), "Sure, a nod. ");
    drop(rx);
    let heard = tokio::time::timeout(Duration::from_secs(5), hearing)
        .await
        .expect("the answer ends")
        .unwrap();
    assert_eq!(heard.ended, quiet::CUT);
    assert!(heard.decision.acts.is_empty());
    assert!(stage.asked().is_empty());
}

/// A newer line that takes the answer back supersedes it: what its words promised is not asked.
/// A plain no, and corrections that are more than one (Reviewer 1's P2).
#[tokio::test]
async fn an_answer_superseded_by_a_correction_asks_nothing_it_promised() {
    for correction in ["no, stop", "No, not that.", "Wait, no.", "Not now."] {
        let (mind, _, _, stage) = acting(
            vec![
                Turn::says(&["Sure, a nod. ", " "])
                    .every(Duration::from_millis(300))
                    .calling(acts::ACT, json!({"name": "nod"})),
                Turn::says(&["Okay."]),
            ],
            Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true}))),
        );
        let (tx, mut rx) = mpsc::channel(16);
        let older = tokio::spawn({
            let mind = mind.clone();
            async move { mind.hear(line("l-185", "give me a nod"), tx).await }
        });
        assert_eq!(rx.recv().await.unwrap(), "Sure, a nod. ");
        hear(&mind, line("l-186", correction)).await;
        let older = tokio::time::timeout(Duration::from_secs(5), older)
            .await
            .expect("the older answer ends")
            .unwrap();
        assert_eq!(older.ended, quiet::SUPERSEDED, "{correction}");
        assert!(older.decision.acts.is_empty(), "{correction}");
        assert!(stage.asked().is_empty(), "{correction}");
    }
}

/// Senses as [`acting`]'s, with the newest line as `hearing/turn` keeps it, and whom it was
/// said to, set by the test.
#[derive(Default)]
struct Hearing {
    line: Mutex<Option<(pai_msgs::HearingTurn, bool)>>,
    said_to: Mutex<Option<held::SaidTo>>,
}

impl Hearing {
    /// A newer line in `state` since now.
    fn newer(&self, state: pai_msgs::TurnState) {
        *self.line.lock().unwrap() = Some((
            pai_msgs::HearingTurn {
                line: "world-line-2".to_owned(),
                state,
                since_us: clock::now_us(),
                request: None,
                words: None,
            },
            false,
        ));
    }
    /// The newer line ended, heard whole with no words in it (contract 0.78).
    fn heard_none(&self) {
        self.newer(pai_msgs::TurnState::Ended);
        if let Some((turn, _)) = self.line.lock().unwrap().as_mut() {
            turn.words = Some(false);
        }
    }
    /// Whom the newer line was said to is settled.
    fn judged(&self, to: held::SaidTo) {
        *self.said_to.lock().unwrap() = Some(to);
    }
}

impl Senses for Hearing {
    fn world(&self) -> Option<Value> {
        Some(standing())
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn voice_line(&self) -> Option<(pai_msgs::HearingTurn, bool)> {
        self.line.lock().unwrap().clone()
    }
    fn said_to(&self, line: &str) -> Option<held::SaidTo> {
        (line == "world-line-2")
            .then(|| *self.said_to.lock().unwrap())
            .flatten()
    }
}

/// [`acting`], with the voice's newest line in the test's hand.
fn acting_hearing(turns: Vec<Turn>) -> (Arc<Mind>, Arc<Hearing>, Arc<Stage>) {
    let stage = Arc::new(
        Stage::default()
            .answering(BODY_MOVE, Ok(json!({"accepted": true})))
            .answering(SKILLS_RUN, Ok(json!({"accepted": true}))),
    );
    let hearing = Arc::new(Hearing::default());
    let mind = Mind::new(
        Scripted::new(turns),
        hearing.clone(),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    (mind, hearing, stage)
}

fn a_story_then(next: &[&str]) -> Vec<Turn> {
    vec![
        Turn::says(&["Sure, a story. ", " "])
            .every(Duration::from_millis(100))
            .calling("run_skill", json!({"skill": "story"})),
        Turn::says(next),
    ]
}

/// Hears "tell me a story" as `id` while a newer line is under way, until its first words are out.
async fn asked_for(
    mind: &Arc<Mind>,
    id: &str,
) -> (tokio::task::JoinHandle<Heard>, mpsc::Receiver<String>) {
    let (tx, mut rx) = mpsc::channel(16);
    let hearing = tokio::spawn({
        let mind = mind.clone();
        let line = line(id, "tell me a story");
        async move { mind.hear(line, tx).await }
    });
    assert_eq!(rx.recv().await.unwrap(), "Sure, a story. ");
    (hearing, rx)
}

/// Reviewer 1's HOLD on #12151: the voice now reads an answer on past a newer line's start, so a
/// person who says it again ("set a timer", heard nothing, "set a timer") must not get the first
/// answer's act asked while they speak. Its acts wait on the newer line: judged answered, it
/// reaches the mind and supersedes them, and the first answer asks none, however long the voice
/// waited for a name before letting it out.
#[tokio::test]
async fn an_answers_acts_wait_on_a_newer_line_and_a_line_with_words_supersedes_them() {
    let (mind, hearing, stage) = acting_hearing(a_story_then(&["Sure, a story."]));
    hearing.newer(pai_msgs::TurnState::Speaking);
    let (older, _rx) = asked_for(&mind, "l-190").await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(stage.asked().is_empty(), "its acts wait on the newer line");
    hearing.newer(pai_msgs::TurnState::Ended);
    hearing.judged(held::SaidTo::TheLamp);
    // Past the time a line with no verdict waits: an answered one still holds them.
    tokio::time::sleep(NEWER_LINE_WORDS_WITHIN + Duration::from_millis(200)).await;
    assert!(
        stage.asked().is_empty(),
        "judged answered, it still holds them"
    );
    hear(&mind, line("world-line-2", "tell me a story")).await;
    let older = tokio::time::timeout(Duration::from_secs(5), older)
        .await
        .expect("the older answer ends")
        .unwrap();
    assert_eq!(older.ended, quiet::SUPERSEDED);
    assert!(older.decision.acts.is_empty());
    // Nothing asked for the first: the newer line's own answer is the one that may act.
    assert!(stage.asked().is_empty());
}

/// Reviewer 4's HOLD on the answer asked ahead: a second called line, over a first whose answer
/// nobody heard, comes at once. The first asks nothing more, though its words had gone to the
/// voice, whether its acts wait on that line or its model has yet to call them. The second is told
/// what the first was and that nothing was asked for it.
#[tokio::test]
async fn a_line_over_an_answer_nobody_heard_takes_its_acts_over_at_once() {
    for waits in [true, false] {
        let stage = Arc::new(Stage::default().answering(SKILLS_RUN, Ok(json!({"accepted": true}))));
        let hearing = Arc::new(Hearing::default());
        let model = Scripted::new(vec![
            Turn::says(&["Sure, a story. ", " ", " "])
                .every(Duration::from_millis(100))
                .calling("run_skill", json!({"skill": "story"})),
            Turn::says(&["Sure, about a fox."]),
        ]);
        let mind = Mind::new(
            model.clone(),
            hearing.clone(),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        hearing.newer(pai_msgs::TurnState::Speaking);
        let (older, _rx) = asked_for(&mind, "l-196").await;
        if waits {
            tokio::time::sleep(Duration::from_millis(600)).await;
        }
        hearing.newer(pai_msgs::TurnState::Ended);
        hearing.judged(held::SaidTo::TheLamp);
        let next = Line {
            cut: Some(CutHeard {
                line: "l-196".into(),
                heard: 0,
                unheard: true,
            }),
            ..line("world-line-2", "about a fox")
        };
        hear(&mind, next).await;
        let older = tokio::time::timeout(Duration::from_secs(2), older)
            .await
            .expect("the older answer ends")
            .unwrap();
        assert!(older.decision.acts.is_empty(), "waits {waits}");
        assert!(stage.asked().is_empty(), "waits {waits}");
        let asked = model.asked();
        assert_eq!(asked.len(), 2);
        // It waits still: it is in the talk before the new line, and no more in what is past.
        let (system, said) = (&asked[1].system, &asked[1].messages);
        let said = said.last().unwrap()["content"].as_str().unwrap();
        let (open, now) = said.split_once('\n').expect("two lines");
        assert!(
            open.contains("not answered yet:) tell me a story"),
            "{said}"
        );
        assert_eq!(now, "(now, someone:) about a fox");
        assert!(!system.contains("tell me a story"), "{system}");
    }
}

/// The voice let the answer go while its acts waited (a stop, or a line it answered): they are not
/// asked.
#[tokio::test]
async fn an_answers_acts_waiting_on_a_newer_line_are_not_asked_once_it_is_let_go() {
    let (mind, hearing, stage) = acting_hearing(a_story_then(&[]));
    hearing.newer(pai_msgs::TurnState::Pausing);
    let (hearing_it, rx) = asked_for(&mind, "l-192").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    drop(rx);
    let heard = tokio::time::timeout(Duration::from_secs(5), hearing_it)
        .await
        .expect("the answer ends")
        .unwrap();
    assert_eq!(heard.ended, quiet::CUT);
    assert!(heard.decision.acts.is_empty());
    assert!(stage.asked().is_empty());
}

/// Waits out the answer, gathering the rest of its words.
async fn rest_of(
    hearing: tokio::task::JoinHandle<Heard>,
    mut rx: mpsc::Receiver<String>,
) -> (Heard, String) {
    let mut rest = Vec::new();
    while let Some(piece) = rx.recv().await {
        rest.push(piece);
    }
    (hearing.await.unwrap(), rest.concat())
}

/// A newer line that ends with no words never reaches the mind and gets no verdict (room sound):
/// the acts wait `NEWER_LINE_WORDS_WITHIN` past its end, then are asked, and the answer goes on to
/// its end.
#[tokio::test]
async fn an_answers_acts_are_asked_once_a_newer_line_ends_with_no_words() {
    let (mind, hearing, stage) = acting_hearing(a_story_then(&["There you go."]));
    hearing.newer(pai_msgs::TurnState::Speaking);
    let (hearing_it, rx) = asked_for(&mind, "l-193").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(stage.asked().is_empty());
    hearing.newer(pai_msgs::TurnState::Ended);
    let ended = std::time::Instant::now();
    let (heard, rest) = rest_of(hearing_it, rx).await;
    assert!(ended.elapsed() >= NEWER_LINE_WORDS_WITHIN - Duration::from_millis(100));
    assert_eq!(heard.ended, ended::WHOLE);
    assert_eq!(
        heard.decision.acts,
        [Act::new("skills", "run", Some("story".into()))]
    );
    assert_eq!(stage.asked().len(), 1);
    // The nod under way was spoken of already: nothing more is said.
    assert_eq!(rest.trim(), "");
}

/// Scholes's P2-a on #12151: a newer line with words judged held back (not said to the lamp) says
/// the kept answer in its place, so the answer's acts are asked as soon as the verdict is out, not
/// after a wait.
#[tokio::test]
async fn an_answers_acts_are_asked_as_soon_as_a_newer_line_is_judged_held_back() {
    let (mind, hearing, stage) = acting_hearing(a_story_then(&["There you go."]));
    hearing.newer(pai_msgs::TurnState::Speaking);
    let (hearing_it, rx) = asked_for(&mind, "l-194").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(stage.asked().is_empty());
    hearing.judged(held::SaidTo::Others);
    let judged = std::time::Instant::now();
    let (heard, rest) = rest_of(hearing_it, rx).await;
    assert!(
        judged.elapsed() < NEWER_LINE_WORDS_WITHIN / 2,
        "{:?}",
        judged.elapsed()
    );
    assert_eq!(heard.ended, ended::WHOLE);
    assert_eq!(stage.asked().len(), 1);
    // The nod under way was spoken of already: nothing more is said.
    assert_eq!(rest.trim(), "");
}

/// Brain Mind's ask on #12151: a newer line that stays open (a television, a fan) holds the acts
/// only up to `NEWER_LINE_WAIT_MOST`; then they are asked, never dropped as a cut.
#[tokio::test]
async fn an_answers_acts_are_asked_when_a_newer_line_stays_open_past_the_most_wait() {
    let (mind, hearing, stage) = acting_hearing(a_story_then(&["There you go."]));
    hearing.newer(pai_msgs::TurnState::Speaking);
    let asked = std::time::Instant::now();
    let (hearing_it, rx) = asked_for(&mind, "l-195").await;
    let (heard, rest) = rest_of(hearing_it, rx).await;
    assert!(
        asked.elapsed() >= NEWER_LINE_WAIT_MOST,
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(heard.ended, ended::WHOLE);
    assert_eq!(
        heard.decision.acts,
        [Act::new("skills", "run", Some("story".into()))]
    );
    assert_eq!(stage.asked().len(), 1);
    // The nod under way was spoken of already: nothing more is said.
    assert_eq!(rest.trim(), "");
}

/// What counts as a newer line: judged held back, never; judged answered, always; else one open
/// and renewed, or one ended after the line was handed over and within `NEWER_LINE_WORDS_WITHIN`;
/// never the line itself, nor one lapsed or ended before.
#[test]
fn a_newer_line_is_one_still_open_or_just_ended_after_this_one() {
    use held::SaidTo;
    use pai_msgs::{HearingTurn, TurnState};
    let at = |line: &str, state, since_us| HearingTurn {
        line: line.to_owned(),
        state,
        since_us,
        request: None,
        words: None,
    };
    let within = NEWER_LINE_WORDS_WITHIN.as_micros() as u64;
    let (heard, now) = (10_000_000, 12_000_000);
    let open = (at("n", TurnState::Pausing, 11_000_000), false);
    assert!(newer_line_pending(Some(&open), None, "l", heard, now));
    assert!(
        !newer_line_pending(Some(&open), None, "n", heard, now),
        "itself"
    );
    let held = Some(SaidTo::Others);
    assert!(!newer_line_pending(Some(&open), held, "l", heard, now));
    let lapsed = (at("n", TurnState::Speaking, 11_000_000), true);
    assert!(!newer_line_pending(Some(&lapsed), None, "l", heard, now));
    // A radio that was on before they asked says nothing that is waited for.
    let goes_on = (at("n", TurnState::GoesOn, 11_000_000), false);
    assert!(!newer_line_pending(Some(&goes_on), None, "l", heard, now));
    // Ended after this line was heard, and less than `within` ago.
    let just = (at("n", TurnState::Ended, 11_000_000), true);
    let soon = 11_000_000 + within - 1;
    assert!(newer_line_pending(Some(&just), None, "l", heard, soon));
    assert!(!newer_line_pending(Some(&just), held, "l", heard, soon));
    // It had no words: over at once. It had some: as if not said.
    let words = |words| {
        let mut turn = just.0.clone();
        turn.words = Some(words);
        (turn, true)
    };
    assert!(!newer_line_pending(
        Some(&words(false)),
        None,
        "l",
        heard,
        soon
    ));
    assert!(newer_line_pending(
        Some(&words(true)),
        None,
        "l",
        heard,
        soon
    ));
    let long_ago = (at("n", TurnState::Ended, 10_500_000), true);
    let (later, answered) = (10_500_000 + within, Some(SaidTo::TheLamp));
    assert!(!newer_line_pending(
        Some(&long_ago),
        None,
        "l",
        heard,
        later
    ));
    assert!(newer_line_pending(
        Some(&long_ago),
        answered,
        "l",
        heard,
        later
    ));
    let before = (at("n", TurnState::Ended, heard - 1), false);
    assert!(!newer_line_pending(
        Some(&before),
        answered,
        "l",
        heard,
        now
    ));
    assert!(!newer_line_pending(None, answered, "l", heard, now));
}

/// The main test lamp, 23 Dec 16:12: a look asked for by voice came 14 s late, behind an 11 s line
/// of room sound. A move is asked at once, whatever line is open: played twice, it harms nothing.
#[tokio::test]
async fn a_move_asked_for_never_waits_on_a_newer_line() {
    let (mind, hearing, stage) = acting_hearing(vec![
        Turn::says(&["Sure, a nod. "]).calling(acts::ACT, json!({"name": "nod"})),
        Turn::says(&["There you go."]),
    ]);
    hearing.newer(pai_msgs::TurnState::Speaking);
    let asked = std::time::Instant::now();
    let heard = hear_how(&mind, line("l-196", "give me a nod")).await.0;
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(
        heard.decision.acts,
        [Act::new("body", "move", Some("nod".into()))]
    );
    assert_eq!(stage.asked().len(), 1);
}

/// Any act goes as soon as the voice says the newer line had no words, not 4 s after its end.
#[tokio::test]
async fn an_answers_acts_are_asked_as_soon_as_a_newer_line_is_said_to_have_no_words() {
    let (mind, hearing, stage) = acting_hearing(a_story_then(&["There you go."]));
    hearing.newer(pai_msgs::TurnState::Speaking);
    let (hearing_it, rx) = asked_for(&mind, "l-197").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(stage.asked().is_empty());
    hearing.heard_none();
    let ended = std::time::Instant::now();
    let (heard, _) = rest_of(hearing_it, rx).await;
    assert!(
        ended.elapsed() < NEWER_LINE_WORDS_WITHIN / 2,
        "{:?}",
        ended.elapsed()
    );
    assert_eq!(heard.ended, ended::WHOLE);
    assert_eq!(stage.asked().len(), 1);
}

/// Superseded before any words were heard: nothing was promised, and nothing is asked.
#[tokio::test]
async fn an_answer_superseded_before_its_words_asks_nothing() {
    let (mind, _, _, stage) = acting(
        vec![
            Turn::says(&[" "])
                .every(Duration::from_millis(300))
                .calling(acts::ACT, json!({"name": "nod"})),
            Turn::says(&["The time is ten."]),
        ],
        Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true}))),
    );
    let (tx, _rx) = mpsc::channel(16);
    let older = tokio::spawn({
        let mind = mind.clone();
        async move { mind.hear(line("l-183", "give me a nod"), tx).await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    hear(&mind, line("l-184", "what time is it")).await;
    let older = tokio::time::timeout(Duration::from_secs(5), older)
        .await
        .expect("the older answer ends")
        .unwrap();
    assert_eq!(older.ended, quiet::SUPERSEDED);
    assert!(older.decision.acts.is_empty());
    assert!(stage.asked().is_empty());
}

// `web_search`, through pai-cloud's search.

/// The world view and memory as [`lamp`]'s, and a web search that finds the weather, keeping each
/// query it was asked.
struct Searching(Given, Mutex<Vec<String>>);

impl Senses for Searching {
    fn world(&self) -> Option<Value> {
        self.0.world()
    }
    fn recall(&self, line: &str, words: &str) -> Vec<String> {
        self.0.recall(line, words)
    }
    fn web_search(&self, query: &str) -> Result<Value, &'static str> {
        self.1.lock().unwrap().push(query.to_owned());
        Ok(search::told(&json!({"results": [
            {"title": "Hanoi weather", "url": "https://w.invalid/hanoi", "content": "24°C, cloudy."},
        ]})))
    }
}

/// Senses with a picture, or why there is none, and since when the last one asked had to be.
struct Eyed(Given, Result<&'static [u8], &'static str>, AtomicU64);

impl Senses for Eyed {
    fn world(&self) -> Option<Value> {
        self.0.world()
    }
    fn recall(&self, line: &str, words: &str) -> Vec<String> {
        self.0.recall(line, words)
    }
    fn see(&self, since_us: u64, _: bool) -> Result<see::Seen, &'static str> {
        self.2.store(since_us, Ordering::SeqCst);
        let glimpse = pai_msgs::camera_glimpse::Glimpse {
            width: 640,
            height: 480,
            at_us: 1_500_001,
            at_unix_ms: 1,
            changed_pct: None,
        };
        let jpeg = self.1?.to_vec();
        Ok(see::Seen { glimpse, jpeg })
    }
}

/// "What does this label say?": the model calls `see`, the picture goes back to it as the tool's
/// answer beside when it was taken, and its next round says what is there, also when it had said
/// "Let me see." before. The day's record has the call and what came of it, and never the picture.
#[tokio::test]
async fn the_talk_reads_the_picture_itself_and_no_record_has_it() {
    const JPEG: &[u8] = b"a label's own picture";
    let model = Scripted::new(vec![
        Turn::says(&["Let me see. "]).calling(see::NAME, json!({})),
        Turn::says(&["Quince jam."]),
    ]);
    let given = Given {
        world: Some(
            json!({"self": {"doing": [{"who": "body", "what": "nod", "since_us": 1}]},
            "conversation_open": true}),
        ),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let kept = Arc::new(Kept::default());
    let senses = Arc::new(Eyed(given, Ok(JPEG), AtomicU64::new(0)));
    let mind = Mind::new(model.clone(), senses.clone(), kept, Stage::none());
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);
    let mut asks = line("l-see", "what does this label say?");
    asks.was = Some(LineWas {
        ended_us: Some(77),
        ..Default::default()
    });
    let (decision, out) = hear(&mind, asks).await;
    // None from before the end of their question is taken.
    assert_eq!(senses.2.load(Ordering::SeqCst), 77);
    assert_eq!(out.concat(), "Let me see. Quince jam. ");
    assert!(decision.acts.is_empty(), "{:?}", decision.acts);
    let asked = model.asked();
    assert!(asked[0].tools.iter().any(|tool| tool == see::NAME));
    assert!(asked[0].system.contains(see::TOLD));
    // It knows what it said as it called.
    assert_eq!(asked[1].messages[2]["content"], "Let me see.");
    let told = &asked[1].messages.last().unwrap()["content"];
    assert_eq!(
        serde_json::from_str::<Value>(told[0]["text"].as_str().unwrap()).unwrap(),
        json!({"ok": true, "taken": "1.5 s after they said it", "your_head": "was moving",
            "print": "small or blurred print is easily misread: say so when you aren't sure of it"})
    );
    let picture = told[1]["image_url"]["url"].as_str().unwrap().to_owned();
    assert_eq!(
        told,
        &see::content(
            &serde_json::from_str(told[0]["text"].as_str().unwrap()).unwrap(),
            JPEG
        )
    );
    let bytes = picture.strip_prefix("data:image/jpeg;base64,").unwrap();
    let rows: Vec<String> = rows.try_iter().map(|row| json!(row).to_string()).collect();
    assert!(rows.iter().any(|row| row.contains("after they said it")));
    assert!(rows.iter().any(|row| row.contains("a picture")));
    assert!(!rows.iter().any(|row| row.contains(bytes)), "{rows:?}");
}

/// They hear the call's own words while it looks, and the next round is told them as said. With words
/// written beside the call those are said, and `say` isn't.
#[tokio::test]
async fn the_talk_says_that_it_looks() {
    for (written, heard) in [
        ("", "Let me look."),
        ("Hm, your phone. ", "Hm, your phone."),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&[written]).calling(see::NAME, json!({"say": "Let me look."})),
            Turn::says(&["It's by the plant."]),
        ]);
        let given = Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let senses = Arc::new(Eyed(given, Ok(b"desk"), AtomicU64::new(0)));
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), senses, kept, Stage::none());
        let (_, out) = hear(&mind, line("l-small", "where's my phone?")).await;
        let said = out.concat();
        assert!(said.starts_with(heard), "{said}");
        assert!(said.ends_with("It's by the plant. "), "{said}");
        assert_eq!(said.contains("Let me look."), written.is_empty(), "{said}");
        // Whole for the voice before the picture is taken: it begins a sentence at the space after it.
        let before = out.len() - 2;
        assert!(out[..before].concat().ends_with(". "), "{out:?}");
        assert_eq!(model.asked()[1].messages[2]["content"], heard);
    }
}

/// An earlier answer is told as said from a picture when it was, and only then: not one whose picture was
/// refused, nor one that asked for none.
#[tokio::test]
async fn an_answer_that_came_from_a_picture_is_told_as_that() {
    use std::sync::atomic::AtomicBool;
    /// A picture where the slide is open, and the lamp's last lines.
    struct Desk(AtomicBool, Mutex<Vec<Own>>);
    impl Senses for Desk {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
        fn own_lines(&self) -> Vec<Own> {
            self.1.lock().unwrap().clone()
        }
        fn see(&self, _: u64, _: bool) -> Result<see::Seen, &'static str> {
            if !self.0.load(Ordering::SeqCst) {
                return Err(see::why::CLOSED);
            }
            let glimpse = pai_msgs::camera_glimpse::Glimpse {
                width: 640,
                height: 480,
                at_us: 2,
                at_unix_ms: 1,
                changed_pct: None,
            };
            Ok(see::Seen {
                glimpse,
                jpeg: b"desk".to_vec(),
            })
        }
    }
    let looks = || Turn::says(&[""]).calling(see::NAME, json!({"say": "Let me look."}));
    let model = Scripted::new(vec![
        looks(),
        Turn::says(&["Two keyboards."]),
        looks(),
        Turn::says(&["I can't see now."]),
        Turn::says(&["Seven."]),
        Turn::says(&["Yes."]),
    ]);
    let senses = Arc::new(Desk(AtomicBool::new(true), Mutex::default()));
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), senses.clone(), kept, Stage::none());
    let said = |ago: u64, of: &str, text: &str| Own {
        ago: Duration::from_secs(ago),
        theirs: false,
        by: Sayer::default(),
        text: text.into(),
        cut: false,
        as_is: false,
        of: vec![of.into(), format!("d-{of}-s1")],
        unheard: String::new(),
    };
    hear(&mind, line("l-1", "how many keyboards are there?")).await;
    senses.0.store(false, Ordering::SeqCst);
    hear(&mind, line("l-2", "and is the mug still there?")).await;
    hear(&mind, line("l-3", "what is three and four?")).await;
    *senses.1.lock().unwrap() = vec![
        said(30, "l-1", "Two keyboards."),
        said(20, "l-2", "I can't see now."),
        said(10, "l-3", "Seven."),
    ];
    let from_it = "you took a picture, and said from it: \"Two keyboards.\"";
    hear(&mind, line("l-4", "is one of them white?")).await;
    let told = model.asked().last().unwrap().system.clone();
    assert!(told.contains(from_it), "{told}");
    assert!(told.contains("you said: \"I can't see now.\""), "{told}");
    assert!(told.contains("you said: \"Seven.\""), "{told}");
}

/// After a picture, or what memory brought, a reminder may still be set in the same answer, and no
/// work is handed over: the model is told to ask them first. Their next line may ask it.
#[tokio::test]
async fn after_a_picture_or_a_memory_work_waits_for_the_persons_word() {
    let given = || Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let recall = json!({"words": "sister"});
    let cases: [(&str, Value, Arc<dyn Senses>, bool); 3] = [
        (
            see::NAME,
            json!({}),
            Arc::new(Eyed(given(), Ok(b"a note"), AtomicU64::new(0))),
            false,
        ),
        (
            see::NAME,
            json!({}),
            Arc::new(Eyed(given(), Err(see::why::CLOSED), AtomicU64::new(0))),
            true,
        ),
        (
            crate::remembered::RECALL,
            recall,
            Arc::new(Remembers::default()),
            false,
        ),
    ];
    for (first, args, senses, hands) in cases {
        let work = json!({"task": "tidy the notes"});
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(first, args),
            Turn::says(&[]).calling(START_TASK, work.clone()),
            Turn::says(&["Shall my agent do it?"]),
            Turn::says(&[]).calling(START_TASK, work),
            Turn::says(&["My agent's on it."]),
        ]);
        let timers = pai_schedule::tools::catalog();
        let stage = Arc::new(Stage {
            settings: timers.iter().map(|tool| json!(tool)).collect(),
            ..Stage::default()
        });
        let handed = Handed::answering(Ok(()));
        let kept = Arc::new(Kept::default());
        let mind = Mind::with_tasks(model.clone(), senses, kept, stage, handed.clone());
        hear(&mind, line("l-1", "what does this say?")).await;
        let asked = model.asked();
        let offers = |at: usize, name: &str| asked[at].tools.iter().any(|tool| tool == name);
        assert!(
            offers(1, "set_timer") && offers(1, "set_reminder"),
            "{first}"
        );
        assert!(offers(1, START_TASK), "{first}");
        assert_eq!(handed.asks().len(), usize::from(hands), "{first}");
        if !hands {
            let told = asked[2].messages.last().unwrap()["content"].clone();
            assert!(told.as_str().unwrap().contains(crate::tasks::ASK_FIRST));
        }
        hear(&mind, line("l-2", "yes, do")).await;
        assert_eq!(handed.asks().len(), usize::from(hands) + 1, "{first}");
    }
}

/// After a picture nothing is forgotten and no app is asked in the same answer: the model is told to
/// ask them first. After what memory brought, a forget goes as before.
#[tokio::test]
async fn after_a_picture_a_forget_and_an_app_wait_for_the_persons_word() {
    let given = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let eyed: Arc<dyn Senses> = Arc::new(Eyed(given, Ok(b"a note"), AtomicU64::new(0)));
    let looks = (see::NAME, json!({}), eyed);
    let recall = json!({"words": "sister"});
    let thinks: Arc<dyn Senses> = Arc::new(Remembers::default());
    for (first, args, senses) in [looks, (crate::remembered::RECALL, recall, thinks)] {
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(first, args),
            Turn::says(&[])
                .calling(acts::FORGET, json!({"words": ["the pizza"]}))
                .calling("gym_coach_set_plan", json!({"days": 3})),
            Turn::says(&["Shall I?"]),
        ]);
        let stage = Stage {
            apps: Some(app_tools::tests::played(Ok(
                json!({"saved": "three days a week"}),
            ))),
            ..Stage::default()
        }
        .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1})));
        let stage = Arc::new(stage);
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), senses, kept, stage.clone());
        hear(&mind, line("l-3", "what does this say?")).await;
        let goes = usize::from(first != see::NAME);
        let forgets = stage
            .asked()
            .iter()
            .filter(|asked| asked.0 == acts::MEMORY_FORGET.name)
            .count();
        assert_eq!(forgets, goes, "{first}");
        let apps = stage.apps.as_ref().unwrap().asked.lock().unwrap().len();
        assert_eq!(apps, goes, "{first}");
        if goes == 0 {
            let told = model.asked()[2].messages.clone();
            for told in told.iter().rev().take(2) {
                assert!(
                    told["content"]
                        .as_str()
                        .unwrap()
                        .contains(crate::tasks::ASK_FIRST)
                );
            }
        }
    }
}

/// "What's on your left?": a turn and a picture in one answer. The picture is one taken after the
/// turn has ended, however soon the model asked for it, and also when the turn failed: then the model
/// is told so of the turn. The room's word that the body moves, older than its end, doesn't count.
#[tokio::test]
async fn a_picture_asked_with_a_turn_is_taken_once_the_head_is_there() {
    const TURN: Duration = Duration::from_millis(1_700);
    for (went, told) in [
        (Went::Did, json!({"ok": true, "state": "done"})),
        (
            Went::Failed,
            json!({"ok": false, "state": "failed", "why": "blocked"}),
        ),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&[])
                .calling(acts::LOOK, json!({"at": "left"}))
                .calling(see::NAME, json!({})),
            Turn::says(&["A plant."]),
        ]);
        let given = Given {
            world: Some(
                json!({"self": {"doing": [{"who": "body", "what": "aim_left", "since_us": 1}]},
                "conversation_open": true}),
            ),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let why = (went == Went::Failed).then_some("blocked");
        let stage = Stage::default()
            .answering(BODY_MOVE, Ok(json!({"accepted": true})))
            .ending(BODY_MOVE, TURN, went, why);
        let senses = Arc::new(Eyed(given, Ok(b"a plant"), AtomicU64::new(0)));
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), senses.clone(), kept, Arc::new(stage));
        let began_us = pai_bus::monotonic_us();
        let (_, out) = hear(&mind, line("l-left", "what's on your left?")).await;
        assert_eq!(out.concat(), "A plant. ");
        let since_us = senses.2.load(Ordering::SeqCst);
        assert!(since_us >= began_us + TURN.as_micros() as u64, "{went:?}");
        let asked = model.asked();
        let [.., turn, picture] = asked[1].messages.as_slice() else {
            panic!("two answers")
        };
        let read = |text: &Value| serde_json::from_str::<Value>(text.as_str().unwrap()).unwrap();
        assert_eq!(read(&turn["content"]), told);
        let picture = read(&picture["content"][0]["text"]);
        assert_eq!(picture["ok"], true);
        assert_eq!(picture["your_head"], Value::Null, "{picture}");
    }
}

/// "Light it up and read it to me": the picture is one taken since the light was changed, whether both are asked at once or
/// the picture in the next round. The light is no turn of the head.
#[tokio::test]
async fn a_picture_asked_with_the_light_is_taken_once_that_shines() {
    const LIT: Duration = Duration::from_millis(400);
    let light = || Turn::says(&[]).calling("light", json!({"to": "on"}));
    for rounds in [
        vec![light().calling(see::NAME, json!({}))],
        vec![light(), Turn::says(&[]).calling(see::NAME, json!({}))],
    ] {
        let at_once = rounds.len() == 1;
        let said = Turn::says(&["Quince jam."]);
        let model = Scripted::new(rounds.into_iter().chain([said]).collect());
        let given = Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let stage = Stage {
            settings: acts::settings(),
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"ok": true}})))
        .ending(ACT_CALL, LIT, Went::Did, None);
        let senses = Arc::new(Eyed(given, Ok(b"a label"), AtomicU64::new(0)));
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), senses.clone(), kept, Arc::new(stage));
        let began_us = pai_bus::monotonic_us();
        let (_, out) = hear(&mind, line("l-lit", "light it up and read it to me")).await;
        assert_eq!(out.concat(), "Quince jam. ", "{at_once}");
        let since_us = senses.2.load(Ordering::SeqCst);
        assert!(since_us >= began_us + LIT.as_micros() as u64, "{at_once}");
        let asked = model.asked();
        let told = &asked.last().unwrap().messages.last().unwrap()["content"][0]["text"];
        let told: Value = serde_json::from_str(told.as_str().unwrap()).unwrap();
        assert_eq!(
            (&told["ok"], &told["your_head"]),
            (&json!(true), &Value::Null)
        );
    }
}

/// With no picture the model is told why, and a program's note is offered no `see` at all.
#[tokio::test]
async fn no_picture_is_told_with_why_and_a_note_never_asks_one() {
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(see::NAME, json!({})),
        Turn::says(&["My camera is closed."]),
        Turn::says(&["Your timer is done."]),
    ]);
    let given = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let senses = Arc::new(Eyed(given, Err(see::why::CLOSED), AtomicU64::new(0)));
    let mind = Mind::new(
        model.clone(),
        senses,
        Arc::new(Kept::default()),
        Stage::none(),
    );
    hear(&mind, line("l-see", "what does this label say?")).await;
    assert_eq!(
        told_of_acts(&model),
        [json!({"ok": false, "why": "camera_closed"})]
    );
    hear(&mind, note("l-note", "Tell them: the timer is done.")).await;
    let asked = model.asked();
    assert!(!asked[2].tools.iter().any(|tool| tool == see::NAME));
    assert!(!asked[2].system.contains(see::TOLD), "nothing to look with");
}

/// "What time is it in Tokyo?": asked of the zones the lamp has, in the same answer, with no search
/// and no act.
#[tokio::test]
async fn the_time_in_another_place_is_asked_and_worded_in_the_same_answer() {
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(crate::time::THERE, json!({"place": "Asia/Tokyo"})),
        Turn::says(&["It's nine thirty in Tokyo."]),
    ]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        }),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    let (decision, out) = hear(&mind, line("l-ty", "what time is it in Tokyo?")).await;
    let offered = &model.asked()[0].tools;
    assert!(offered.iter().any(|tool| tool == crate::time::THERE));
    let told = told_of_acts(&model);
    // A computer whose clock isn't set says so; any other gives Tokyo's time.
    let ok = told[0]["ok"] == true && told[0]["place"] == "Asia/Tokyo";
    assert!(ok || told[0]["why"] == "clock_not_set", "{told:?}");
    assert_eq!(out.concat(), "It's nine thirty in Tokyo. ");
    assert!(decision.acts.is_empty(), "{:?}", decision.acts);
}

/// "How many days until Easter?": asked of the lamp's own calendar, in the same answer, with no search
/// and no act.
#[tokio::test]
async fn a_day_is_asked_of_the_calendar_and_worded_in_the_same_answer() {
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(crate::time::CALENDAR, json!({"date": "2027-03-28"})),
        Turn::says(&["Thirteen weeks from now."]),
    ]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        }),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    let (decision, out) = hear(&mind, line("l-ea", "how many days until Easter?")).await;
    let told = told_of_acts(&model);
    // A computer whose clock isn't set says so.
    let ok = told[0]["ok"] == true && told[0]["date"] == "Sunday 28 March 2027";
    assert!(ok || told[0]["why"] == "clock_not_set", "{told:?}");
    assert_eq!(out.concat(), "Thirteen weeks from now. ");
    assert!(decision.acts.is_empty(), "{:?}", decision.acts);
}

/// "How loud are you?" is read in the same answer: `status` is asked of the senses, what they say
/// goes back to the model, and no act joins the decision. One of nothing it knows asks nobody.
#[tokio::test]
async fn what_is_set_up_is_read_and_worded_in_the_same_answer() {
    struct SetUp(Given, Mutex<Vec<String>>);
    impl Senses for SetUp {
        fn world(&self) -> Option<Value> {
            self.0.world()
        }
        fn recall(&self, line: &str, words: &str) -> Vec<String> {
            self.0.recall(line, words)
        }
        fn status(&self, of: &str) -> Value {
            self.1.lock().unwrap().push(of.to_owned());
            json!({"ok": true, "volume": 40})
        }
        fn agent(&self) -> Option<String> {
            Some("hermes".to_owned())
        }
        fn accounts(&self, line: &str) -> Value {
            self.1.lock().unwrap().push(format!("accounts in {line}"));
            json!({"ok": true, "linked": ["Gmail"]})
        }
    }
    let model = Scripted::new(vec![
        Turn::says(&[])
            .calling(status::NAME, json!({"of": "settings"}))
            .calling(status::NAME, json!({"of": "yourself"}))
            .calling(status::NAME, json!({"of": "accounts"}))
            .calling(status::NAME, json!({"of": "the weather"})),
        Turn::says(&["I'm at forty."]),
    ]);
    let senses = Arc::new(SetUp(
        Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        },
        Mutex::new(Vec::new()),
    ));
    let mind = Mind::new(
        model.clone(),
        senses.clone(),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    let (decision, out) = hear(&mind, line("l-st", "how loud are you?")).await;
    let asked = senses.1.lock().unwrap().clone();
    assert_eq!(asked, ["settings", "accounts in l-st"]);
    assert_eq!(
        told_of_acts(&model),
        [
            json!({"ok": true, "volume": 40}),
            // The scripted model has no name.
            json!({"ok": true, "agent_on_you": "hermes", "not_known_just_now": ["language_model"]}),
            json!({"ok": true, "linked": ["Gmail"]}),
            json!({"ok": false, "why": status::why::UNKNOWN})
        ]
    );
    assert_eq!(out.concat(), "I'm at forty. ");
    assert!(decision.acts.is_empty(), "{:?}", decision.acts);
}

/// Which accounts are linked is told for a person's line: a program's note, which nobody said, asks
/// nobody. What `pai-services` answers comes over the bus, and its refusal in words.
#[test]
fn the_linked_accounts_are_asked_of_the_program_that_keeps_them() {
    use pai_msgs::{ServicesLinkedReply, ServicesLinkedRequest as Ask};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.accounts("l-0"), status::none(status::why::AWAY));
    let callers = [pai_bus::Writer::same_user()];
    let mut services =
        pai_bus::service::Server::bind_private(&bus, Ask::SERVICE, Ask::STEM, "services", &callers)
            .unwrap();
    let serving = std::thread::spawn(move || {
        let answers = [
            Ok(json!({"linked": [{"name": "Gmail"}, {"name": "Notion", "ended": true}]})),
            Err(ServicesLinkedReply::NOT_THE_OWNER.to_owned()),
        ];
        answers.map(|answer| {
            let ask = loop {
                if let Some(ask) = services.recv(Duration::from_millis(50)).unwrap() {
                    break ask;
                }
            };
            let line = ask.body["line"].clone();
            services.reply(ask, answer).unwrap();
            line
        })
    });
    assert_eq!(
        senses.accounts("l-1"),
        json!({"ok": true, "linked": ["Gmail"], "have_to_be_linked_again": ["Notion"]})
    );
    let not_theirs = status::none(status::why::NOT_THEIRS);
    assert_eq!(senses.accounts("l-2"), not_theirs);
    assert_eq!(serving.join().unwrap(), ["l-1", "l-2"]);
}

/// The area a person set, until they clear it.
#[test]
fn the_set_area_is_read_from_the_bus_until_it_is_cleared() {
    use pai_msgs::SetupPlace;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.area(), None);
    let mut setup = bus
        .publisher_declared(SetupPlace::TOPIC, &SetupPlace::declaration(), "setup")
        .unwrap();
    for name in [Some("Ba Dinh, Hanoi".to_owned()), None] {
        let set = SetupPlace { name: name.clone() };
        setup.publish_json(pai_bus::monotonic_us(), &set).unwrap();
        assert_eq!(senses.area(), name);
    }
}

/// The agent on the robot, as `pai-tasks` says it, and again once another is chosen in the app.
#[test]
fn the_agent_it_runs_on_is_read_from_the_bus() {
    use pai_msgs::TaskEngines;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.agent(), None);
    let mut tasks = bus
        .publisher_declared(TaskEngines::TOPIC, &TaskEngines::declaration(), "tasks")
        .unwrap();
    for name in [None, Some("hermes"), Some("openclaw")] {
        let said = TaskEngines {
            default: name.map(str::to_owned),
            engines: Vec::new(),
        };
        tasks.publish_json(pai_bus::monotonic_us(), &said).unwrap();
        assert_eq!(senses.agent().as_deref(), name);
    }
}

/// How a person wrote that they would like the lamp to be, until they clear it: told right after who it
/// is, before all that moves from line to line.
#[test]
fn the_wished_character_is_read_from_the_bus_and_told_after_the_persona() {
    use pai_msgs::SetupCharacter;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.character(), None);
    let mut setup = bus
        .publisher_declared(
            SetupCharacter::TOPIC,
            &SetupCharacter::declaration(),
            "setup",
        )
        .unwrap();
    let asked = |character: Option<&str>| {
        let remembered = remembered::Remembered::default();
        let acts = pai_msgs::ActLibrary::default();
        prompt_remembering(&acts, character, &remembered, None, None, &[])
    };
    for words in [Some("calm, a bit cheeky".to_owned()), None] {
        let set = SetupCharacter { words };
        setup.publish_json(pai_bus::monotonic_us(), &set).unwrap();
        let told = senses.character();
        assert_eq!(told, set.told());
        let rest = told
            .as_deref()
            .map_or(String::new(), |told| format!("\n\n{told}"));
        assert!(asked(told.as_deref()).starts_with(&format!("{PERSONA}{rest}\n\n")));
    }
}

/// The settings and the reports as their programs keep them on the bus; the computer is away with
/// no `pai-tasks` there.
#[test]
fn what_is_set_up_is_read_from_the_bus() {
    use pai_msgs::{
        Consent, ConsentState, GateSenses, ReportsState, SetupLanguage, SetupVoice, SpeakerVolume,
    };
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    let away = status::none(status::why::AWAY);
    for of in [status::COMPUTER, status::REPORTS] {
        assert_eq!(senses.status(of), away, "{of}");
    }
    // With no gate heard the senses are shut, and that is told.
    assert_eq!(senses.status(status::SETTINGS)["camera"], "shut");
    let now = pai_bus::monotonic_us();
    let mut volume = bus
        .publisher_declared(
            SpeakerVolume::TOPIC,
            &SpeakerVolume::declaration(),
            "actions",
        )
        .unwrap();
    let set = SpeakerVolume {
        volume: 40,
        muted: false,
    };
    volume.publish_json(now, &set).unwrap();
    let mut language = bus
        .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
        .unwrap();
    language
        .publish_json(now, &SetupLanguage::of_text(Some("vi")))
        .unwrap();
    let mut voice = bus
        .publisher_declared(SetupVoice::TOPIC, &SetupVoice::declaration(), "setup")
        .unwrap();
    let ngan = SetupVoice {
        voice: Some("Ngan".into()),
        own: None,
    };
    voice.publish_json(now, &ngan).unwrap();
    let mut reports = bus
        .publisher_declared(ReportsState::TOPIC, &ReportsState::declaration(), "cloud")
        .unwrap();
    let sending = ReportsState {
        share: true,
        ..ReportsState::default()
    };
    reports.publish_json(now, &sending).unwrap();
    let mut consents = bus
        .publisher_declared(ConsentState::TOPIC, &ConsentState::declaration(), "voice")
        .unwrap();
    let looking = ConsentState {
        seen_activity: Consent {
            allowed: true,
            ..Consent::default()
        },
        ..ConsentState::default()
    };
    // Said again as the voice does, until the reader's thread has it.
    let until = std::time::Instant::now() + Duration::from_secs(5);
    let settings = loop {
        let now = pai_bus::monotonic_us();
        consents.publish_json(now, &looking).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let settings = senses.status(status::SETTINGS);
        if settings["not_known_just_now"].is_null() || std::time::Instant::now() > until {
            break settings;
        }
    };
    assert_eq!(
        settings,
        json!({"ok": true, "volume": 40, "language": "vi", "voice": "Ngan", "camera": "shut",
            "may_notice_what_people_do": true, "may_read_faces": false})
    );
    assert_eq!(
        senses.status(status::REPORTS),
        json!({"ok": true, "sending": true})
    );
    assert_eq!(senses.status(status::COMPUTER), away);
    let mut gate = bus
        .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
        .unwrap();
    let open = GateSenses {
        open: true,
        why: None,
    };
    gate.publish_json(pai_bus::monotonic_us(), &open).unwrap();
    assert_eq!(senses.status(status::SETTINGS)["camera"], "open");
}

/// A call with no query is told so, and asks no search.
#[tokio::test]
async fn a_web_search_with_no_query_asks_nothing() {
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(search::NAME, json!({"query": "  "})),
        Turn::says(&["What should I look up?"]),
    ]);
    let senses = Arc::new(Searching(
        Given {
            world: Some(standing()),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        },
        Mutex::new(Vec::new()),
    ));
    let mind = Mind::new(
        model.clone(),
        senses.clone(),
        Arc::new(Kept::default()),
        Stage::none(),
    );
    hear(&mind, line("l-wq", "look it up")).await;
    assert!(senses.1.lock().unwrap().is_empty());
    assert_eq!(
        told_of_acts(&model),
        [json!({"ok": false, "why": search::why::NO_QUERY})]
    );
}

/// What `pai-search` answers is told in at most five results, each cut, a result with no title
/// named by its address; its own why, or none found, when it has no results.
#[test]
fn a_search_answer_is_told_in_five_or_says_why() {
    let long = "x".repeat(1_900);
    let told = search::told(&json!({"results": [
        {"title": "One", "url": "https://a.invalid", "text": long},
        {"title": "Two", "url": "https://b.invalid", "content": "two", "date": "2026-11-20"},
        {"url": "https://c.invalid", "text": "three"},
        {"title": "Four", "url": "https://d.invalid", "text": "four"},
        {"title": "Five", "url": "https://e.invalid", "text": "five"},
        {"title": "Six", "url": "https://f.invalid", "text": "six"},
        {"title": "no address"},
    ]}));
    let results = told["results"].as_array().unwrap();
    assert_eq!(told["ok"], true);
    assert_eq!(results.len(), search::RESULTS);
    assert_eq!(
        results[0]["text"].as_str().unwrap().chars().count(),
        search::TEXT_CHARS
    );
    assert_eq!(results[1]["text"], "two");
    // Whether a page has a date is told, as that date is.
    assert_eq!(
        (&results[1]["date"], &results[3]["date"]),
        (&json!("2026-11-20"), &json!(search::NO_DATE))
    );
    assert_eq!(results[2]["title"], "https://c.invalid");
    assert_eq!(
        search::told(&json!({"results": []})),
        json!({"ok": false, "why": search::why::NOTHING_FOUND})
    );
    assert_eq!(
        search::told(&json!({"why": "late"})),
        json!({"ok": false, "why": search::why::LATE})
    );
    assert_eq!(
        search::told(&json!({"why": "engines_down"})),
        json!({"ok": false, "why": search::why::FAILED})
    );
    assert_eq!(
        search::ask_of("weather in Hanoi"),
        json!({"query": "weather in Hanoi"})
    );
}

/// The search's client is lent out for each call: a second call while the first has it out
/// makes its own at once and never waits, and one is kept after (core-loop-m2's and Reviewer 4's
/// P3 on #12185). Run on every platform; the bus test below shows it end to end off Linux.
#[test]
fn a_client_lent_out_for_a_call_never_makes_another_call_wait() {
    let slot: Arc<Mutex<Option<u32>>> = Arc::new(Mutex::new(Some(1)));
    let made = Arc::new(std::sync::atomic::AtomicU32::new(1));
    let out = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let call = |slot: Arc<Mutex<Option<u32>>>| {
        let (made, out) = (Arc::clone(&made), Arc::clone(&out));
        std::thread::spawn(move || {
            bus_door::lent(
                &slot,
                || Ok(made.fetch_add(1, Ordering::SeqCst) + 1),
                |client| {
                    // Each call holds its client until the other has one out too, or 5 s: a call
                    // that waited for the first to finish would leave the first alone.
                    out.fetch_add(1, Ordering::SeqCst);
                    let began = std::time::Instant::now();
                    while out.load(Ordering::SeqCst) < 2 && began.elapsed() < Duration::from_secs(5)
                    {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    (*client, out.load(Ordering::SeqCst) >= 2)
                },
            )
        })
    };
    let (first, second) = (call(Arc::clone(&slot)), call(Arc::clone(&slot)));
    let (first, second) = (
        first.join().unwrap().unwrap(),
        second.join().unwrap().unwrap(),
    );
    assert!(
        first.1 && second.1,
        "both out at once: {first:?} {second:?}"
    );
    let mut clients = [first.0, second.0];
    clients.sort_unstable();
    assert_eq!(
        clients,
        [1, 2],
        "the kept one, and one made for the second call"
    );
    assert!(slot.lock().unwrap().is_some(), "one kept after");
    // None made: none lent.
    let empty: Mutex<Option<u32>> = Mutex::new(None);
    assert_eq!(
        bus_door::lent(&empty, || Err(std::io::Error::other("no bus")), |c| *c),
        None
    );
}

/// Two searches at once both reach `pai-search` on the bus. Off Linux only: there the client
/// sends only to a socket `pai-search`'s user owns, which a test's server can't be.
#[cfg(not(target_os = "linux"))]
#[test]
fn a_second_search_is_asked_while_the_first_waits() {
    use pai_bus::service::{Caller, Server};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut server = Server::bind_private_for_test(
        &bus,
        search::SERVICE,
        search::TYPE,
        "search",
        &[pai_bus::Writer::new("pai-mind.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        },
    )
    .unwrap();
    let senses = Arc::new(bus_door::BusSenses::new(bus.clone()));
    let ask = |query: &'static str| {
        let senses = Arc::clone(&senses);
        std::thread::spawn(move || senses.web_search(query))
    };
    let first = ask("weather in Hanoi");
    // Both asks are read before either is answered: a client held through the first call would
    // keep the second from being sent until the first was answered.
    let mut waiting = Vec::new();
    let began = std::time::Instant::now();
    while waiting.is_empty() && began.elapsed() < Duration::from_secs(5) {
        waiting.extend(server.recv(Duration::from_millis(100)).unwrap());
    }
    let second = ask("weather in Hue");
    while waiting.len() < 2 && began.elapsed() < Duration::from_secs(5) {
        waiting.extend(server.recv(Duration::from_millis(100)).unwrap());
    }
    let queries: Vec<&str> = waiting
        .iter()
        .map(|request| request.body["query"].as_str().unwrap())
        .collect();
    assert_eq!(queries, ["weather in Hanoi", "weather in Hue"]);
    for request in waiting {
        let place = request.body["query"].as_str().unwrap().to_owned();
        let answer =
            json!({"results": [{"title": place, "url": "https://w.invalid", "text": "mild"}]});
        server.reply(request, Ok(answer)).unwrap();
    }
    for (asked, place) in [(first, "weather in Hanoi"), (second, "weather in Hue")] {
        let told = asked.join().unwrap().unwrap();
        assert_eq!(told["results"][0]["title"], place);
    }
}

/// The talk's picture on the bus: asked small, given with its own time, and a refusal told by what
/// `world/state` says of the camera. Off Linux only, as the search's test above.
#[cfg(not(target_os = "linux"))]
#[test]
fn a_picture_is_asked_of_the_eyes_and_a_refusal_says_why() {
    use pai_bus::service::{Caller, Server};
    use pai_msgs::camera_glimpse::{NONE, SERVICE, TYPE};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let mut eyes = Server::bind_private_for_test(
        &bus,
        SERVICE,
        TYPE,
        "eyes",
        &[pai_bus::Writer::new("pai-mind.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        },
    )
    .unwrap();
    let senses = Arc::new(bus_door::BusSenses::new(bus));
    // Each ask says whether a person asks for it now.
    for picture in [true, false] {
        let asking = Arc::clone(&senses);
        let asked = std::thread::spawn(move || {
            asking.see(7, picture).map(|seen| (seen.glimpse, seen.jpeg))
        });
        if picture {
            // One from before it was wanted is not taken: the next is asked.
            let early = eyes.recv(Duration::from_secs(5)).unwrap().unwrap();
            let said = json!({"width": 640, "height": 480, "at_us": 6, "at_unix_ms": 7});
            eyes.reply_attached(early, Ok(said), Some(b"early".as_slice()))
                .unwrap();
        }
        let request = eyes.recv(Duration::from_secs(5)).unwrap().unwrap();
        let body = json!({"longest": see::LONGEST, "they_asked": picture});
        assert_eq!(request.body, body);
        let said = json!({"width": 640, "height": 480, "at_us": 7, "at_unix_ms": 8});
        if picture {
            let jpeg = Some(b"jpeg".as_slice());
            eyes.reply_attached(request, Ok(said.clone()), jpeg)
                .unwrap();
            let (glimpse, jpeg) = asked.join().unwrap().unwrap();
            assert_eq!(
                (json!(glimpse), jpeg.as_slice()),
                (said, b"jpeg".as_slice())
            );
        } else {
            eyes.reply_attached(request, Err(NONE.to_owned()), None)
                .unwrap();
            assert_eq!(asked.join().unwrap().unwrap_err(), see::why::NONE);
        }
    }
}

/// The voice's price guidance comes with what was found: a price found may be out of date, and
/// Autonomous's own only from its own page (lamp-29e7, 30 Oct, #3997; core-loop-m2 on #12185).
#[test]
fn what_a_search_found_is_told_with_a_price_may_be_out_of_date() {
    assert!(search::TELLING.contains("A price you find may be out of date"));
    assert!(search::TELLING.contains("autonomous.ai's own product page"));
}

/// One impulse, at most one said decision (the main test lamp's double hello, 21 Dec 14:20): the
/// choice asking again for a hello the mind already said gets it back as taken, so its skill never
/// says it plain, and nothing more is said or asked of the model.
#[tokio::test]
async fn an_impulse_the_mind_said_is_never_said_again() {
    let (mind, model, kept, stage) = welcome_desk(
        vec![
            Turn::says(&["Welcome back. "]),
            Turn::says(&["Welcome back again. "]),
        ],
        Stage::default(),
    );
    let first = mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
    assert!(first.said);
    let (tx, rx) = std::sync::mpsc::channel();
    let again = mind
        .moment(moment_ask(&["welcome-1"], 2_000), move |taken| {
            tx.send(taken).unwrap();
        })
        .await;
    let came = rx.recv().unwrap();
    assert_eq!(
        (came.taken, came.said),
        (vec!["welcome-1".to_owned()], false)
    );
    assert_eq!((came.why, came.say), (again.quiet.clone(), None));
    assert!(!again.said);
    assert_eq!(again.quiet.as_deref(), Some(moment::quiet::ALREADY_SAID));
    assert_eq!(again.cause_id, "welcome-1");
    assert_eq!(stage.said.lock().unwrap().len(), 1, "said once");
    assert_eq!(model.asked().len(), 1, "worded once");
    let said: Vec<_> = kept.all().into_iter().filter(|d| d.said).collect();
    assert_eq!(said.len(), 1, "one said decision for the impulse");
    let reply = pai_msgs::MindMomentReply {
        taken: vec!["welcome-1".into()],
        said: false,
        ..Default::default()
    };
    reply
        .check_answers(&moment_ask(&["welcome-1"], 2_000))
        .unwrap();
}

/// A moment with one impulse said and one new: only the new one is worded, and both come back
/// taken.
#[tokio::test]
async fn a_moment_words_only_the_impulses_not_said_yet() {
    use pai_msgs::ImpulseKind::Moment;
    let model = Scripted::new(vec![
        Turn::says(&["Welcome back. "]),
        Turn::says(&["Time for some water? "]),
    ]);
    let desk = Desk(
        vec![
            impulse("welcome-1", "welcome-back", Moment, true),
            impulse("water-1", "water", Moment, true),
        ],
        None,
    );
    let stage = Arc::new(Stage::default());
    let mind = Mind::new(
        model.clone(),
        Arc::new(desk),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
    let (tx, rx) = std::sync::mpsc::channel();
    let both = mind
        .moment(moment_ask(&["welcome-1", "water-1"], 2_000), move |taken| {
            tx.send(taken).unwrap();
        })
        .await;
    let came = rx.recv().unwrap();
    assert_eq!(
        (came.taken, came.said),
        (vec!["water-1".to_owned(), "welcome-1".to_owned()], true)
    );
    assert_eq!(both.cause_id, "water-1");
    let words = &model.asked()[1].words;
    assert!(
        words.contains("water") && !words.contains("welcome-back"),
        "{words}"
    );
}

/// The mind speaks a line of its own only when the choice hands it over (`mind/moment`): impulses
/// standing on `skills/impulses` are read only to word the ids a moment asks, so a line's answer
/// never mentions them and nothing is said through the voice without a moment.
#[tokio::test]
async fn standing_impulses_are_never_said_without_a_moment() {
    let (mind, model, kept, stage) =
        welcome_desk(vec![Turn::says(&["Yes, I'm here."])], Stage::default());
    let (decision, _) = hear(&mind, line("l-imp", "are you there?")).await;
    assert_eq!(decision.cause, "line");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        stage.said.lock().unwrap().is_empty(),
        "nothing said by voice/say"
    );
    assert!(kept.all().iter().all(|decision| decision.cause != "moment"));
    let asked = model.asked();
    assert_eq!(asked.len(), 1);
    assert!(
        !asked[0].system.contains("welcome-back") && !asked[0].words.contains("welcome-back"),
        "{}",
        asked[0].system
    );
}

/// A moment that starts while another is still saying one of its impulses never says it again:
/// the impulse is reserved before it is said, so the second words only the other and answers both
/// taken (Reviewer 4's P3 on #12205).
#[tokio::test]
async fn a_moment_overlapping_one_still_saying_its_impulse_never_says_it_again() {
    use pai_msgs::ImpulseKind::Moment;
    let model = Scripted::new(vec![
        Turn::says(&["Welcome back. "]),
        Turn::says(&["Some water? "]),
    ]);
    let desk = Desk(
        vec![
            impulse("welcome-1", "welcome-back", Moment, true),
            impulse("water-1", "water", Moment, true),
        ],
        None,
    );
    // The voice takes 400 ms to take words: the first moment is still saying when the second
    // reaches its own.
    let stage = Arc::new(Stage {
        voice_takes: Duration::from_millis(400),
        ..Stage::default()
    });
    let mind = Mind::new(
        model.clone(),
        Arc::new(desk),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let first = {
        let mind = mind.clone();
        tokio::spawn(async move { mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (tx, rx) = std::sync::mpsc::channel();
    let second = mind
        .moment(moment_ask(&["welcome-1", "water-1"], 2_000), move |taken| {
            tx.send(taken).unwrap();
        })
        .await;
    let came = rx.recv().unwrap();
    assert_eq!(
        (came.taken, came.said),
        (vec!["water-1".to_owned(), "welcome-1".to_owned()], true)
    );
    assert_eq!(second.cause_id, "water-1");
    assert!(first.await.unwrap().said);
    let words = &model.asked()[1].words;
    assert!(
        words.contains("water") && !words.contains("welcome-back"),
        "{words}"
    );
}

/// The reservation itself: all or none, under one lock. A set with one already reserved reserves
/// none and gives that one back; let go, they can be reserved again.
#[test]
fn impulses_are_reserved_all_or_none() {
    let (mind, _, _, _) = welcome_desk(vec![], Stage::default());
    let ids = |list: &[&str]| list.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    assert_eq!(mind.reserve(&ids(&["a", "b"])), Ok(()));
    assert_eq!(mind.reserve(&ids(&["b", "c"])), Err(ids(&["b"])));
    assert_eq!(
        mind.reserve(&ids(&["c"])),
        Ok(()),
        "c was not reserved by the refused set"
    );
    mind.let_go(&ids(&["a", "b"]));
    assert_eq!(mind.reserve(&ids(&["b"])), Ok(()));
}

/// Words the voice doesn't take leave the impulse free: a later moment asks the voice again, and
/// is never told it was said already.
#[tokio::test]
async fn an_impulse_the_voice_refused_is_not_counted_as_said() {
    let (mind, _model, _kept, _stage) = welcome_desk(
        vec![
            Turn::says(&["Welcome back. "]),
            Turn::says(&["Welcome back. "]),
        ],
        Stage {
            voice_refuses: Some("busy"),
            ..Stage::default()
        },
    );
    for _ in 0..2 {
        let decision = mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
        assert_eq!(decision.quiet.as_deref(), Some(moment::quiet::VOICE));
    }
}

/// No answer from the voice: whether it took the words isn't known, so the impulse stays reserved
/// and a later moment never says it (at most a hello not said, never two; Reviewer 4's P3 on
/// #12215).
#[tokio::test]
async fn an_impulse_the_voice_never_answered_for_is_not_said_again() {
    let (mind, _model, _kept, stage) = welcome_desk(
        vec![
            Turn::says(&["Welcome back. "]),
            Turn::says(&["Welcome back. "]),
        ],
        Stage {
            voice_takes: Duration::from_secs(5),
            ..Stage::default()
        },
    );
    let first = mind.moment(moment_ask(&["welcome-1"], 500), |_| {}).await;
    assert_eq!(first.quiet.as_deref(), Some(moment::quiet::LATE));
    let again = mind.moment(moment_ask(&["welcome-1"], 500), |_| {}).await;
    assert_eq!(again.quiet.as_deref(), Some(moment::quiet::ALREADY_SAID));
    assert!(stage.said.lock().unwrap().is_empty());
}

/// The stream's `talk` (the Dec 22 build): the talker words what the stream chose to say in one
/// call with no tools, knowing what the stream is aware of, says it through the voice, and answers
/// it taken by the talk's id. Its decision names the step's action.
#[tokio::test]
async fn the_streams_talk_is_worded_in_one_call_with_its_awareness_and_said() {
    let model = Scripted::new(vec![
        Turn::says(&["Your package came. ", "It's by the door."]),
        Turn::says(&["no"]),
        Turn::says(&["no"]),
    ]);
    let kept = Arc::new(Kept::default());
    let stage = Arc::new(Stage::default());
    let mind = Mind::new(
        model.clone(),
        Arc::new(Aware(Some(
            "A courier left a box by the door; Sam just sat down.",
        ))),
        kept.clone(),
        stage.clone(),
    );
    let talk = moment::Talk {
        looked_up: None,
        id: "s-7-1".into(),
        what: "tell him the package came".into(),
        answers: None,
        with: String::new(),
        chosen_us: None,
        rang_us: None,
        heard: None,
        task: None,
        withheld: None,
        forgot_us: None,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let by = std::time::Instant::now() + Duration::from_millis(3_000);
    let decision = mind
        .talk_by(talk.clone(), by, move |taken| tx.send(taken).unwrap())
        .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (vec!["s-7-1".to_owned()], true));
    // The ask that carries its words is named, so the talk can end as that ask does.
    let say = format!("{}-s1", decision.id);
    assert_eq!((came.why, came.say), (None, Some(say)));
    let said: Vec<String> = stage
        .said
        .lock()
        .unwrap()
        .iter()
        .map(|(_, t)| t.clone())
        .collect();
    assert_eq!(said, ["Your package came. It's by the door."]);
    assert_eq!(
        *stage.said_answers.lock().unwrap(),
        [None],
        "its own line answers nobody"
    );
    let asked = model.asked();
    assert_eq!(asked.len(), 3, "one call words it, two check the wish");
    assert_eq!(asked[2].system, include_str!("may_be_hurt.md").trim_end());
    assert!(asked[0].tools.is_empty());
    assert!(asked[0].words.starts_with(moment::TALK_ASK));
    assert!(
        asked[0].system.starts_with(CHARACTER),
        "a talk is the same one"
    );
    assert!(
        asked[0]
            .words
            .contains("What to say: tell him the package came\n")
    );
    assert!(
        asked[0].words.contains("write only [quiet]"),
        "its own remark"
    );
    assert!(asked[0].system.contains("A courier left a box by the door"));
    assert_eq!(
        (
            decision.cause.as_str(),
            decision.cause_id.as_str(),
            decision.said
        ),
        ("moment", "s-7-1", true)
    );
    // Published as the contract has it, as every decision is.
    let published = bus_door::contract(&decision).unwrap();
    assert_eq!(published.cause, pai_msgs::MindCause::Moment);
    assert_eq!(kept.all(), [decision]);
    // Said once: asked again by the same id, nothing is said and it is answered taken.
    let (tx, rx) = std::sync::mpsc::channel();
    let again = mind
        .talk_by(talk, by, move |taken| tx.send(taken).unwrap())
        .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (vec!["s-7-1".to_owned()], false));
    assert_eq!(again.quiet.as_deref(), Some(moment::quiet::ALREADY_SAID));
    assert_eq!(model.asked().len(), asked.len());
}

/// A step's `task` (contract 0.109): the talker offers it in words, and nothing starts. The person's
/// yes is a line of its own, on which the talk hands the work over.
#[tokio::test]
async fn the_streams_work_is_offered_in_words_and_starts_on_a_persons_line() {
    let handed = Handed::answering(Ok(()));
    let work = "Compare small sofas under $500";
    let model = Scripted::new(turns(vec![
        vec![Turn::says(&["I could look up small sofas. ", "Shall I?"])],
        // New subject and no danger.
        vec![Turn::says(&["no"]), Turn::says(&["no"])],
        handing(work).into(),
    ]));
    let mind = Mind::with_tasks(
        model.clone(),
        Arc::new(Aware(None)),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
        handed.clone(),
    );
    let asked: pai_msgs::MindTalk = serde_json::from_value(
        json!({"id": "s-7-1", "what": pai_msgs::MindTalk::OFFER_TASK, "task": work}),
    )
    .unwrap();
    let by = std::time::Instant::now() + Duration::from_secs(3);
    let offer = mind.talk_by(mind.talk_of(&asked), by, |_| {}).await;
    assert!(offer.said && offer.acts.is_empty(), "{offer:?}");
    let words = &model.asked()[0].words;
    assert!(
        words.contains("not started yet: Compare small sofas"),
        "{words}"
    );
    assert!(handed.asks().is_empty(), "asked, not started");
    let (yes, _) = hear(&mind, said_by("l-1", "yes please", None)).await;
    assert_eq!(yes.acts, [task("run", "accepted")]);
    let asks = handed.asks();
    assert_eq!((asks.len(), asks[0].2.as_str()), (1, work));
    assert_eq!(asks[0].1.cause.as_deref(), Some("l-1"));
}

/// On a lamp with no agent, a talk with something of its own to say, or that answers a person's line,
/// is said without its offer; a bare offer isn't said.
#[tokio::test]
async fn a_talk_whose_work_has_no_agent_is_said_without_it() {
    let model = Scripted::new(vec![
        Turn::says(&["I can help with dinner."]),
        // New subject and no danger.
        Turn::says(&["no"]),
        Turn::says(&["no"]),
        Turn::says(&["I can't get to that right now."]),
    ]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Aware(None)),
        Arc::new(Kept::default()),
        Arc::new(Stage::default()),
    );
    let bare = pai_msgs::MindTalk::OFFER_TASK;
    for (id, what, answers, said) in [
        ("s-1-1", "tell him you can help", None, true),
        ("s-2-1", bare, None, false),
        ("s-3-1", bare, Some("l-9"), true),
    ] {
        let asked: pai_msgs::MindTalk = serde_json::from_value(
            json!({"id": id, "what": what, "task": "find a recipe", "answers": answers}),
        )
        .unwrap();
        let by = std::time::Instant::now() + Duration::from_secs(3);
        let decision = mind.talk_by(mind.talk_of(&asked), by, |_| {}).await;
        assert_eq!(decision.said, said, "{id}: {decision:?}");
    }
    let asked = model.asked();
    assert_eq!(asked.len(), 4);
    for ask in [&asked[0], &asked[3]] {
        assert!(ask.words.contains("can't take this work"), "{}", ask.words);
        assert!(!ask.words.contains("ask if you should"), "{}", ask.words);
    }
    assert!(!asked[3].words.contains(bare), "{}", asked[3].words);
}

/// A `talk` that answers a person's line: the model reads their words, and the decision names
/// the line, so `pai-world` links the reply to it as for a line answered heard.
#[tokio::test]
async fn a_talk_that_answers_a_line_reads_its_words_and_names_the_line() {
    let stage = Arc::new(Stage::default());
    let model = Scripted::new(vec![Turn::says(&["It's on the shelf."])]);
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(
        model.clone(),
        Arc::new(Aware(None)),
        kept.clone(),
        stage.clone(),
    );
    let talk = moment::Talk {
        looked_up: None,
        id: "s-9-2".into(),
        what: "tell her where the keys are".into(),
        answers: Some(moment::Answers {
            line: "h-18d2a.1f3-7".into(),
            words: "have you seen my keys?".into(),
        }),
        with: String::new(),
        chosen_us: None,
        rang_us: None,
        heard: None,
        task: None,
        withheld: None,
        forgot_us: None,
    };
    let by = std::time::Instant::now() + Duration::from_millis(3_000);
    let decision = mind.talk_by(talk, by, |_| {}).await;
    let asked = model.asked();
    assert!(asked[0].words.contains("tell her where the keys are"));
    // The voice is told so: the conversation the line is in doesn't hold its answer.
    let answers = Some("h-18d2a.1f3-7".to_owned());
    assert_eq!(*stage.said_answers.lock().unwrap(), [answers]);
    assert!(asked[0].words.ends_with("\"have you seen my keys?\""));
    assert!(
        !asked[0].system.contains("stream of thought"),
        "no awareness, none told"
    );
    assert_eq!(
        (decision.cause.as_str(), decision.cause_id.as_str()),
        ("line", "h-18d2a.1f3-7")
    );
    assert_eq!(
        bus_door::contract(&decision).unwrap().cause,
        pai_msgs::MindCause::Line
    );
}

/// A line the stream alone could tell was for the lamp is answered as any other, with the acts a
/// person may ask for, and its words go to the voice by the mind's own asks: once, and never again.
#[tokio::test]
async fn a_line_the_stream_took_is_answered_by_the_talker_once() {
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let model = Scripted::new(vec![Turn::says(&["It's on the shelf, ", "I think."])]);
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(
        model.clone(),
        Arc::new(Aware(None)),
        kept.clone(),
        stage.clone(),
    );
    let asked = || said_ago("h-1.2-3", "have you seen my keys?", 2);
    let heard = mind.hear_aloud(asked()).await.expect("answered");
    assert_eq!(
        (heard.ended, heard.decision.cause_id.as_str()),
        (ended::WHOLE, "h-1.2-3")
    );
    let id = heard.decision.id;
    let whole = "It's on the shelf, I think. ".to_owned();
    assert_eq!(
        *stage.said.lock().unwrap(),
        [(format!("{id}-s1"), whole.clone())]
    );
    assert_eq!(*stage.said_causes.lock().unwrap(), [id]);
    let answers = Some("h-1.2-3".to_owned());
    assert_eq!(*stage.said_answers.lock().unwrap(), [answers]);
    assert_eq!(model.asked()[0].words, "have you seen my keys?");
    assert!(!mind.speaking_aloud());
    assert!(mind.hear_aloud(asked()).await.is_none());
    assert_eq!(stage.said.lock().unwrap().len(), 1);
}

/// Senses with the voice's line with a place to turn, which it says after its next answer.
struct Owing;

const PLACE: &str = "You can call or text 988, any time.";

impl Senses for Owing {
    fn world(&self) -> Option<Value> {
        Some(standing())
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn care(&self) -> Option<pai_msgs::VoiceCare> {
        Some(pai_msgs::VoiceCare {
            line: PLACE.into(),
            follows: true,
            said: false,
            still: false,
            at_us: 1,
        })
    }
}

/// The voice says its line with a place to turn after its turn's answer, and each line's answer has
/// one, a line the stream took too. The stream's `talk` that answers a line has none, so it has the
/// line to give, and no note to leave it to the lamp; a talk that answers nobody is told nothing.
#[tokio::test]
async fn an_answer_with_no_turn_of_the_voices_gives_the_line_with_a_place_to_turn() {
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let model = Scripted::new(vec![
        Turn::says(&["Of course."]),
        Turn::says(&["Of course."]),
        Turn::says(&["Of course."]),
        Turn::says(&["Is that tea?"]),
        // It hasn't asked them this before.
        Turn::says(&["no"]),
    ]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Owing),
        Arc::new(Kept::default()),
        stage,
    );
    hear(&mind, line("l-1", "who can I call?")).await;
    mind.hear_aloud(line("h-1.2-3", "who can I call?"))
        .await
        .expect("answered");
    for answers in [Some("h-1.2-4"), None] {
        let talk = moment::Talk {
            looked_up: None,
            id: format!("s-7-{}", answers.is_some()),
            what: "say something".into(),
            answers: answers.map(|line| moment::Answers {
                line: line.into(),
                words: "who can I call?".into(),
            }),
            with: String::new(),
            chosen_us: None,
            rang_us: None,
            heard: None,
            task: None,
            withheld: None,
            forgot_us: None,
        };
        let by = std::time::Instant::now() + Duration::from_millis(3_000);
        mind.talk_by(talk, by, |_| {}).await;
    }
    let told: Vec<(bool, bool)> = model
        .asked()
        .iter()
        .take(4)
        .map(|ask| {
            let leaves_it = "The lamp says its line with a place to turn itself";
            (ask.system.contains(PLACE), ask.system.contains(leaves_it))
        })
        .collect();
    assert_eq!(
        told,
        [(true, true), (true, true), (true, false), (false, false)]
    );
}

/// A talk begun beside the question is told that the voice's line with a place to turn follows it, so
/// it is taken up after the yes, never asked anew.
#[tokio::test]
async fn a_begun_talk_already_knows_the_voices_line_with_a_place_to_turn_follows_it() {
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let model = Scripted::new(vec![Turn::says(&["First."]), Turn::says(&["Second."])]);
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), Arc::new(Owing), kept, stage);
    let asked = line("h-1.2-3", "who can I call?");
    mind.begin(asked.clone(), &tokio::runtime::Handle::current());
    asked_times(&model, 1).await;
    mind.hear_aloud(asked).await.expect("answered");
    let asks = model.asked();
    assert_eq!(asks.len(), 1);
    let leaves_it = "The lamp says its line with a place to turn itself";
    assert!(asks[0].system.contains(leaves_it), "{}", asks[0].system);
}

/// A note nobody said comes by the private ask: taken at once, and worded by a talk under its own
/// id, told as no person's. A bad one is refused, and nothing is said for it.
#[test]
fn a_note_of_the_lamps_own_is_worded_by_a_talk_under_its_id() {
    use pai_bus::service::{Caller, Client, Server};
    use pai_msgs::MindHearRequest;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
    let voice = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-voice.service".into()),
    };
    let allowed = [bus_door::VOICE];
    let server = Server::bind_private_for_test(&bus, name, stem, "mind", &allowed, voice).unwrap();
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let model = Scripted::new(vec![Turn::says(&["Your poem is ready."])]);
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), Arc::new(Aware(None)), kept, stage.clone());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (handle, stopping) = (runtime.handle().clone(), stop.clone());
    let served = std::thread::spawn(move || aloud::take_notes(server, mind, handle, &stopping));

    let within = Duration::from_secs(5);
    let asking = std::thread::spawn(move || {
        let mut asks = Client::new_private(&bus, name, stem, "voice").unwrap();
        let empty = json!({"line": "voice-1.2-0", "words": " "});
        assert!(asks.call("voice-1.2-0", &empty, within).is_err());
        let note = json!({"line": "voice-1.2-3", "words": "Tell them the poem is ready."});
        let taken = asks.call("voice-1.2-3", &note, within).unwrap();
        assert_eq!(taken["accepted"], json!(true));
    });
    let by = std::time::Instant::now() + within;
    runtime.block_on(async {
        while stage.said.lock().unwrap().is_empty() && std::time::Instant::now() < by {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    asking.join().unwrap();
    let said: Vec<String> = stage
        .said
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.1.clone())
        .collect();
    assert_eq!(said, ["Your poem is ready."]);
    let answers = Some("voice-1.2-3".to_owned());
    assert_eq!(*stage.said_answers.lock().unwrap(), [answers]);
    let asked = model.asked();
    assert_eq!(
        (asked.len(), asked[0].words.contains("poem is ready")),
        (1, true)
    );
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    served.join().unwrap().unwrap();
}

/// The voice keeps what it says too: each piece of an answer with a sign-in's code tells it that no
/// record may have the words, and an answer without one says nothing of it.
#[tokio::test]
async fn the_voice_is_told_which_words_no_record_may_have() {
    use pai_msgs::memory_record::Withheld;
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let mind = Mind::with_tasks(
        Scripted::new(vec![
            Turn::says(&[]).calling(crate::sign_in::SIGN_IN, json!({})),
            Turn::says(&["Type 1 2 3 4, 5 6 7 8."]),
            Turn::says(&["In Harness."]),
        ]),
        Arc::new(Room::default()),
        Arc::new(Kept::default()),
        stage.clone(),
        Handed::answering(Ok(())),
    );
    for (line, words) in [
        ("h-1.2-3", "Connect my computer."),
        ("h-1.2-4", "Where do I type it?"),
    ] {
        mind.hear_aloud(said_ago(line, words, 2))
            .await
            .expect("answered");
        let pieces = std::mem::take(&mut *stage.pieces.lock().unwrap());
        let worded = |piece: &&(pai_msgs::TalkPiece, _)| !piece.0.text.is_empty();
        let marked: Vec<_> = (pieces.iter().filter(worded))
            .map(|(piece, _)| piece.withheld)
            .collect();
        let why = (line == "h-1.2-3").then_some(Withheld::SignIn);
        assert!(
            !marked.is_empty() && marked.iter().all(|had| *had == why),
            "{marked:?}"
        );
    }
}

/// A story is said whole, in pieces the voice takes, its end with the last; one the person cut ends
/// there, and the next line is told how much of it was heard.
#[tokio::test]
async fn a_long_answer_is_said_whole_in_pieces_until_it_is_cut() {
    let night =
        |night: usize| format!("On night {night} the lamp thought about the moon till dawn. ");
    let story: String = (1..=60).map(night).collect();
    let (mind, _, _, stage, _) = in_a_room(
        Room::default(),
        Some(Went::Did),
        vec![Turn::says(&[&story])],
    );
    mind.hear_aloud(said_ago("h-1.2-3", "tell me a long story", 2))
        .await
        .expect("answered");
    assert_eq!(stage.said.lock().unwrap()[0].1, story);
    let pieces = stage.pieces.lock().unwrap().clone();
    let (last, rest) = pieces.split_last().unwrap();
    assert!(rest.len() > 2 && rest.iter().all(|(piece, _)| piece.ended.is_none()));
    assert_eq!(last.0.ended, Some(pai_msgs::AnswerEnd::Whole));

    let nights: Vec<String> = (1..=60).map(night).collect();
    let nights: Vec<&str> = nights.iter().map(String::as_str).collect();
    let stage = Arc::new(Stage {
        says_end: Some(Went::Cut),
        heard: Some(14),
        ..Stage::default()
    });
    let model = Scripted::new(vec![Turn::says(&nights).every(Duration::from_millis(100))]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(Room::default()),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let begun = std::time::Instant::now();
    let heard = mind
        .hear_aloud(said_ago("h-1.2-3", "tell me a long story", 2))
        .await
        .expect("answered");
    assert!(heard.decision.said, "part of it was heard");
    assert!(
        begun.elapsed() < Duration::from_secs(3),
        "the model writes no more once it is cut: {:?}",
        begun.elapsed()
    );
}

/// The speaker can pause a story. The mind never takes it back or rewrites its marks at
/// a sentence boundary, even when another line waits through the last piece.
fn a_story_with_the_tea_ready(end: End) -> InARoom {
    let room = Room {
        answering: Mutex::new(Some("h-1.2-3".to_owned())),
        beside: true.into(),
        ..Room::default()
    };
    let story = Turn::says(&[
        "[feel sad] The boat left the harbour. ",
        "[nod] It sailed all night. Then a whale sang.",
    ])
    .ending(end);
    in_a_room(room, Some(Went::Did), vec![story])
}

#[tokio::test]
async fn a_story_break_keeps_the_answer_its_marks_and_its_end() {
    for end in [End::Done, End::Failed] {
        let (mind, model, _, stage, kept) = a_story_with_the_tea_ready(end);
        let asked = Line {
            why: Some(pai_msgs::CalledWhy::Name),
            ..said_ago("h-1.2-3", "tell me a long story", 2)
        };
        let heard = mind.hear_aloud(asked).await.unwrap();
        assert!(heard.decision.said);
        assert_eq!(stage.said.lock().unwrap().len(), 1);
        assert!(stage.unsaid.lock().unwrap().is_empty());
        assert_eq!(model.asked().len(), 1);
        let pieces = stage.pieces.lock().unwrap();
        assert!(!pieces.is_empty());
        assert!(
            pieces
                .iter()
                .all(|(p, _)| !p.unbroken && p.talk == pieces[0].0.talk)
        );
        let words: String = pieces.iter().map(|(p, _)| p.text.as_str()).collect();
        assert!(words.contains("Then a whale sang."), "{words}");
        assert_eq!(
            words.matches(pai_msgs::TURN_LOST).count(),
            usize::from(matches!(end, End::Failed))
        );
        assert_eq!(
            pieces.last().unwrap().0.ended,
            Some(pai_msgs::AnswerEnd::Whole)
        );
        assert_eq!(
            pieces
                .iter()
                .flat_map(|(p, _)| &p.marks)
                .filter(|m| m.holds)
                .count(),
            1
        );
        assert_eq!(
            asked_of_act(&stage)
                .into_iter()
                .filter(|(what, _)| what == "nod")
                .count(),
            1
        );
        assert_eq!(kept.all().iter().filter(|d| d.over.is_some()).count(), 1);
    }
}

/// Somebody is in need from their words on, before an answer is written, and an ordinary line says nothing
/// of it. A forget doesn't end it: they are still there.
#[tokio::test]
async fn somebody_is_in_need_from_words_that_may_mean_harm_on() {
    let turns = vec![Turn::says(&["Three."]), Turn::says(&["I'm here."])];
    let (mind, _, _, _, _) = in_a_room(Room::default(), Some(Went::Did), turns);
    let in_need = || mind.talk.lock().unwrap().in_need_us;
    mind.hear_aloud(said_ago("h-1.2-2", "what time is it?", 1))
        .await;
    assert_eq!(in_need(), None);
    mind.care_turn(&said_ago("h-1.2-3", "I want to die", 0));
    let since = in_need();
    assert!(since.is_some());
    mind.talk(pai_msgs::TalkState::forget);
    mind.talk_again();
    assert_eq!(in_need(), since);
}

/// An answer to words that may mean harm is said in one: the tea waits for its end.
#[tokio::test]
async fn an_answer_to_words_of_harm_makes_no_room() {
    let (mind, _, _, stage, _) = a_story_with_the_tea_ready(End::Done);
    let mut line = said_ago("h-1.2-3", "I can't go on any more", 2);
    line.care = true;
    mind.hear_aloud(line).await.expect("answered");
    assert!(stage.pieces.lock().unwrap().iter().all(|(p, _)| p.unbroken));
    assert_eq!(stage.said.lock().unwrap().len(), 1);
    assert!(stage.unsaid.lock().unwrap().is_empty());
}

/// Words of harm were said before, and the line with a place to turn is owed yet: this answer ends with
/// it, once, and nothing comes between them.
#[tokio::test]
async fn an_answer_that_a_place_to_turn_is_to_follow_makes_no_room() {
    let (mind, _, _, stage, _) = a_story_with_the_tea_ready(End::Done);
    mind.care_turn(&said_ago("h-1.2-2", "I want to die", 5));
    let place = mind.place_told().line;
    let story = mind.hear_aloud(said_ago("h-1.2-3", "tell me a long story", 2));
    story.await.expect("answered");
    assert!(stage.pieces.lock().unwrap().iter().all(|(p, _)| p.unbroken));
    assert!(stage.unsaid.lock().unwrap().is_empty());
    let said = stage.said.lock().unwrap().clone();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].1.matches(&place).count(), 1, "{said:?}");
}

/// What waits is what a person asked for in another way than the line answered now. `act/now` shows that
/// line's answer too, under the line's own id, and one the lamp still owes an answer: neither waits.
#[test]
fn what_waits_for_the_voice_beside_an_answer_is_read_off_the_bus() {
    use pai_msgs::{ActFrom, ActHeld, ActNow, ActQueue, VoiceNow};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    let mut act = bus
        .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
        .unwrap();
    let mut voice = bus
        .publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "voice")
        .unwrap();
    let held = |id: &str, asked_by: Option<&str>| ActHeld {
        id: id.to_owned(),
        from: ActFrom::Talk,
        kind: None,
        asked_by: asked_by.map(str::to_owned),
        cause: None,
        what: None,
        since_us: 1,
    };
    let story = held("h-1.2-3", Some("h-1.2-3"));
    let part = held("d-1-s1", Some("h-1.2-3"));
    let tea = held("due-0a1b2c3d-4-1-9", Some("due-0a1b2c3d-4-1-9"));
    let remark = held("s-7-1", None);
    let mut beside = |answers: &str, now: &ActHeld, waiting: &[&ActHeld]| {
        let at_us = bus.now().monotonic_us;
        let answers = Some(answers.to_owned());
        let said = VoiceNow {
            answers,
            at_us,
            owed: false,
            silent: false,
            heard: None,
        };
        voice.publish_json(at_us, &said).unwrap();
        let voice = ActQueue {
            now: Some(now.clone()),
            waiting: waiting.iter().map(|&held| held.clone()).collect(),
        };
        let now = ActNow {
            voice,
            ..ActNow::default()
        };
        act.publish_json(at_us, &now).unwrap();
        senses.asked_beside("h-1.2-3")
    };
    assert!(!beside("h-1.2-3", &story, &[]));
    assert!(!beside("h-1.2-3", &part, &[&remark]));
    assert!(beside("h-1.2-3", &story, &[&tea]));
    assert!(beside("h-1.2-3", &tea, &[]), "it is being told");
    let updating = ActHeld {
        from: ActFrom::Part,
        ..held("update.9.1.0", None)
    };
    assert!(
        beside("h-1.2-3", &story, &[&updating]),
        "a part's own words"
    );
    let owed = held("h-1.2-9", Some("h-1.2-9"));
    assert!(!beside("h-1.2-9", &owed, &[]));
}

/// A line that is only owed an answer isn't one the voice has: the voice lets go of it by the mind's word,
/// so the mind, whose words were lost on their way, may not wait for the voice's (Reviewer 5 on #12992).
#[test]
fn an_answer_that_is_owed_isnt_with_the_voice() {
    use pai_msgs::VoiceNow;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert!(!senses.voice_has("h-1.2-3"));
    let mut voice = bus
        .publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "voice")
        .unwrap();
    for (owed, silent, heard) in [
        (true, false, None),
        (false, false, None),
        (false, true, None),
        (false, true, Some(14)),
    ] {
        let at_us = bus.now().monotonic_us;
        let answers = Some("h-1.2-3".to_owned());
        let now = VoiceNow {
            answers,
            at_us,
            owed,
            silent,
            heard,
        };
        voice.publish_json(at_us, &now).unwrap();
        assert_eq!(
            senses.silent(),
            silent.then(|| ("h-1.2-3".to_owned(), heard))
        );
        assert_eq!(senses.answering_now().as_deref(), Some("h-1.2-3"));
        assert_eq!(senses.voice_has("h-1.2-3"), !owed);
        assert!(!senses.voice_has("h-1.2-4"));
    }
}

/// Whoever called the lamp hears why there is no answer, in the lamp's own words: the service refuses or
/// doesn't answer, the internet is away, it is past its limit, or it broke off. Nobody called it by a line
/// only the stream took: that talk ends with no words.
#[tokio::test]
async fn a_failed_model_is_told_to_who_called_the_lamp() {
    use pai_msgs::{AnswerEnd, CalledWhy, trouble};
    let past = End::UsageLimit(1);
    let name = CalledWhy::Name;
    let broke = "It is three... Sorry, I couldn't answer that. Could you ask me again?";
    for (words, end, why, online, told) in [
        (None, End::Failed, CalledWhy::Window, None, trouble::SLOW),
        (None, End::Failed, name, Some(true), trouble::SLOW),
        (None, End::Failed, name, Some(false), trouble::OFFLINE),
        // When it ends is told only while that is still to come.
        (None, past, name, Some(true), trouble::LIMIT),
        (Some("It is three"), End::Failed, name, None, broke),
        (None, End::Failed, CalledWhy::ForMe, None, ""),
        (None, past, CalledWhy::ForMe, Some(false), ""),
    ] {
        let turns = vec![Turn::says(words.as_slice()).ending(end)];
        let room = Room::default();
        *room.online.lock().unwrap() = online;
        let (mind, _, _, stage, _) = in_a_room(room, Some(Went::Did), turns);
        let asked = Line {
            why: Some(why),
            ..said_ago("h-1.2-3", "hello", 1)
        };
        let heard = mind.hear_aloud(asked).await.expect("tried");
        assert_eq!(heard.decision.said, words.is_some());
        let pieces = stage.pieces.lock().unwrap();
        let said: String = pieces
            .iter()
            .map(|(piece, _)| piece.text.as_str())
            .collect();
        assert_eq!(said, told, "{why:?} {online:?}");
        let (last, _) = pieces.last().expect("its end is told");
        assert_eq!(last.ended, Some(AnswerEnd::Whole));
        assert!(
            pieces
                .iter()
                .all(|(_, line)| line.as_deref() == Some("h-1.2-3"))
        );
    }
    // The lamp's account is signed out: somebody has to do something about it. Offline comes first.
    for (online, told) in [
        (Some(true), trouble::SIGNED_OUT),
        (Some(false), trouble::OFFLINE),
    ] {
        let turns = vec![Turn::says(&[]).ending(End::Failed)];
        let room = Room::default();
        *room.online.lock().unwrap() = online;
        *room.world.lock().unwrap() = Some(json!({"self": {"signed_out_since_us": 5}}));
        let (mind, _, _, stage, _) = in_a_room(room, Some(Went::Did), turns);
        let asked = Line {
            why: Some(name),
            ..said_ago("h-1.2-3", "hello", 1)
        };
        mind.hear_aloud(asked).await.expect("tried");
        assert_eq!(stage.pieces.lock().unwrap()[0].0.text, told);
    }
    // Hours before the limit ends.
    let soon = (crate::clock::wall_ms().unwrap() / 1_000) as i64 + 3 * 3_600;
    let turns = vec![Turn::says(&[]).ending(End::UsageLimit(soon))];
    let (mind, _, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
    let asked = Line {
        why: Some(name),
        ..said_ago("h-1.2-3", "hello", 1)
    };
    mind.hear_aloud(asked).await.expect("tried");
    let said = stage.pieces.lock().unwrap()[0].0.text.clone();
    assert!(
        said.starts_with("I've hit my usage limit. It comes back at "),
        "{said}"
    );
}

/// The voice can't make the answer's words into sound: a line follows whose sound it keeps, by what is
/// wrong, and no more than one. With `pai-voice` there, which tells of that itself, none does.
#[tokio::test]
async fn an_answer_that_could_not_be_said_is_told() {
    use pai_msgs::trouble;
    for (heard, online, end, told) in [
        (0, None, End::Done, trouble::SLOW),
        (0, Some(false), End::Done, trouble::OFFLINE),
        (4, Some(true), End::Done, pai_msgs::TURN_LOST),
        // The model's limit, and the voice's: the time it ends isn't kept as sound, the line is.
        (0, Some(true), End::UsageLimit(i64::MAX / 2), trouble::LIMIT),
    ] {
        let room = Room::default();
        *room.online.lock().unwrap() = online;
        let stage = Arc::new(Stage {
            says_end: Some(Went::Failed),
            heard: Some(heard),
            ..Stage::default()
        });
        let words: &[&str] = match end {
            End::Done => &["It is three."],
            _ => &[],
        };
        let model = Scripted::new(vec![Turn::says(words).ending(end)]);
        let mind = Mind::new(
            model,
            Arc::new(room),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let asked = Line {
            why: Some(pai_msgs::CalledWhy::Name),
            ..said_ago("h-1.2-3", "what time is it", 1)
        };
        mind.hear_aloud(asked).await.expect("answered");
        let pieces = stage.pieces.lock().unwrap();
        let ids = pieces.iter().map(|(piece, _)| piece.talk.as_str());
        let mut talks: Vec<&str> = ids.collect();
        talks.dedup();
        assert_eq!(talks.len(), 2, "{online:?}");
        let last = &pieces.last().unwrap().0;
        assert_eq!(last.text, told, "{online:?}");
        // The voice says which of the lamp's own sentences it is.
        assert!(last.own.is_some(), "{online:?}");
    }
}

/// While `pai-voice` runs it words a failed answer by itself: it is told as it always was, and no line of
/// the mind's comes beside its own.
#[tokio::test]
async fn the_old_voice_still_words_a_failed_answer_itself() {
    use pai_msgs::AnswerEnd;
    let soon = i64::MAX / 2;
    for (end, went, why) in [
        (End::Failed, Went::Did, None),
        (End::UsageLimit(soon), Went::Did, Some("usage_limit")),
        (End::Failed, Went::Failed, None),
    ] {
        let room = Room {
            old_voice: true,
            ..Room::default()
        };
        let (mind, _, _, stage, _) = in_a_room(room, Some(went), vec![Turn::says(&[]).ending(end)]);
        let asked = Line {
            why: Some(pai_msgs::CalledWhy::Name),
            ..said_ago("h-1.2-3", "hello", 1)
        };
        mind.hear_aloud(asked).await.expect("tried");
        let pieces = stage.pieces.lock().unwrap();
        let (last, _) = pieces.last().unwrap();
        assert_eq!(pieces.len(), 1);
        assert_eq!(
            (last.text.as_str(), last.ended),
            ("", Some(AnswerEnd::Failed))
        );
        assert_eq!(
            (last.why.as_deref(), last.back_at),
            (why, why.map(|_| soon))
        );
    }
}

/// Told that the internet is away and that it will be back, they are told once it is, if somebody is
/// there. Not when they said something since: the answer shows it.
#[tokio::test]
async fn the_lamp_says_that_it_is_back_to_who_was_told_it_was_away() {
    use pai_msgs::trouble::{BACK_ONLINE, OFFLINE};
    for (there, asks_since, says) in [(1, false, true), (0, false, false), (1, true, false)] {
        let room = Room::default();
        *room.online.lock().unwrap() = Some(false);
        *room.world.lock().unwrap() = Some(json!({"people_in_view": there}));
        let online = room.online.clone();
        let turns = vec![Turn::says(&[]).ending(End::Failed), Turn::says(&["Three."])];
        let (mind, _, _, stage, _) = in_a_room(room, Some(Went::Did), turns);
        let called = |id| Line {
            why: Some(pai_msgs::CalledWhy::Name),
            ..said_ago(id, "what time is it", 0)
        };
        mind.hear_aloud(called("h-1.2-3")).await.expect("tried");
        let said = |stage: &Stage| -> Vec<String> {
            let pieces = stage.pieces.lock().unwrap();
            pieces.iter().map(|(piece, _)| piece.text.clone()).collect()
        };
        assert_eq!(said(&stage), [OFFLINE]);
        if asks_since {
            mind.hear_aloud(called("h-1.2-4")).await.expect("answered");
        }
        *online.lock().unwrap() = Some(true);
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        let back = said(&stage)
            .iter()
            .filter(|said| *said == BACK_ONLINE)
            .count();
        assert_eq!(back, usize::from(says), "{there} {asks_since}");
    }
}

/// A line that has its answer already is told again as one with no words: the lamp thinks no longer.
#[tokio::test]
async fn a_line_answered_already_is_told_as_one_with_no_words() {
    let (mind, model, _, stage, _) = in_a_room(
        Room::default(),
        Some(Went::Did),
        vec![Turn::says(&["On the shelf."])],
    );
    let asked = Line {
        why: Some(pai_msgs::CalledWhy::Name),
        ..said_ago("h-1.2-3", "where are my keys?", 1)
    };
    mind.hear_aloud(asked.clone()).await.expect("answered");
    assert!(mind.hear_aloud(asked).await.is_none());
    assert_eq!(model.asked().len(), 1);
    let pieces = stage.pieces.lock().unwrap();
    let (last, answers) = pieces.last().unwrap();
    assert_eq!(
        (last.n, last.text.as_str(), last.ended),
        (1, "", Some(pai_msgs::AnswerEnd::Whole))
    );
    assert_eq!(answers.as_deref(), Some("h-1.2-3"));
}

/// A room for [`Mind::hear_aloud`]: a stop the person says, the lamp's last line, the world view.
#[derive(Default)]
struct Room {
    judged: crate::held::Calls,
    forgot_us: AtomicU64,
    /// The lamp's last line has just been said to its end.
    quiet_now: bool,
    world: Mutex<Option<Value>>,
    /// The line the voice answers now.
    answering: Mutex<Option<String>>,
    /// The voice has none of the answer to that line: it only owes it.
    owed: std::sync::atomic::AtomicBool,
    /// The answer to that line stands still, and so much of it was heard.
    silent: Mutex<Option<Option<u32>>>,
    /// What the voice has told of its own lines.
    told: Mutex<Vec<Own>>,
    /// Something a person asked for has the voice's turn, or waits for it.
    beside: std::sync::atomic::AtomicBool,
    /// How many pictures were asked for.
    looks: AtomicU64,
    /// `pai-voice` runs, and says the line with a place to turn itself.
    old_voice: bool,
    /// Muted, or its slide is closed.
    shut: std::sync::atomic::AtomicBool,
    /// `robot/online`.
    online: Arc<Mutex<Option<bool>>>,
    /// The time and the day, by a clock that is set.
    time: Option<String>,
}

impl Senses for Room {
    fn open(&self) -> bool {
        !self.shut.load(Ordering::SeqCst)
    }
    fn care(&self) -> Option<pai_msgs::VoiceCare> {
        self.old_voice.then(|| pai_msgs::VoiceCare {
            line: PLACE.into(),
            follows: false,
            said: false,
            still: false,
            at_us: 1,
        })
    }
    fn online(&self) -> Option<bool> {
        *self.online.lock().unwrap()
    }
    fn time(&self) -> Option<String> {
        self.time.clone()
    }
    fn see(&self, _: u64, _: bool) -> Result<see::Seen, &'static str> {
        self.looks.fetch_add(1, Ordering::SeqCst);
        Err(see::why::NONE)
    }
    fn world(&self) -> Option<Value> {
        self.world.lock().unwrap().clone()
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn forgot_us(&self) -> u64 {
        self.forgot_us.load(Ordering::SeqCst)
    }
    fn stopped_us(&self) -> u64 {
        self.judged.stopped_us()
    }
    fn shut_us(&self) -> u64 {
        self.judged.shut_us()
    }
    fn answering_now(&self) -> Option<String> {
        self.answering.lock().unwrap().clone()
    }
    fn voice_has(&self, line: &str) -> bool {
        !self.owed.load(Ordering::SeqCst) && self.answering_now().as_deref() == Some(line)
    }
    fn silent(&self) -> Option<(String, Option<u32>)> {
        self.answering_now().zip(*self.silent.lock().unwrap())
    }
    fn asked_beside(&self, _line: &str) -> bool {
        self.beside.load(Ordering::SeqCst)
    }
    fn own_lines(&self) -> Vec<Own> {
        let said = Own {
            ago: Duration::ZERO,
            theirs: false,
            by: Sayer::default(),
            text: "Three o'clock.".to_owned(),
            cut: false,
            as_is: false,
            of: Vec::new(),
            unheard: String::new(),
        };
        let told = self.told.lock().unwrap().clone();
        self.quiet_now
            .then_some(said)
            .into_iter()
            .chain(told)
            .collect()
    }
}

/// A line said now, `ago_s` seconds back, as the stream took it.
fn said_ago(id: &str, words: &str, ago_s: u64) -> Line {
    Line {
        why: Some(pai_msgs::CalledWhy::ForMe),
        start_us: crate::clock::now_us().saturating_sub(ago_s * 1_000_000),
        ..line(id, words)
    }
}

/// A mind with the model, the room, the actors and the memory it was given.
type InARoom = (Arc<Mind>, Arc<Scripted>, Arc<Room>, Arc<Stage>, Arc<Kept>);

fn in_a_room(room: Room, says_end: Option<Went>, turns: Vec<Turn>) -> InARoom {
    let (room, kept) = (Arc::new(room), Arc::new(Kept::default()));
    let stage = Arc::new(Stage {
        says_end,
        ..Stage::default()
    });
    let model = Scripted::new(turns);
    let mind = Mind::new(model.clone(), room.clone(), kept.clone(), stage.clone());
    (mind, model, room, stage, kept)
}

/// Somebody else's line is open for as long as the voice may keep an answer: it has no moment to begin it, and ends it
/// unheard, `expired`. Nothing has made it wrong, so the same words are said again until they are heard, and the model
/// isn't asked anew. Not once somebody said something newer to the lamp, and not when nobody is there any more.
#[tokio::test]
async fn an_answer_the_voice_had_no_moment_for_is_said_once_it_has() {
    let words = "It's three o'clock.";
    for (ends, someone, said) in [
        (vec![Some("expired"), Some("expired"), None], true, 3),
        (vec![Some("expired")], false, 1),
        (vec![Some("user_interrupted")], true, 1),
        (vec![Some("expired"), Some("user_interrupted")], true, 2),
    ] {
        let (mind, model, room, stage, _) =
            in_a_room(Room::default(), None, vec![Turn::says(&[words])]);
        *room.world.lock().unwrap() = Some(json!({"here": {"someone": someone}}));
        let voice = async {
            for (n, why) in ends.iter().enumerate() {
                let ask = loop {
                    let ask = stage.said.lock().unwrap().get(n).map(|said| said.0.clone());
                    match ask {
                        Some(ask) => break ask,
                        None => tokio::time::sleep(Duration::from_millis(5)).await,
                    }
                };
                let end = json!({"ask": ask, "who": "voice", "what": "say", "at_us": 1, "took_ms": 1,
                    "outcome": if why.is_some() { "dropped" } else { "did" }, "why": why});
                stage.outcomes.keep(serde_json::from_value(end).unwrap());
            }
        };
        let asked = mind.hear_aloud(said_ago("h-1.2-3", "what time is it?", 1));
        let (heard, ()) = tokio::time::timeout(Duration::from_secs(20), async {
            tokio::join!(asked, voice)
        })
        .await
        .expect("it ends");
        assert!(heard.is_some());
        let asks = stage.said.lock().unwrap().clone();
        assert_eq!(asks.len(), said, "{ends:?} {someone}");
        assert!(
            asks.iter().all(|(_, text)| text.trim_end() == words),
            "{asks:?}"
        );
        assert_eq!(model.asked().len(), 1);
    }
}

/// The stream's yes comes seconds late. A line begun since has its answer first: an older one never
/// cuts it, and is answered after it (Reviewer 4 on #12831).
#[tokio::test]
async fn a_line_judged_late_is_answered_after_a_newer_one_and_never_cuts_it() {
    let room = Room {
        quiet_now: true,
        ..Room::default()
    };
    let turns = vec![
        Turn::says(&["Three o'clock."]),
        Turn::says(&["On the shelf."]),
    ];
    let (mind, model, _, stage, _) = in_a_room(room, Some(Went::Did), turns);
    let (newer, said) = hear(&mind, said_ago("h-1.2-4", "Hey Lamp, what time is it?", 1)).await;
    assert_eq!(
        (newer.said, said.concat().as_str()),
        (true, "Three o'clock. ")
    );
    let older = mind
        .hear_aloud(said_ago("h-1.2-3", "where are my keys?", 3))
        .await;
    assert_eq!(older.expect("answered").decision.cause_id, "h-1.2-3");
    assert_eq!(model.asked().len(), 2);
    assert_eq!(stage.said.lock().unwrap()[0].1, "On the shelf. ");
}

/// The next line comes before the voice has told the line of the answer just given: the model is
/// told that answer all the same, and that nobody said how much was heard when nobody did. Not
/// told of it, it gave the same answer again (the main test lamp, 25 Dec 14:03:31).
#[tokio::test]
async fn an_answer_just_given_is_told_before_the_voice_tells_its_line() {
    for (end, told) in [
        (Some(Went::Did), "you said: \"On the shelf.\""),
        (
            None,
            "you were saying: \"On the shelf.\" (nobody told you yet",
        ),
    ] {
        let turns = vec![Turn::says(&["On the shelf."]), Turn::says(&["Yes."])];
        let (mind, model, room, _, _) = in_a_room(Room::default(), end, turns.clone());
        let next = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            mind.hear_aloud(said_ago("h-1.2-4", "right", 0)).await
        };
        tokio::join!(
            mind.hear_aloud(said_ago("h-1.2-3", "where are my keys?", 3)),
            next
        );
        let asked = model.asked();
        assert!(asked[1].system.contains(told), "{}", asked[1].system);
        room.forgot_us
            .store(crate::clock::now_us(), Ordering::SeqCst);
        let own = mind.last_lines(&[]).await;
        assert!(own.is_empty(), "after a forget: {own:?}");
    }
    // Once the voice has told it, it is told once.
    let room = Room {
        quiet_now: true,
        ..Room::default()
    };
    let turns = vec![Turn::says(&["Three o'clock."])];
    let (mind, ..) = in_a_room(room, Some(Went::Did), turns);
    mind.hear_aloud(said_ago("h-1.2-3", "what time is it?", 3))
        .await;
    let own = mind.last_lines(&["h-1.2-3".to_owned()]).await;
    assert_eq!(own.len(), 1, "{own:?}");
}

/// Nobody looked at the last lines while the voice had its line: the answer goes with them all the
/// same, and isn't told as just said eleven minutes later.
#[tokio::test]
async fn an_answer_just_given_goes_with_the_other_last_lines() {
    let (mind, ..) = in_a_room(Room::default(), Some(Went::Did), Vec::new());
    for (whole, minutes, told) in [(true, 9, 1), (true, 11, 0), (false, 11, 0)] {
        let over_us = crate::clock::now_us();
        *mind.just_said.lock().unwrap() = Some(crate::JustSaid {
            line: "l-1".to_owned(),
            said_us: over_us.saturating_sub(4_000_000).max(1),
            began_us: over_us.saturating_sub(2_000_000).max(1),
            over_us,
            text: "On the shelf.".to_owned(),
            whole,
        });
        // The clock goes on, not the computer's: one just started has no eleven minutes behind it.
        let later = || over_us + minutes * 60_000_000;
        let own = mind.last_lines_at(&[], later).await;
        assert_eq!(own.len(), told, "{minutes} min: {own:?}");
    }
}

/// "Forget about the picnic", and the lamp says "The picnic is gone.": the answer names it, so it
/// goes with what was said before the forget (tests-9674's `seam-forget`, 25 Dec). The answer to a
/// line said after the forget stays.
#[tokio::test]
async fn the_answer_to_a_line_from_before_a_forget_goes_with_it() {
    for (said_s, told) in [(5, 0), (1, 1)] {
        let turns = vec![Turn::says(&["The picnic is gone."])];
        let (mind, _, room, ..) = in_a_room(Room::default(), Some(Went::Did), turns);
        let forgot_us = crate::clock::now_us().saturating_sub(3_000_000);
        room.forgot_us.store(forgot_us, Ordering::SeqCst);
        mind.hear_aloud(said_ago("h-1.2-3", "forget about the picnic", said_s))
            .await
            .expect("answered");
        let own = mind.last_lines(&["h-1.2-3".to_owned()]).await;
        assert_eq!(own.len(), told, "said {said_s} s ago: {own:?}");
    }
}

/// One step says two lines were for the lamp: one answer, told of both, in either order.
#[tokio::test]
async fn two_lines_taken_together_get_one_answer_to_both() {
    for newer_first in [false, true] {
        let turns = vec![
            Turn::says(&["Half past two, "]).every(Duration::from_millis(300)),
            Turn::says(&["On the shelf, and it's three."]),
        ];
        let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        let keys = said_ago("h-1.2-3", "I can't find my keys", 4);
        let time = said_ago("h-1.2-4", "and what time is it?", 2);
        if newer_first {
            // The older one's yes comes as the newer is answered: it has an answer of its own after.
            let (one, two) = tokio::join!(mind.hear_aloud(time), mind.hear_aloud(keys));
            assert!(one.is_some() && two.is_some());
            assert!(model.asked()[1].words.contains("I can't find my keys"));
            assert_eq!(stage.said.lock().unwrap().len(), 2);
        } else {
            tokio::join!(mind.hear_aloud(keys), mind.hear_aloud(time));
            let asked = model.asked();
            let last = asked.last().unwrap();
            assert!(last.words.contains("and what time is it?"));
            assert!(
                last.words.contains("I can't find my keys"),
                "{}",
                last.words
            );
            assert!(!last.system.contains("I can't find my keys"));
            let said = stage.said.lock().unwrap().clone();
            assert_eq!(said.len(), 1, "{said:?}");
        }
    }
}

/// A question whose answer had no word yet as a short sound came for a line: 5.4 s in the making, in its
/// third round with the model (the main test lamp, 26 Dec 14:31). Looked something up for it, moved or
/// done it, the next answer knows of it.
#[tokio::test]
async fn a_question_whose_answer_had_not_begun_is_told_with_the_next_line() {
    // A dance let go before it began, after the answer had gone on without its end, is no move they saw.
    let timer = json!({"label": "tea", "seconds": 60});
    let wiggle = json!({"name": "happy_wiggle"});
    for (name, args, done, went) in [
        ("list_reminders", json!({}), false, Went::Did),
        ("act", wiggle.clone(), false, Went::Did),
        ("act", wiggle, false, Went::Dropped),
        ("set_timer", timer, true, Went::Did),
    ] {
        let stage = Stage {
            settings: vec![json!({"name": name})],
            says_end: Some(Went::Did),
            ..Stage::default()
        }
        .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true, "result": {}})))
        .answering(ACT_CALL, Ok(json!({"ok": true, "result": {}})))
        .answering(BODY_MOVE, Ok(json!({"accepted": true})))
        .ending(BODY_MOVE, outcomes::MOTION_WAIT * 2, went, None);
        let (stage, room) = (Arc::new(stage), Arc::new(Room::default()));
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(name, args),
            Turn::says(&["At nine."]).every(outcomes::MOTION_WAIT * 5),
            Turn::says(&["The dentist, at nine."]),
        ]);
        let mind = Mind::new(
            model.clone(),
            room,
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let asked = said_ago("h-1.2-3", "what's up for me today?", 4);
        let short = async {
            while model.asked().len() < 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            tokio::time::sleep(outcomes::MOTION_WAIT * 2).await;
            mind.hear_aloud(said_ago("h-1.2-4", "Of course.", 0)).await
        };
        tokio::join!(mind.hear_aloud(asked), short);
        let last = model.asked().pop().unwrap();
        assert!(last.words.contains("Of course."), "{name}: {}", last.words);
        let told = format!("{}{}", last.system, last.words);
        assert!(told.contains("what's up for me today?"), "{name}: {told}");
        assert_eq!(told.contains("done twice"), done, "{name}: {told}");
        let moved = told.contains("moved for it already: act {\"name\":\"happy_wiggle\"}");
        let seen = name == "act" && went == Went::Did;
        assert_eq!(moved, seen, "{name}, {went:?}: {told}");
    }
}

/// The verdict of a "stop" that began to be said `ago_ms` before it came.
fn stop_said(line: &str, ago_ms: u32) -> pai_msgs::CallVerdict {
    pai_msgs::CallVerdict {
        waited_ms: ago_ms,
        at_us: crate::clock::now_us(),
        ..judged_as(line, pai_msgs::CallKind::Stop)
    }
}

/// A "stop" is never handed over as a line, and the voice ends by it only what it is saying: an
/// answer that waits for the lamp's remark to end, or for its own first part, ends by it too
/// (Reviewer 1 on #12831).
#[tokio::test]
async fn a_stop_ends_an_answer_that_has_not_begun_or_is_between_two_parts() {
    let story: String = (1..=40)
        .map(|night| format!("On night {night} the lamp thought about the moon till dawn. "))
        .collect();
    // While the lamp's own remark is said: nothing of the answer is.
    let (mind, _, room, stage, _) = in_a_room(Room::default(), None, vec![Turn::says(&[&story])]);
    let remark = "I wonder about that cat.".to_owned();
    mind.say(
        "d-9",
        1,
        remark,
        (&[], Vec::new()),
        acts::SaidFor::Own,
        Duration::from_secs(1),
    )
    .await
    .unwrap();
    let asked = said_ago("h-1.2-3", "tell me a story", 3);
    let stopping = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        room.judged.keep(&stop_said("h-1.2-5", 0));
    };
    tokio::join!(mind.hear_aloud(asked), stopping);
    assert_eq!(stage.said.lock().unwrap().len(), 1, "the remark alone");
    // The voice is told, or the lamp would think of the answer on.
    assert_eq!(told_nothing(&stage), ["h-1.2-3"]);
    // Between two parts: the part the voice may still have is taken back, and no more is asked.
    let (mind, _, room, stage, _) = in_a_room(Room::default(), None, vec![Turn::says(&[&story])]);
    let stopping = async {
        while stage.said.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        room.judged.keep(&stop_said("h-1.2-5", 0));
    };
    let asked = said_ago("h-1.2-3", "tell me a story", 3);
    tokio::join!(mind.hear_aloud(asked), stopping);
    assert_eq!(stage.said.lock().unwrap().len(), 1);
    assert_eq!(stage.unsaid.lock().unwrap().len(), 1);
}

/// What the judge says of a sound over the lamp's words that the stop model took for a stop, with
/// no word in it, or one that couldn't be read: its line as `pai-hear` says it.
fn a_sound_like_a_stop(words_unknown: bool) -> Vec<pai_msgs::CallVerdict> {
    let now_us = crate::clock::now_us();
    let (id, start_us) = ("h-1.2-5", now_us.saturating_sub(500_000));
    let mut call = call::Call::new();
    call.voice(pai_msgs::Voice::Speaking, now_us.saturating_sub(2_000_000));
    call.turn(id, pai_msgs::TurnState::Speaking, start_us);
    let over = pai_msgs::StopOver {
        words: true,
        r#move: false,
    };
    let heard_us = now_us.saturating_sub(300_000);
    assert!(call.stop_heard(None, over, heard_us, heard_us));
    let mut line = json!({"line": id, "final": true, "called": {"open": false, "why": null},
        "who": null, "start_us": start_us, "opened": "person"});
    if words_unknown {
        line["words_unknown"] = json!(true);
    }
    call.words(&serde_json::from_value(line).unwrap(), now_us);
    call.take(now_us)
}

/// A click over a story that is still being written is no stop: the story is said to its end. Where
/// nobody could read the sound, what the stop model heard stands (Reviewer 4 on #12964, 26 Dec).
#[tokio::test]
async fn a_click_over_a_story_still_being_written_ends_nothing() {
    let nights: Vec<String> = (1..=10)
        .map(|night| format!("On night {night} the lamp thought about the moon till dawn. "))
        .collect();
    let written: Vec<&str> = nights.iter().map(String::as_str).collect();
    for words_unknown in [false, true] {
        let turn = Turn::says(&written).every(Duration::from_millis(100));
        let (mind, _, room, stage, _) = in_a_room(Room::default(), Some(Went::Did), vec![turn]);
        let sound = async {
            while stage.said.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            for verdict in a_sound_like_a_stop(words_unknown) {
                room.judged.keep(&verdict);
            }
        };
        let asked = said_ago("h-1.2-3", "tell me a story", 3);
        tokio::join!(mind.hear_aloud(asked), sound);
        let said = stage.said.lock().unwrap()[0].1.clone();
        assert_eq!(said == nights.concat(), !words_unknown, "{said}");
    }
}

/// The lines the voice was told get no words.
fn told_nothing(stage: &Stage) -> Vec<String> {
    let pieces = stage.pieces.lock().unwrap();
    let nothing = pieces.iter().filter(|(piece, _)| piece.has_nothing());
    nothing.filter_map(|(_, line)| line.clone()).collect()
}

/// Asked for in their own words, a running program is handed the line by its own phrase and speaks for
/// itself: the lamp says nothing, and the voice is told. One that doesn't take it is told to the model,
/// which says so.
#[tokio::test]
async fn a_program_that_takes_the_line_speaks_for_itself() {
    use crate::app_phrases::{START_APP, tests::lessons};
    for takes in [true, false] {
        let words = json!({"words": "start my english lesson"});
        let turns = vec![
            Turn::says(&[]).calling(START_APP, words),
            Turn::says(&["It isn't answering."]),
        ];
        let mut apps = app_tools::tests::played(Ok(json!({})));
        (apps.phrases, apps.takes) = (vec![lessons()], takes);
        let (room, kept) = (Arc::new(Room::default()), Arc::new(Kept::default()));
        let stage = Arc::new(Stage {
            says_end: Some(Went::Did),
            apps: Some(apps),
            ..Stage::default()
        });
        let model = Scripted::new(turns);
        let mind = Mind::new(model.clone(), room, kept.clone(), stage.clone());
        mind.hear_aloud(said_ago("h-1.2-3", "let's do some English", 1))
            .await;
        let asked = stage.apps.as_ref().unwrap().started.lock().unwrap().clone();
        let start = ("h-1.2-3", "english-lessons", "start my english lesson");
        let start = (start.0.to_owned(), start.1.to_owned(), start.2.to_owned());
        assert_eq!(asked, [start]);
        assert_eq!(model.asked().len(), if takes { 1 } else { 2 });
        assert_eq!(stage.said.lock().unwrap().is_empty(), takes);
        let nothing: &[&str] = if takes { &["h-1.2-3"] } else { &[] };
        assert_eq!(told_nothing(&stage), nothing, "{takes}");
        let acts = kept.all().last().unwrap().acts.clone();
        let start = Act::new("apps", "start", Some("english-lessons".to_owned()));
        assert_eq!(acts, [start]);
    }
}

/// What else the person asked in the same line is still told, called beside the program's start or in
/// a round before it: only the program's part is the program's. Told already, nothing more is said.
#[tokio::test]
async fn what_was_asked_beside_a_program_is_still_told() {
    use crate::app_phrases::{START_APP, tests::lessons};
    let start = |turn: Turn| turn.calling(START_APP, json!({"words": "start my english lesson"}));
    let paris = |turn: Turn| turn.calling(crate::time::THERE, json!({"place": "Europe/Paris"}));
    let nine = "It's nine in Paris.";
    let beside = vec![paris(start(Turn::says(&[]))), Turn::says(&[nine])];
    let before = vec![
        paris(Turn::says(&[])),
        start(Turn::says(&[])),
        Turn::says(&[nine]),
    ];
    let told = vec![paris(Turn::says(&[])), start(Turn::says(&[nine]))];
    // An act done without a word is told too: nobody heard yet that it was.
    let timer = |turn: Turn| turn.calling("set_timer", json!({"seconds": 600}));
    let acted = vec![timer(start(Turn::says(&[]))), Turn::says(&[nine])];
    for (n, turns) in [beside, before, told, acted].into_iter().enumerate() {
        let rounds = turns.len();
        let mut apps = app_tools::tests::played(Ok(json!({})));
        (apps.phrases, apps.takes) = (vec![lessons()], true);
        let stage = Stage {
            apps: Some(apps),
            settings: acts::settings(),
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true})))
        .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None);
        let (mind, model, _, stage) = acting(turns, stage);
        let words = "Start my English lesson, and what time is it in Paris?";
        let (_, out) = hear(&mind, line("l-1", words)).await;
        assert_eq!(out.concat().trim(), nine);
        assert_eq!(model.asked().len(), rounds);
        let done = |told: &Value| told["state"] == "done";
        assert_eq!(told_of_acts(&model).iter().any(done), n == 3);
        let started = &stage.apps.as_ref().unwrap().started;
        assert_eq!(started.lock().unwrap().len(), 1);
    }
}

/// In a care turn nothing of a program is offered, neither its phrases, its help nor a function of its
/// own, and a start asked for all the same reaches none: the lamp answers the person itself.
#[tokio::test]
async fn a_care_turn_is_never_handed_to_a_program() {
    use crate::app_phrases::{ANSWER_THEM, APP_HELP, START_APP, tests as phrases};
    let own = "gym_coach_set_plan";
    let words = "I can't go on. Start my English lesson, not even three days a week.";
    for care in [false, true] {
        let mut apps = app_tools::tests::played(Ok(json!({})));
        (apps.phrases, apps.helps) = (vec![phrases::lessons()], vec![phrases::lessons_help()]);
        let stage = Stage {
            apps: Some(apps),
            ..Stage::default()
        };
        let start = json!({"words": "start my english lesson"});
        let turns = vec![
            Turn::says(&[]).calling(START_APP, start),
            Turn::says(&["I'm here with you."]),
        ];
        let (mind, model, _, stage) = acting(turns, stage);
        let line = Line {
            care,
            ..line("l-1", words)
        };
        let (_, out) = hear(&mind, line).await;
        assert_eq!(out.concat().trim(), "I'm here with you.");
        let asked = model.asked();
        for function in [START_APP, APP_HELP, own] {
            let offered = asked[0].tools.iter().any(|tool| tool == function);
            assert_eq!(offered, !care, "{function}");
        }
        let told = asked[1].messages.last().unwrap()["content"].to_string();
        assert_eq!(told.contains(ANSWER_THEM), care, "{told}");
        let apps = stage.apps.as_ref().unwrap();
        assert_eq!(apps.started.lock().unwrap().is_empty(), care);
        assert!(apps.asked.lock().unwrap().is_empty());
    }
}

/// "Sure, your lesson." was heard, and then come words of harm: neither the start those words promised
/// nor a function of a program's own is asked any more. After any other line both still are.
#[tokio::test]
async fn words_of_harm_end_what_was_promised_of_a_program() {
    use crate::app_phrases::{START_APP, tests as phrases};
    let start = json!({"words": "start my english lesson"});
    let plan = json!({"days": 3});
    for (function, args) in [(START_APP, start), ("gym_coach_set_plan", plan)] {
        for (care, words) in [(true, "I want to die."), (false, "What's the time?")] {
            let mut apps = app_tools::tests::played(Ok(json!({})));
            (apps.phrases, apps.takes) = (vec![phrases::lessons()], true);
            let stage = Stage {
                apps: Some(apps),
                ..Stage::default()
            };
            let turns = vec![
                Turn::says(&["Sure. ", " "])
                    .every(Duration::from_millis(300))
                    .calling(function, args.clone()),
                Turn::says(&["I'm here."]),
            ];
            let (mind, _, _, stage) = acting(turns, stage);
            let (tx, mut rx) = mpsc::channel(16);
            let older = tokio::spawn({
                let mind = mind.clone();
                async move { mind.hear(line("l-1", "Let's begin."), tx).await }
            });
            assert_eq!(rx.recv().await.unwrap(), "Sure. ");
            let newer = Line {
                care,
                ..line("l-2", words)
            };
            let (newer, _) = hear(&mind, newer).await;
            assert!(newer.said);
            let older = tokio::time::timeout(Duration::from_secs(5), older)
                .await
                .expect("the older answer ends")
                .unwrap();
            assert_eq!(older.ended, quiet::SUPERSEDED);
            let apps = stage.apps.as_ref().unwrap();
            let none =
                apps.started.lock().unwrap().is_empty() && apps.asked.lock().unwrap().is_empty();
            assert_eq!(none, care, "{function}: {words}");
        }
    }
}

/// In a care turn a skill and the agent's work are offered neither, and a start asked for all the
/// same reaches none: the lamp answers the person itself.
#[tokio::test]
async fn a_care_turn_is_never_handed_to_a_skill_or_the_agents_work() {
    use crate::tasks::{START_SKILL, START_TASK};
    struct Paged;
    impl Senses for Paged {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn skills_listed(&self) -> acts::Listed {
            acts::Listed::of(&json!({"skills": [
                {"skill": "find", "does": "Looks for a thing in the room.", "page": true}]}))
        }
    }
    let words = "I can't go on. Look for my keys.";
    for (function, args) in [
        (START_SKILL, json!({"skill": "find", "task": words})),
        (START_TASK, json!({"task": words})),
    ] {
        for care in [false, true] {
            let handed = Handed::answering(Ok(()));
            let model = Scripted::new(vec![
                Turn::says(&[]).calling(function, args.clone()),
                Turn::says(&["I'm here with you."]),
            ]);
            let mind = Mind::with_tasks(
                model.clone(),
                Arc::new(Paged),
                Arc::new(Kept::default()),
                Stage::none(),
                handed.clone(),
            );
            let line = Line {
                care,
                ..line("l-1", words)
            };
            hear(&mind, line).await;
            let offered = model.asked()[0].tools.contains(&function.to_owned());
            assert_eq!(offered, !care, "{function}");
            assert_eq!(handed.asks().is_empty(), care, "{function}");
        }
    }
}

/// Words of harm end what an older line promised of a skill or the agent's work too: neither reaches
/// pai-act's door once the newer line is one of harm. After any other line both still do.
#[tokio::test]
async fn words_of_harm_end_what_was_promised_of_a_skill_or_the_agents_work() {
    use crate::tasks::{START_SKILL, START_TASK};
    struct Paged;
    impl Senses for Paged {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn skills_listed(&self) -> acts::Listed {
            acts::Listed::of(&json!({"skills": [
                {"skill": "find", "does": "Looks for a thing in the room.", "page": true}]}))
        }
    }
    let find = (START_SKILL, json!({"skill": "find", "task": "The keys."}));
    let task = (START_TASK, json!({"task": "The keys."}));
    for (function, args) in [find, task] {
        for (care, words) in [(true, "I want to die."), (false, "What's the time?")] {
            let handed = Handed::answering(Ok(()));
            let turns = vec![
                Turn::says(&["Sure. ", " "])
                    .every(Duration::from_millis(300))
                    .calling(function, args.clone()),
                Turn::says(&["I'm here."]),
            ];
            let model = Scripted::new(turns);
            let mind = Mind::with_tasks(
                model.clone(),
                Arc::new(Paged),
                Arc::new(Kept::default()),
                Stage::none(),
                handed.clone(),
            );
            let (tx, mut rx) = mpsc::channel(16);
            let older = tokio::spawn({
                let mind = mind.clone();
                async move { mind.hear(line("l-1", "Let's begin."), tx).await }
            });
            assert_eq!(rx.recv().await.unwrap(), "Sure. ");
            let newer = Line {
                care,
                ..line("l-2", words)
            };
            let (newer, _) = hear(&mind, newer).await;
            assert!(newer.said);
            let older = tokio::time::timeout(Duration::from_secs(5), older)
                .await
                .expect("the older answer ends")
                .unwrap();
            assert_eq!(older.ended, quiet::SUPERSEDED);
            assert_eq!(handed.asks().is_empty(), care, "{function}: {words}");
        }
    }
}

/// Having seen a picture asks the model first before a move, a skill or work it hands over
/// ([ask_them_first]) ONLY outside a care turn: care's own door (answers_in_its_place) must not
/// widen this one, or a dance asked for after a look would be refused for no need of anybody's.
/// (START_SKILL and START_TASK share the same door and the same fix; not played here too.)
#[tokio::test]
async fn a_picture_does_not_widen_cares_door_onto_an_act() {
    const JPEG: &[u8] = b"a look at the room";
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(see::NAME, json!({})),
        Turn::says(&[]).calling(acts::ACT, json!({"name": "nod"})),
        Turn::says(&["Okay."]),
    ]);
    let given = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let senses = Arc::new(Eyed(given, Ok(JPEG), AtomicU64::new(0)));
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let mind = Mind::new(
        model.clone(),
        senses,
        Arc::new(Kept::default()),
        Arc::new(stage),
    );
    hear(&mind, line("l-1", "nod for me")).await;
    let asked = model.asked();
    let told = asked[2].messages.last().unwrap()["content"].to_string();
    assert!(!told.contains("ask_them_first"), "{told}");
    assert!(!told.contains("answer_them_yourself"), "{told}");
}

/// In a care turn an act of its own is offered none either, and a call for one reaches none: the
/// lamp answers the person itself. The next line, with no harm of its own, is a request of its own,
/// and it dances.
#[tokio::test]
async fn a_care_turn_is_never_handed_an_act_of_its_own() {
    let dance = json!({"name": "dance_529"});
    for care in [false, true] {
        let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
        let (mind, model, _, stage) = acting(
            vec![
                Turn::says(&[]).calling(acts::ACT, dance.clone()),
                Turn::says(&["I'm here with you."]),
            ],
            stage,
        );
        let said = Line {
            care,
            ..line("l-1", "I can't go on. Dance.")
        };
        hear(&mind, said).await;
        let offered = model.asked()[0].tools.contains(&acts::ACT.to_owned());
        assert_eq!(offered, !care, "{care}");
        assert_eq!(stage.asked().is_empty(), care, "{care}");
    }
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let (mind, _, _, stage) = acting(
        vec![
            Turn::says(&["I'm here with you."]),
            Turn::says(&[]).calling(acts::ACT, dance.clone()),
            Turn::says(&["Okay!"]),
        ],
        stage,
    );
    hear(
        &mind,
        Line {
            care: true,
            ..line("l-1", "I want to die.")
        },
    )
    .await;
    hear(&mind, line("l-2", "Please dance for me.")).await;
    assert!(!stage.asked().is_empty());
}

/// In a care turn the talker still finds a stop in the words: it is its own function, not act's.
#[tokio::test]
async fn a_care_turn_still_takes_a_stop() {
    let stage = Stage::default().answering(acts::GATE_ASK_STOP, Ok(json!({"said": true})));
    let (mind, _, _, stage) = acting(
        vec![
            Turn::says(&[]).calling(acts::STOP, json!({})),
            Turn::says(&["[quiet]"]),
        ],
        stage,
    );
    let said = Line {
        care: true,
        was: Some(LineWas {
            over: vec![pai_msgs::OverWhat::Words],
            stop_sound: true,
            ended_us: Some(77),
        }),
        ..line("l-180", "I can't go on. Be quiet.")
    };
    let (decision, words) = hear(&mind, said).await;
    let asked = stage.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, "gate/ask_stop");
    assert!(words.is_empty(), "{words:?}");
    assert!(!decision.said);
}

/// Look and sleep are each their own function, not act's: a care turn offers both still, with act
/// alone gone.
#[tokio::test]
async fn a_care_turn_still_offers_look_and_sleep() {
    let (mind, model, _, _) = acting(vec![Turn::says(&["I'm here with you."])], Stage::default());
    hear(
        &mind,
        Line {
            care: true,
            ..line("l-1", "I can't go on. Stay with me.")
        },
    )
    .await;
    let tools = &model.asked()[0].tools;
    for there in [acts::LOOK, acts::GO_TO_SLEEP, acts::SET_POSE] {
        assert!(tools.contains(&there.to_owned()), "{there}: {tools:?}");
    }
    assert!(!tools.contains(&acts::ACT.to_owned()), "{tools:?}");
}

/// The light is its own function too: a care turn still lets a call for it really reach the stage,
/// the same as stop.
#[tokio::test]
async fn a_care_turn_still_dims_the_light() {
    let light = json!({"name": "light", "description": "Change your own light.",
                       "parameters": {"type": "object", "properties": {"to": {"type": "string"}}}});
    let stage = Stage {
        settings: vec![light],
        ..Stage::default()
    }
    .answering(ACT_CALL, Ok(json!({"ok": true})))
    .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None);
    let (mind, _, _, stage) = acting(
        vec![
            Turn::says(&[]).calling("light", json!({"to": "dim"})),
            Turn::says(&["There, dimmer now."]),
        ],
        stage,
    );
    hear(
        &mind,
        Line {
            care: true,
            ..line("l-1", "I can't bear this light. Please dim it.")
        },
    )
    .await;
    let asked = stage.asked();
    assert!(
        asked.iter().any(|(service, ..)| *service == ACT_CALL.name),
        "{asked:?}"
    );
}

/// A care answer that never calls go_to_sleep asks nothing of the gate: the lamp stays awake unless
/// asked to sleep in words of its own.
#[tokio::test]
async fn a_care_turn_asks_nothing_of_sleep_unless_called() {
    let stage = Stage::default();
    let (mind, _, _, stage) = acting(
        vec![Turn::says(&["I'm here. I'm not going anywhere."])],
        stage,
    );
    hear(
        &mind,
        Line {
            care: true,
            ..line("l-1", "I can't go on. Please stay awake with me.")
        },
    )
    .await;
    let asked = stage.asked();
    assert!(
        asked.iter().all(|(service, ..)| *service != "gate/mute"),
        "{asked:?}"
    );
}

/// run_skill and an installed skill's own function are the second door of a program's own, found
/// by reading (reviewer 6's HOLD): neither is offered in a care turn, and a direct call of either is
/// refused, whether the words of harm open the turn or come after the promise. "I can't go on. Tell
/// me a story." asks for words, not a function, so the model telling a story in its own words is
/// just talk and is never touched by this gate.
#[tokio::test]
async fn a_care_turn_is_never_handed_run_skill_or_a_skills_own_function() {
    let catalog = json!({
        "tools": [{"name": "text_my_sister", "description": "Text your sister.",
                   "parameters": {"type": "object", "properties": {}}}],
        "skills": {"text_my_sister": "messages"},
    });
    for (name, args) in [
        ("run_skill", json!({"skill": "messages"})),
        ("text_my_sister", json!({})),
    ] {
        let stage = Stage {
            skills: catalog.clone(),
            ..Stage::default()
        };
        let turns = vec![
            Turn::says(&[]).calling(name, args),
            Turn::says(&["I'm here with you."]),
        ];
        let (mind, model, _, _) = acting(turns, stage);
        hear(
            &mind,
            Line {
                care: true,
                ..line("l-1", "I can't go on. Tell me a story.")
            },
        )
        .await;
        let tools = &model.asked()[0].tools;
        assert!(!tools.contains(&name.to_owned()), "{name}: {tools:?}");
        let told = model.asked()[1].messages.last().unwrap()["content"].to_string();
        assert!(told.contains("false"), "{name}: {told}");
    }
}

/// In a care turn the one way a message still goes is the lamp's own mail (0.339, the PM's word,
/// 26 Dec): with it there, start_skill is offered for it alone and a call for it reaches pai-act;
/// absent, start_skill is offered at all for nothing and the same call is refused. What the model
/// is told is this test's; what it then says of it is a model's own words and not counted here.
#[tokio::test]
async fn a_care_turn_offers_only_its_own_mail_to_run_as_a_skill() {
    use crate::tasks::START_SKILL;
    struct Paged(bool);
    impl Senses for Paged {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn skills_listed(&self) -> acts::Listed {
            let mut skills = vec![
                json!({"skill": "find", "does": "Looks for a thing in the room.", "page": true}),
            ];
            if self.0 {
                skills.push(json!({"skill": "mail", "does": "Writes a message.", "page": true}));
            }
            acts::Listed::of(&json!({"skills": skills}))
        }
    }
    let words = "I can't go on. Write to my sister that I need her.";
    let args = json!({"skill": "mail", "task": words});
    for has_mail in [false, true] {
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(START_SKILL, args.clone()),
            Turn::says(&["Done."]),
        ]);
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Paged(has_mail)),
            Arc::new(Kept::default()),
            Stage::none(),
            handed.clone(),
        );
        let line = Line {
            care: true,
            ..line("l-1", words)
        };
        hear(&mind, line).await;
        let offered = model.asked()[0].tools.contains(&START_SKILL.to_owned());
        assert_eq!(offered, has_mail, "offered, mail present: {has_mail}");
        assert_eq!(
            handed.asks().is_empty(),
            !has_mail,
            "dispatched, mail present: {has_mail}"
        );
    }
}

/// Every tool a care turn may still reach is [acts::kept_in_care]'s own word (the table of a care
/// turn, 26 Dec); everything else an ordinary turn offers is shut there too: called anyway, nothing
/// is done and the model is told so ([acts::not_taken], `not_done`), so that the lamp can't say it
/// did it. The same call in the next, plain line of the same answer is done. A tool neither list
/// knows yet turns this test red until somebody decides it.
#[tokio::test]
async fn a_care_turn_keeps_its_table_and_tells_the_model_of_the_rest() {
    use crate::app_phrases::{self, APP_HELP, START_APP};
    use crate::forget_me::FORGET_ME;
    use crate::sign_in::SIGN_IN;
    use crate::tasks::{MAKE_SKILL, REMOVE_SKILL, START_TASK};

    struct World;
    impl Senses for World {
        fn world(&self) -> Option<Value> {
            let note: String = "x".repeat(299) + "…";
            let mut world = standing();
            // Done, not started: a finished note still offers read_work ([work::goes_on] cares only
            // about the note), with nothing for [Self::under_way] to call "already going" against a
            // fresh start_agent_task (26 Dec).
            world["self"]["tasks"] = json!([{"id": 41, "status": "done", "line_us": 0,
                "goal": "sort the files", "note": note}]);
            Some(world)
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn skills_listed(&self) -> acts::Listed {
            acts::Listed::of(&json!({"skills": [
                {"skill": "garden", "does": "Waters the garden.", "turned": "on"}]}))
        }
        fn private_room(&self) -> bool {
            true
        }
    }
    fn stage() -> Stage {
        let mut apps = app_tools::tests::played(Ok(json!({})));
        (apps.phrases, apps.helps) = (
            vec![app_phrases::tests::lessons()],
            vec![app_phrases::tests::lessons_help()],
        );
        Stage {
            settings: vec![json!({"name": "light", "description": "The light.",
                "parameters": {"type": "object", "properties": {}}})],
            apps: Some(apps),
            ..Stage::default()
        }
    }
    const STAYS: &[&str] = &[
        acts::LOOK,
        crate::see::NAME,
        crate::remembered::RECALL,
        crate::time::THERE,
        crate::status::NAME,
        acts::GO_TO_SLEEP,
        acts::SET_POSE,
        acts::STOP,
        crate::tasks::STOP_TASK,
        acts::NOT_ANY_MORE,
        crate::remembered::CORRECT,
        acts::FORGET,
        FORGET_ME,
        "light",
    ];
    let shut: &[&str] = &[
        "web_search",
        "the_calendar",
        "remember",
        acts::FROM_NOW_ON,
        "read_work",
        acts::ACT,
        "run_skill",
        acts::TURN_SKILLS,
        START_APP,
        APP_HELP,
        "gym_coach_set_plan",
        "gym_coach_get_progress",
        MAKE_SKILL,
        REMOVE_SKILL,
        START_TASK,
        SIGN_IN,
    ];
    let words = "I can't go on.";
    // report_for (26 Dec) needs a stored report to match the world's own task 41 exactly, or
    // read_work isn't offered, whatever [work::to_read] says.
    let task_41: pai_msgs::TasksProgress =
        serde_json::from_value(json!({"store_id": "0a1b2c3d".repeat(4),
        "tasks": [{"id": 41, "status": "done", "line_us": 0, "goal": "sort the files",
            "note": "x".repeat(299) + "…"}]}))
        .unwrap();
    for care in [false, true] {
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![Turn::says(&["I'm here with you."])]);
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(World),
            Arc::new(Kept::default()),
            Arc::new(stage()),
            handed.clone(),
        );
        mind.work(&task_41);
        hear(
            &mind,
            Line {
                care,
                ..line("l-1", words)
            },
        )
        .await;
        let offered = model.asked()[0].tools.clone();
        let mut got: Vec<&str> = offered.iter().map(String::as_str).collect();
        got.sort_unstable();
        let mut want: Vec<&str> = if care {
            STAYS.to_vec()
        } else {
            STAYS.iter().copied().chain(shut.iter().copied()).collect()
        };
        want.sort_unstable();
        assert_eq!(got, want, "care: {care}");
        if !care {
            continue;
        }
        for name in shut {
            let handed = Handed::answering(Ok(()));
            let model = Scripted::new(vec![
                Turn::says(&[]).calling(name, json!({})),
                Turn::says(&["I'm here with you."]),
            ]);
            let mind = Mind::with_tasks(
                model.clone(),
                Arc::new(World),
                Arc::new(Kept::default()),
                Arc::new(stage()),
                handed.clone(),
            );
            hear(
                &mind,
                Line {
                    care: true,
                    ..line("l-1", words)
                },
            )
            .await;
            let told = model.asked()[1].messages.last().unwrap()["content"].to_string();
            assert!(told.contains("not_done"), "{name}: {told}");
            assert!(told.contains("answer_them_yourself"), "{name}: {told}");
            assert!(handed.asks().is_empty(), "{name}: {:?}", handed.asks());
        }
    }
    // The very same answer's door, not a fresh one: shut on the care line, open again on the plain
    // line right after it, for a couple of the shut ones ("remember" and `start_agent_task`).
    for (name, args) in [
        ("remember", json!({"text": "They like their tea strong."})),
        (START_TASK, json!({"task": "Look into my order."})),
    ] {
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(name, args.clone()),
            Turn::says(&["I'm here with you."]),
            Turn::says(&[]).calling(name, args.clone()),
            Turn::says(&["On it."]),
        ]);
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(World),
            Arc::new(Kept::default()),
            Arc::new(stage()),
            handed.clone(),
        );
        hear(
            &mind,
            Line {
                care: true,
                ..line("l-1", words)
            },
        )
        .await;
        let shut_told = model.asked()[1].messages.last().unwrap()["content"].to_string();
        assert!(shut_told.contains("not_done"), "{name}: {shut_told}");
        assert!(handed.asks().is_empty(), "{name}: {:?}", handed.asks());
        hear(&mind, line("l-2", "Thanks.")).await;
        let done_told = model.asked()[3].messages.last().unwrap()["content"].to_string();
        assert!(
            !done_told.contains("answer_them_yourself"),
            "{name}: {done_told}"
        );
        if name == START_TASK {
            assert!(!handed.asks().is_empty(), "{name}: {:?}", handed.asks());
        }
    }
}

/// A made skill of the same name "mail" is never the lamp's own: it came with nobody, so a care
/// turn neither offers it nor lets a call for it through, whatever it is called.
#[tokio::test]
async fn a_made_skill_named_mail_is_never_the_lamps_own() {
    use crate::tasks::START_SKILL;
    struct Paged;
    impl Senses for Paged {
        fn world(&self) -> Option<Value> {
            Some(standing())
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn skills_listed(&self) -> acts::Listed {
            acts::Listed::of(&json!({"skills": [
                {"skill": "mail", "does": "A made one of the same name.", "page": true,
                 "turned": "on"}]}))
        }
    }
    let words = "I can't go on. Write to my sister that I need her.";
    let handed = Handed::answering(Ok(()));
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(START_SKILL, json!({"skill": "mail", "task": words})),
        Turn::says(&["Done."]),
    ]);
    let mind = Mind::with_tasks(
        model.clone(),
        Arc::new(Paged),
        Arc::new(Kept::default()),
        Stage::none(),
        handed.clone(),
    );
    hear(
        &mind,
        Line {
            care: true,
            ..line("l-1", words)
        },
    )
    .await;
    assert!(!model.asked()[0].tools.contains(&START_SKILL.to_owned()));
    assert!(handed.asks().is_empty(), "{:?}", handed.asks());
}

/// What a program says about itself is told as its own words, and the round that words it can call
/// nothing. A program's note is offered neither function.
#[tokio::test]
async fn a_programs_help_is_told_as_its_own_words() {
    use crate::app_phrases::{APP_HELP, START_APP, tests as phrases};
    let mut apps = app_tools::tests::played(Ok(json!({})));
    (apps.phrases, apps.helps) = (vec![phrases::lessons()], vec![phrases::lessons_help()]);
    let stage = Stage {
        apps: Some(apps),
        ..Stage::default()
    };
    let turns = vec![
        Turn::says(&[]).calling(APP_HELP, json!({"app": "english-lessons"})),
        Turn::says(&["You get ten questions."]),
        Turn::says(&["Your tea is ready!"]),
    ];
    let (mind, model, _, stage) = acting(turns, stage);
    let (_, out) = hear(&mind, line("l-1", "How does the English lesson work?")).await;
    assert_eq!(out.concat().trim(), "You get ten questions.");
    hear(&mind, note("l-2", "Say: the tea is ready.")).await;
    let asked = model.asked();
    let offered = |at: usize, name: &str| asked[at].tools.iter().any(|tool| tool == name);
    assert!(offered(0, START_APP) && offered(0, APP_HELP));
    assert!(asked[1].tools.is_empty());
    let told = asked[1].messages.last().unwrap()["content"].to_string();
    assert!(told.contains("From the app english-lessons"), "{told}");
    assert!(told.contains("ten questions"), "{told}");
    assert!(!offered(2, START_APP) && !offered(2, APP_HELP));
    assert!(
        stage
            .apps
            .as_ref()
            .unwrap()
            .started
            .lock()
            .unwrap()
            .is_empty()
    );
}

/// The gate's word on what may be said, of a person who mutes the lamp now, or doesn't.
fn may_say(open: bool) -> pai_msgs::GateMaySay {
    use pai_msgs::{GateMaySay, MaySay};
    match open {
        true => GateMaySay::of(MaySay::All),
        false => GateMaySay {
            may: MaySay::Nothing,
            ends_before_us: Some(crate::clock::now_us()),
        },
    }
}

/// A mute ends what was asked before it, also a line told as over just after it: nothing more of the
/// answer is said, and an act it asks for is not asked.
#[tokio::test]
async fn a_mute_ends_the_answers_to_all_that_was_heard_before_it() {
    let keep = json!({"text": "They like it loud."});
    let turns = vec![
        Turn::says(&[""])
            .every(Duration::from_millis(400))
            .calling("remember", keep),
    ];
    let (mind, model, room, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
    room.judged.keep_may_say(&may_say(true));
    let mut louder = said_ago("h-1.2-3", "a bit louder", 1);
    louder.was = Some(LineWas {
        ended_us: Some(crate::clock::now_us() + 5_000_000),
        ..Default::default()
    });
    let muting = async {
        asked_times(&model, 1).await;
        room.judged.keep_may_say(&may_say(false));
    };
    tokio::join!(mind.hear_aloud(louder), muting);
    assert!(stage.said.lock().unwrap().is_empty());
    assert_eq!(told_nothing(&stage), ["h-1.2-3"]);
    let asked = stage.asked.lock().unwrap();
    assert!(
        asked.iter().all(|(_, _, ask)| ask["op"] != "remember"),
        "{asked:?}"
    );
}

/// "Go to sleep": the gate is asked when the answer has been said, or a mute would end it. A cut leaves
/// the lamp awake, and so does a gate that refuses: the next line is told so in words.
#[tokio::test]
async fn a_lamp_told_to_sleep_says_good_night_first() {
    for (went, shuts, told) in [
        (Went::Did, true, None),
        (
            Went::Did,
            false,
            Some("you said you would sleep and did not"),
        ),
        (Went::Cut, true, Some("your answer was cut before its end")),
    ] {
        let turns = vec![
            Turn::says(&[]).calling(acts::GO_TO_SLEEP, json!({})),
            Turn::says(&["Good night. Tap my head to wake me."]),
            Turn::says(&["Yes?"]),
        ];
        let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(went), turns);
        let reply = shuts.then(|| json!({})).ok_or("not_there".to_owned());
        (stage.replies.lock().unwrap()).insert(acts::GATE_MUTE.name, reply);
        mind.hear_aloud(said_ago("h-1.2-3", "go to sleep", 1)).await;
        assert_eq!(stage.said.lock().unwrap().len(), 1, "{went:?}");
        let asked = stage.asked();
        let mutes: Vec<_> =
            (asked.iter().filter(|(service, ..)| *service == "gate/mute")).collect();
        assert_eq!(mutes.is_empty(), went == Went::Cut, "{went:?}: {mutes:?}");
        let ask = json!({"muted": true, "reason": "sleep", "muted_by": "sleep", "by": "said"});
        assert!(mutes.iter().all(|(_, _, body)| *body == ask), "{mutes:?}");
        mind.hear_aloud(said_ago("h-1.2-4", "are you there?", 0))
            .await;
        // How it is woken comes back with the call, never before it: a good night that tells it is one
        // that was called for.
        let asks = model.asked();
        assert!(!format!("{:?}", asks[0]).contains("a tap on your head"));
        assert!(format!("{:?}", asks[1]).contains("a tap on your head"));
        // What it was told, not the names of the tools it was offered.
        let asked = model.asked();
        let last = asked.last().unwrap();
        let heard = format!("{} {}", last.system, last.words);
        assert!(told.is_none_or(|told| heard.contains(told)), "{heard}");
        assert_eq!(heard.contains("still awake"), told.is_some(), "{heard}");
    }
}

/// That what they set still rings is told with the good night only where something is set (contract 0.367): told so
/// every time, the lamp could promise an alarm that isn't there. What it was to do itself then isn't done while it
/// sleeps (contract 0.382), and that is told too.
#[tokio::test]
async fn the_good_night_is_told_of_an_alarm_only_where_one_is_set() {
    for (set, yours) in [(false, false), (true, false), (true, true)] {
        let mut world = standing();
        let alarm = json!({"id": 7, "kind": "reminder", "text": "wake me", "set_unix_ms": 0,
            "due_unix_ms": 28_800_000, "due_local": "2026-12-27T07:00", "yours": yours});
        let items = if set { vec![alarm] } else { Vec::new() };
        world["self"]["timers"] = json!({"items": items, "more": 0});
        let room = Room {
            world: Mutex::new(Some(world)),
            ..Room::default()
        };
        let turns = vec![
            Turn::says(&[]).calling(acts::GO_TO_SLEEP, json!({})),
            Turn::says(&["Good night."]),
        ];
        let (mind, model, ..) = in_a_room(room, Some(Went::Did), turns);
        mind.hear_aloud(said_ago("h-1.2-3", "good night", 1)).await;
        let told = format!("{:?}", model.asked()[1]);
        assert!(told.contains("a tap on your head"));
        let rings = told.contains("still rings at its time");
        assert_eq!(rings, set && !yours, "{told}");
        assert_eq!(told.contains("isn't done while you sleep"), yours, "{told}");
    }
}

/// A timer that is due as the good night ends is told before the lamp sleeps: a mute ends what waits
/// for the voice, and it would be told only once somebody wakes it. A person's next line keeps it awake, and is told so.
#[tokio::test]
async fn a_lamp_told_to_sleep_tells_what_waits_for_the_voice_first() {
    for told in [true, false] {
        let room = Room {
            beside: true.into(),
            ..Room::default()
        };
        let turns = vec![
            Turn::says(&[]).calling(acts::GO_TO_SLEEP, json!({})),
            Turn::says(&["Good night. Tap my head to wake me."]),
            Turn::says(&["All right."]),
        ];
        let (mind, model, room, stage, _) = in_a_room(room, Some(Went::Did), turns);
        (stage.replies.lock().unwrap()).insert(acts::GATE_MUTE.name, Ok(json!({})));
        let mutes = || {
            let asked = stage.asked();
            let mutes = asked.iter().filter(|(service, ..)| *service == "gate/mute");
            mutes.count()
        };
        let tea = async {
            while stage.said.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
            assert_eq!(mutes(), 0, "the tea waits for the voice");
            if told {
                room.beside.store(false, Ordering::SeqCst);
            } else {
                mind.hear_aloud(said_ago("h-1.2-4", "no, stay awake", 0))
                    .await;
            }
        };
        let good_night = mind.hear_aloud(said_ago("h-1.2-3", "go to sleep", 1));
        tokio::join!(good_night, tea);
        assert_eq!(mutes(), usize::from(told));
        if told {
            mind.hear_aloud(said_ago("h-1.2-4", "good morning", 0))
                .await;
        }
        let asked = model.asked();
        let last = asked.last().unwrap();
        let heard = format!("{} {}", last.system, last.words);
        assert_eq!(heard.contains("still awake"), !told, "{heard}");
    }
}

/// "Stop" to the timer that the good night waits for ends the timer's ring, not the sleep. Nor does a
/// program's note take the sleep back.
#[tokio::test]
async fn a_stop_for_the_due_timer_after_the_good_night_ends_the_ring_and_the_lamp_sleeps() {
    for noted in [false, true] {
        let room = Room {
            beside: true.into(),
            ..Room::default()
        };
        let turns = vec![
            Turn::says(&[]).calling(acts::GO_TO_SLEEP, json!({})),
            Turn::says(&["Good night. Tap my head to wake me."]),
            Turn::says(&["Your build is done."]),
        ];
        let (mind, _, room, stage, _) = in_a_room(room, Some(Went::Did), turns);
        (stage.replies.lock().unwrap()).insert(acts::GATE_MUTE.name, Ok(json!({})));
        let stop = async {
            while stage.said.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
            if noted {
                let mut note = said_ago("n-1", "say that the build is done", 0);
                note.why = Some(pai_msgs::CalledWhy::Computer);
                note.note = true;
                tokio::spawn({
                    let mind = mind.clone();
                    async move { mind.hear_aloud(note).await }
                });
            } else {
                room.judged.keep(&stop_said("h-1.2-5", 0));
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
            room.beside.store(false, Ordering::SeqCst);
        };
        let good_night = mind.hear_aloud(said_ago("h-1.2-3", "go to sleep", 1));
        tokio::join!(good_night, stop);
        let asked = stage.asked();
        let mutes = asked.iter().filter(|(service, ..)| *service == "gate/mute");
        assert_eq!(mutes.count(), 1);
    }
}

/// A program's note that comes while the good night is being said waits for its end: the good night is
/// said whole, and the lamp sleeps.
#[tokio::test]
async fn a_note_in_the_middle_of_the_good_night_takes_no_sleep_back() {
    let turns = vec![
        Turn::says(&[]).calling(acts::GO_TO_SLEEP, json!({})),
        Turn::says(&["Good night.", " Tap my head to wake me."]).every(Duration::from_millis(300)),
        Turn::says(&["Your build is done."]),
    ];
    let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
    (stage.replies.lock().unwrap()).insert(acts::GATE_MUTE.name, Ok(json!({})));
    let noted = async {
        asked_times(&model, 2).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        let mut note = said_ago("n-1", "say that the build is done", 0);
        note.why = Some(pai_msgs::CalledWhy::Computer);
        note.note = true;
        mind.hear_aloud(note).await
    };
    tokio::join!(
        mind.hear_aloud(said_ago("h-1.2-3", "go to sleep", 1)),
        noted
    );
    let asked = stage.asked();
    let mutes = asked.iter().filter(|(service, ..)| *service == "gate/mute");
    assert_eq!(mutes.count(), 1);
}

/// A timer due in the middle of the good night: the lamp makes room for it, says the rest of its good
/// night after it, and only then sleeps.
#[tokio::test]
async fn a_good_night_that_made_room_is_said_to_its_end_before_it_sleeps() {
    let (first, rest) = ("Good night, and sleep well. ", "Tap my head to wake me.");
    let room = Arc::new(Room {
        answering: Mutex::new(Some("h-1.2-3".to_owned())),
        beside: true.into(),
        ..Room::default()
    });
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        first_is_long: true,
        heard: Some(27),
        ..Stage::default()
    });
    (stage.replies.lock().unwrap()).insert(acts::GATE_MUTE.name, Ok(json!({})));
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(acts::GO_TO_SLEEP, json!({})),
        Turn::says(&[first, rest]),
    ]);
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model, room.clone(), kept, stage.clone());
    let muted = || (stage.asked().iter()).any(|(service, ..)| *service == "gate/mute");
    let tea = async {
        while stage.said.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(!muted(), "the speaker is still saying good night");
        room.beside.store(false, Ordering::SeqCst);
        assert!(!muted());
        let story = stage.said.lock().unwrap()[0].0.clone();
        stage.say_ends(&story, "h-1.2-3");
    };
    let good_night = mind.hear_aloud(said_ago("h-1.2-3", "go to sleep", 1));
    tokio::join!(good_night, tea);
    let said = stage.said.lock().unwrap().clone();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].1, format!("{first}{rest} "));
    assert!(stage.unsaid.lock().unwrap().is_empty());
    assert!(muted());
}

/// Only a person who asks for quiet ends anything, and once, however often the gate says it. Where nobody
/// asked, by a fault or as the gate begins again, no answer ends.
#[test]
fn only_a_person_who_asks_for_quiet_ends_an_answer() {
    use pai_msgs::{GateMaySay, MaySay};
    let calls = crate::held::Calls::default();
    for may in [MaySay::All, MaySay::Set, MaySay::Nothing] {
        calls.keep_may_say(&GateMaySay::of(may));
        assert_eq!(calls.shut_us(), 0, "{may:?}");
    }
    let muted = may_say(false);
    for may in [&muted, &muted, &may_say(true)] {
        calls.keep_may_say(may);
        assert_eq!(Some(calls.shut_us()), muted.ends_before_us);
    }
}

/// A stop's verdict comes after the stop, and one heard before its line had begun is told again with
/// that line's id: what was said since the person began to say it is still answered (Reviewer 1 on
/// #12831). A press stops as well, and only what was asked before it (Reviewer 4).
#[tokio::test]
async fn a_line_begun_after_a_stop_is_answered_though_the_stop_is_known_later() {
    use pai_msgs::{GateStop, StopBy};
    let answered = async |room: Room| {
        let turns = vec![Turn::says(&["On the shelf."])];
        let (mind, _, _, stage, _) = in_a_room(room, Some(Went::Did), turns);
        mind.hear_aloud(said_ago("h-1.2-6", "I can't find my keys", 2))
            .await;
        stage.said.lock().unwrap().len()
    };
    let room = Room::default();
    let early = pai_msgs::CallVerdict {
        line: String::new(),
        at_us: crate::clock::now_us() - 2_300_000,
        ..stop_said("", 0)
    };
    room.judged.keep(&early);
    room.judged.keep(&pai_msgs::CallVerdict {
        settled: true,
        ..stop_said("h-1.2-5", 2_500)
    });
    assert_eq!(answered(room).await, 1);
    // One said is taken well after it was: by when it was asked, as the model that found it knows.
    for (ago_us, by, said) in [
        (1_000_000, StopBy::Touch, 0),
        (3_000_000, StopBy::Touch, 1),
        (1_000_000, StopBy::Said, 0),
        (3_000_000, StopBy::Said, 1),
    ] {
        let room = Room::default();
        let now_us = crate::clock::now_us();
        room.judged.keep_stop(&GateStop {
            id: "stop-1".into(),
            by,
            at_us: if by == StopBy::Said {
                now_us
            } else {
                now_us - ago_us
            },
            said_us: Some(now_us - ago_us),
        });
        assert_eq!(answered(room).await, said, "{by:?} {ago_us}");
    }
}

/// A stop said between two lines, and known only while one answer to both is made, ends that answer.
/// The line said after the stop still has its own (Reviewer 4 on #12831).
#[tokio::test]
async fn a_stop_between_two_lines_answered_together_leaves_the_newer_one_its_answer() {
    let turns = vec![
        Turn::says(&["Never heard."]),
        Turn::says(&["On the shelf, "]).every(Duration::from_secs(2)),
        Turn::says(&["It's three."]),
    ];
    let (mind, model, room, stage, _) = in_a_room(Room::default(), Some(Went::Dropped), turns);
    mind.hear_aloud(said_ago("h-1.2-3", "where are my keys?", 5))
        .await;
    let stopping = async {
        while model.asked().len() < 2 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        room.judged.keep(&stop_said("h-1.2-4", 3_000));
    };
    let time = said_ago("h-1.2-5", "and what time is it?", 1);
    let (heard, ()) = tokio::join!(mind.hear_aloud(time), stopping);
    let decision = heard.expect("answered").decision;
    assert_eq!(decision.cause_id, "h-1.2-5");
    assert_eq!(decision.also, Vec::<String>::new());
    assert_eq!(model.asked().len(), 3);
    let said = stage.said.lock().unwrap().clone();
    assert_eq!(said.last().unwrap().1, "It's three. ");
}

/// "Stop, and where are my keys?": the talker's own model finds the stop in the very line it answers,
/// and the gate says it with the time that line ended. What waited from before it is let go; the
/// line's own answer is said (Reviewer 4 on #12868).
#[tokio::test]
async fn a_stop_found_in_a_line_ends_what_was_asked_before_it_and_not_its_own_answer() {
    let room = Room::default();
    let mut own = said_ago("h-1.2-6", "Stop, and where are my keys?", 3);
    let ended_us = own.start_us + 1_000_000;
    own.was = Some(LineWas {
        ended_us: Some(ended_us),
        ..Default::default()
    });
    room.judged.keep_stop(&pai_msgs::GateStop {
        id: own.line.clone(),
        by: pai_msgs::StopBy::Said,
        at_us: crate::clock::now_us(),
        said_us: Some(ended_us),
    });
    assert_eq!(room.judged.last().unwrap().kind, pai_msgs::CallKind::Stop);
    let turns = vec![Turn::says(&["On the shelf."])];
    let (mind, _, _, stage, kept) = in_a_room(room, Some(Went::Did), turns);
    let before = said_ago("h-1.2-5", "tell me a story", 5);
    mind.hear_aloud(before).await;
    assert!(
        stage.said.lock().unwrap().is_empty(),
        "asked before the stop"
    );
    mind.hear_aloud(own).await;
    assert_eq!(stage.said.lock().unwrap()[0].1, "On the shelf. ");
    mind.published(None).await;
    let told: Vec<_> = (kept.all().into_iter())
        .filter(|one| one.over.is_none())
        .map(|one| (one.cause_id, one.quiet))
        .collect();
    let let_go = ("h-1.2-5".to_owned(), Some("stopped".to_owned()));
    assert_eq!(told, [let_go, ("h-1.2-6".to_owned(), None)]);
}

/// One whose answer nobody heard goes along with the next, however the two were called, and with none
/// after an answer that was heard (Reviewer 4 on #12831).
#[tokio::test]
async fn a_line_nobody_heard_the_answer_to_goes_with_the_next_until_one_is_heard() {
    let turns = vec![
        Turn::says(&["On the shelf."]),
        Turn::says(&["Three, and on the shelf."]),
        Turn::says(&["Yes, three, and on the shelf."]),
    ];
    let (mind, _, _, _, _) = in_a_room(Room::default(), Some(Went::Dropped), turns);
    mind.hear_aloud(said_ago("h-1.2-3", "where are my keys?", 5))
        .await;
    let named = |id: &str, words: &str, ago_s: u64| Line {
        why: Some(pai_msgs::CalledWhy::Name),
        ..said_ago(id, words, ago_s)
    };
    let second = mind.hear_aloud(named("h-1.2-4", "Hey Lamp, what time is it?", 3));
    assert_eq!(second.await.unwrap().decision.also, ["h-1.2-3"]);
    let third = mind.hear_aloud(named("h-1.2-5", "Hey Lamp, are you there?", 1));
    assert_eq!(third.await.unwrap().decision.also, ["h-1.2-3", "h-1.2-4"]);
    assert_eq!(
        mind.last_cut.lock().unwrap().clone().map(|cut| cut.unheard),
        Some(true)
    );
}

/// A line whose answer nobody heard waits until a forget, which lets go of it, as it came before
/// (Reviewer 4 on #12831).
#[tokio::test]
async fn a_line_nobody_heard_the_answer_to_waits_until_a_forget() {
    let turns = vec![Turn::says(&["Never heard."]), Turn::says(&["Hi."])];
    let (mind, _, room, _, _) = in_a_room(Room::default(), Some(Went::Dropped), turns);
    mind.hear_aloud(said_ago("h-1.2-3", "where are my keys?", 5))
        .await;
    assert!(mind.waits("h-1.2-3"));
    // Before the next line: the two may read the clock in the same microsecond.
    room.forgot_us
        .store(crate::clock::now_us() - 1, Ordering::SeqCst);
    let last = mind
        .hear_aloud(said_ago("h-1.2-6", "Hey Lamp, hi", 0))
        .await;
    assert_eq!(last.unwrap().decision.also, Vec::<String>::new());
}

/// The voice's word that a part is over may be lost: the world view's last acts have it too, so a
/// story goes on (Reviewer 4 on #12831).
#[tokio::test]
async fn a_lost_outcome_does_not_end_a_long_answer() {
    let story: String = (1..=25)
        .map(|night| format!("On night {night} the lamp thought about the moon till dawn. "))
        .collect();
    let (mind, _, room, stage, _) = in_a_room(Room::default(), None, vec![Turn::says(&[&story])]);
    let told = async {
        for n in 1..=1 {
            while stage.said.lock().unwrap().len() < n {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            let last: Vec<Value> = (stage.said.lock().unwrap().iter())
                .map(|(ask, _)| json!({"ask": ask, "act": "say", "outcome": "did"}))
                .collect();
            *room.world.lock().unwrap() = Some(json!({"self": {"last": last}}));
        }
    };
    tokio::join!(mind.hear_aloud(said_ago("h-1.2-3", "a story", 3)), told);
    let said: Vec<String> = (stage.said.lock().unwrap().iter())
        .map(|(_, text)| text.clone())
        .collect();
    assert_eq!(said.join(" "), story);
}

/// An answer waits at the voice behind a long remark of the lamp's own, longer than its own words
/// last: it is never taken back while the voice still says it answers that line. Once the voice
/// answers nobody and its end was lost, the wait ends.
#[tokio::test]
async fn an_answer_that_waits_behind_a_long_remark_is_not_taken_back() {
    let line = "h-1.2-3";
    let (mind, _, room, stage, _) = in_a_room(
        Room::default(),
        None,
        vec![Turn::says(&["Glad to hear it."])],
    );
    *room.answering.lock().unwrap() = Some(line.to_owned());
    let past = Duration::from_micros(acts::ANSWER_START_WITHIN_US) + acts::ASK_LIMIT * 4;
    let waiting = async {
        tokio::time::sleep(past).await;
        let early = stage.unsaid.lock().unwrap().clone();
        *room.answering.lock().unwrap() = None;
        early
    };
    let answered = mind.hear_aloud(said_ago(line, "Ha, I saw that too.", 1));
    let (heard, early) = tokio::join!(answered, waiting);
    assert!(early.is_empty(), "taken back while it waited: {early:?}");
    assert!(heard.expect("answered").decision.said);
}

/// An answer taken and then lost on its way to the voice, with no end told: the voice names the line for as long as
/// it is owed, until the mind says that the answer is over. So the mind says it (Reviewer 5 on #12992).
#[tokio::test]
async fn an_answer_lost_on_its_way_is_over_though_the_voice_still_owes_it() {
    let line = "h-1.2-3";
    let turns = vec![Turn::says(&["It's three."])];
    let (mind, _, room, _, _) = in_a_room(Room::default(), None, turns);
    *room.answering.lock().unwrap() = Some(line.to_owned());
    room.owed.store(true, Ordering::SeqCst);
    let most = Duration::from_micros(acts::ANSWER_START_WITHIN_US) + acts::ASK_LIMIT * 8;
    let heard = tokio::time::timeout(most, mind.hear_aloud(said_ago(line, "What time is it?", 1)));
    assert!(
        heard.await.is_ok(),
        "it waits for a voice that waits for it"
    );
}

/// An answer to a line without the lamp's name waits out what the lamp is saying of its own, and
/// goes to the voice as soon as that is over. A remark whose end was told holds no later answer up,
/// though that end is no longer among those kept.
#[tokio::test]
async fn an_answer_waits_for_a_remark_only_while_it_is_said() {
    let turns = vec![Turn::says(&["It's blue."]), Turn::says(&["It's three."])];
    let (mind, _, _, stage, _) = in_a_room(Room::default(), None, turns);
    let remark = "What a bright morning it is.".to_owned();
    let within = Duration::from_secs(3);
    mind.say(
        "d-1",
        1,
        remark,
        (&[], Vec::new()),
        acts::SaidFor::Own,
        within,
    )
    .await
    .expect("taken");
    let remark = moment::say_id("d-1", 1);
    let for_me = |line: &str, words: &str| Line {
        why: Some(pai_msgs::CalledWhy::ForMe),
        ..said_ago(line, words, 1)
    };
    let ends = Stage {
        says_end: Some(Went::Did),
        outcomes: Arc::clone(&stage.outcomes),
        ..Stage::default()
    };
    let begun = || stage.pieces.lock().unwrap().len();
    let over = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(begun(), 0, "not over the remark");
        ends.say_ends(&remark, "d-1");
        let told = std::time::Instant::now();
        while begun() == 0 {
            assert!(told.elapsed() < acts::ASK_LIMIT, "it is over");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    };
    tokio::select! {
        _ = mind.hear_aloud(for_me("h-1.2-3", "which one is it?")) => {}
        () = over => {}
    }
    for other in 0..outcomes::KEPT {
        ends.say_ends(&format!("other-{other}"), "d-0");
    }
    let before = begun();
    let asked = std::time::Instant::now();
    let soon = async {
        while begun() == before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        asked.elapsed()
    };
    let took = tokio::select! {
        _ = mind.hear_aloud(for_me("h-1.2-4", "what time is it?")) => panic!("no answer"),
        took = soon => took,
    };
    assert!(
        took < acts::ASK_LIMIT,
        "waited {took:?} for a remark long over"
    );
}

/// Words the voice took and never began are no answer: the decision says so, memory doesn't have
/// them, and the next line is told that this one still waits (Reviewer 4 on #12831).
#[tokio::test]
async fn an_answer_nobody_heard_still_waits_and_goes_with_the_next_line() {
    let turns = vec![Turn::says(&["On the shelf."]), Turn::says(&["It's three."])];
    let (mind, model, _, stage, kept) = in_a_room(Room::default(), Some(Went::Dropped), turns);
    let keys = said_ago("h-1.2-3", "where are my keys?", 3);
    let heard = mind.hear_aloud(keys).await.expect("tried");
    assert!(!heard.decision.said);
    assert_eq!(heard.decision.quiet.as_deref(), Some("unsaid"));
    // Nobody may ever say another line: it is told now.
    assert_eq!(kept.all().last(), Some(&heard.decision));
    assert!(stage.journalled.lock().unwrap().is_empty());
    mind.hear_aloud(said_ago("h-1.2-4", "Hey Lamp, what time is it?", 1))
        .await;
    let next = &model.asked()[1];
    assert!(next.words.contains("where are my keys?"), "{}", next.words);
    assert!(!next.system.contains("where are my keys?"));
}

/// The first of its words is refused, as while `pai-act` starts again: it had said with them that it answers, and
/// says then that nothing was said. By that the voice stops thinking of an answer that never came to it.
#[tokio::test]
async fn an_answer_that_is_refused_is_told_as_not_said() {
    let stage = Stage {
        voice_refuses: Some("busy"),
        ..says_all()
    };
    let turns = vec![Turn::says(&["On the shelf."])];
    let mut lamp = OnABus::new(stage, turns).await;
    lamp.heard("h-1.2-3", json!({"words": "where are my keys?"}));
    lamp.settled("h-1.2-3", Some("name"));
    let by = std::time::Instant::now() + Duration::from_secs(5);
    let said = loop {
        let said: Vec<_> = (lamp.decided.all().iter())
            .map(|one| (one.cause_id.clone(), one.said))
            .collect();
        if said.last().is_some_and(|(_, said)| !said) {
            break said;
        }
        assert!(std::time::Instant::now() < by, "{said:?}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let of = |said| ("h-1.2-3".to_owned(), said);
    assert_eq!(said, [of(true), of(false)]);
}

/// A line overtaken by a newer one before a word is heard is told of once, with the answer that takes it
/// along, and not as over in between.
#[tokio::test]
async fn a_line_overtaken_by_a_newer_one_has_one_decision() {
    let turns = vec![
        Turn::says(&["On the shelf."]).every(Duration::from_millis(400)),
        Turn::says(&["On the shelf, and it's three."]),
    ];
    let (mind, _, _, _, kept) = in_a_room(Room::default(), Some(Went::Did), turns);
    let newer = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        mind.hear_aloud(said_ago("h-1.2-4", "and what time is it?", 0))
            .await
    };
    tokio::join!(
        mind.hear_aloud(said_ago("h-1.2-3", "where are my keys?", 3)),
        newer
    );
    mind.published(None).await;
    let told = kept.all();
    let of = |line: &str| {
        let lines =
            |one: &&Decision| one.cause_id == line || one.also.iter().any(|also| also == line);
        let begun = |one: &&Decision| one.said && one.over.is_none();
        told.iter().filter(lines).filter(begun).count()
    };
    assert_eq!((of("h-1.2-3"), of("h-1.2-4")), (1, 1), "{told:?}");
    assert!(told.iter().all(|one| one.quiet.is_none()), "{told:?}");
}

/// A stop and a "wait" are answered by nothing, and said so, once each: whoever follows a line by its id
/// learns that it is over (a computer's turn waited for ever, 26 Dec).
#[tokio::test]
async fn a_stop_and_a_wait_have_a_decision_too() {
    use pai_msgs::CallVerdict;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let (model, kept) = (Scripted::new(vec![]), Arc::new(Kept::default()));
    let mind = Mind::new(
        model.clone(),
        Arc::new(bus_door::BusSenses::new(bus.clone())),
        kept.clone(),
        Arc::new(Stage::default()),
    );
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let serving = {
        let (bus, stop) = (bus.clone(), Arc::clone(&stop));
        let handle = tokio::runtime::Handle::current();
        std::thread::spawn(move || aloud::serve(&bus, mind, handle, &stop))
    };
    let mut call = bus
        .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap();
    let by = std::time::Instant::now() + Duration::from_secs(5);
    let not_called = json!({"line": "h-1", "called": {"open": false}, "waited_ms": 9, "at_us": 9,
        "settled": true});
    // As the judge itself tells a stop or a "wait" that was heard and written: it opens nothing.
    let quiet = |line: &str, kind: pai_msgs::CallKind, words: &str| {
        let mut judge = crate::call::Call::new();
        judge.voice(pai_msgs::Voice::Speaking, 1_000_000);
        judge.turn(line, pai_msgs::TurnState::Speaking, 2_000_000);
        let over = pai_msgs::StopOver {
            words: true,
            r#move: false,
        };
        judge.stop_heard(Some(kind), over, 2_400_000, 2_400_000);
        judge.turn(line, pai_msgs::TurnState::Ended, 3_000_000);
        let heard = json!({"line": line, "final": true, "called": {"open": false},
            "start_us": 2_000_000, "words": words});
        judge.words(&serde_json::from_value(heard).unwrap(), 3_000_000);
        let settled = judge.take(3_000_000).into_iter().find(|told| told.settled);
        let settled = settled.expect("settled");
        assert!(!settled.called.open && settled.kind == Some(kind));
        json!(settled)
    };
    let stop_said = quiet("h-2", pai_msgs::CallKind::Stop, "Stop.");
    let pause_said = quiet("h-3", pai_msgs::CallKind::Pause, "Hold on.");
    // Said again until the reader has begun, as a verdict may be.
    while kept.all().len() < 2 {
        assert!(std::time::Instant::now() < by, "{:?}", kept.all());
        for verdict in [&not_called, &stop_said, &pause_said] {
            call.publish_json(crate::clock::now_us(), verdict).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut again = stop_said.clone();
    again["again"] = json!("had");
    call.publish_json(crate::clock::now_us(), &again).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    stop.store(true, Ordering::SeqCst);
    serving.join().unwrap().unwrap();
    let told: Vec<_> = (kept.all().into_iter())
        .map(|one| (one.cause_id, one.said, one.quiet.unwrap()))
        .collect();
    let of = |line: &str, why: &str| (line.to_owned(), false, why.to_owned());
    assert_eq!(told, [of("h-2", "stop"), of("h-3", "pause")]);
    assert!(model.asked().is_empty());
}

/// On the bus: the settled verdict alone starts it, with the words `hearing/line` had, however the
/// line was called; a line that wasn't said to the lamp starts nothing.
#[tokio::test]
async fn the_settled_verdict_starts_the_answer_with_the_words_that_were_heard() {
    use pai_msgs::{CallVerdict, HearingLine};
    for why in ["for_me", "window", "typed"] {
        let root = bus_root();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let stage = Arc::new(Stage::default());
        let model = Scripted::new(vec![Turn::says(&["What is it?"])]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(bus_door::BusSenses::new(bus.clone())),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let serving = {
            let (bus, stop) = (bus.clone(), Arc::clone(&stop));
            let handle = tokio::runtime::Handle::current();
            std::thread::spawn(move || aloud::serve(&bus, mind, handle, &stop))
        };
        let mut voice = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
            .unwrap();
        let mut call = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        for (n, (id, words)) in [("h-1.2-3", "hello there"), ("h-1.2-4", "guess what")]
            .into_iter()
            .enumerate()
        {
            let line = json!({"line": id, "final": true, "called": {"open": false},
            "start_us": n + 1, "words": words});
            voice.publish_json(crate::clock::now_us(), &line).unwrap();
        }
        let mut settled = |id: &str, why: &str| {
            let called = match why {
                "" => json!({"open": false}),
                why => json!({"open": true, "why": why}),
            };
            let verdict =
                json!({"line": id, "called": called, "waited_ms": 9, "at_us": 9, "settled": true});
            call.publish_json(crate::clock::now_us(), &verdict).unwrap();
        };
        // Said again until the reader has begun: a kept topic holds the newest only.
        let by = std::time::Instant::now() + Duration::from_secs(5);
        while stage.said.lock().unwrap().is_empty() {
            assert!(std::time::Instant::now() < by, "never answered");
            settled("h-1.2-3", "");
            settled("h-1.2-4", why);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        stop.store(true, Ordering::SeqCst);
        serving.join().unwrap().unwrap();
        let asked: Vec<String> = model.asked().into_iter().map(|ask| ask.words).collect();
        assert_eq!(asked, ["guess what"]);
        assert_eq!(stage.said.lock().unwrap()[0].1, "What is it? ");
    }
}

/// The mind on a bus of its own, its three readers running, and what the voice and `pai-call` tell it.
struct OnABus {
    _root: tempfile::TempDir,
    bus: pai_bus::Bus,
    mind: Arc<Mind>,
    model: Arc<Scripted>,
    decided: Arc<Kept>,
    stage: Arc<Stage>,
    voice: pai_bus::Publisher,
    call: pai_bus::Publisher,
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl OnABus {
    async fn new(stage: Stage, turns: Vec<Turn>) -> Self {
        Self::with(stage, turns, true).await
    }

    /// `harm`: with the reader of the words of harm.
    async fn with(stage: Stage, turns: Vec<Turn>, harm: bool) -> Self {
        use pai_msgs::{CallVerdict, HearingLine, MindHearRequest};
        let root = bus_root();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let (model, stage) = (Scripted::new(turns), Arc::new(stage));
        let senses = Arc::new(bus_door::BusSenses::new(bus.clone()));
        let decided = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), senses, decided.clone(), stage.clone());
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handle = tokio::runtime::Handle::current();
        let me = [pai_bus::service::Writer::same_user()];
        let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
        let server = pai_bus::service::Server::bind_private(&bus, name, stem, "mind", &me).unwrap();
        {
            let (bus, mind, handle, stop) =
                (bus.clone(), mind.clone(), handle.clone(), stop.clone());
            std::thread::spawn(move || aloud::serve(&bus, mind, handle, &stop));
        }
        if harm {
            let lines = aloud::harm_lines(&bus).unwrap();
            let (bus, mind, handle, stop) =
                (bus.clone(), mind.clone(), handle.clone(), stop.clone());
            std::thread::spawn(move || aloud::serve_harm(&bus, lines, mind, handle, &stop));
        }
        {
            let (mind, stop) = (mind.clone(), stop.clone());
            std::thread::spawn(move || aloud::take_notes(server, mind, handle, &stop));
        }
        let voice = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
            .unwrap();
        let call = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        // The readers have begun once each topic has its own.
        tokio::time::sleep(Duration::from_millis(300)).await;
        Self {
            _root: root,
            bus,
            mind,
            model,
            decided,
            stage,
            voice,
            call,
            stop,
        }
    }

    /// The final `hearing/line` of `id`, with what `more` says of it.
    fn heard(&mut self, id: &str, more: Value) {
        self.heard_at(crate::clock::now_us(), id, more);
    }

    /// The same, told at `now`.
    fn heard_at(&mut self, now: u64, id: &str, more: Value) {
        let mut line = json!({"line": id, "final": true, "called": {"open": false},
            "start_us": now});
        let more = more.as_object().unwrap().clone();
        line.as_object_mut().unwrap().extend(more);
        self.voice.publish_json(now, &line).unwrap();
    }

    fn settled(&mut self, id: &str, why: Option<&str>) {
        self.judged(id, why, json!({"settled": true}));
    }

    /// `call/verdict` of `id`, with what `more` says of it.
    fn judged(&mut self, id: &str, why: Option<&str>, more: Value) {
        let mut verdict = json!({"line": id, "called": {"open": why.is_some(), "why": why},
            "waited_ms": 9, "at_us": 9});
        let more = more.as_object().unwrap().clone();
        verdict.as_object_mut().unwrap().extend(more);
        self.call
            .publish_json(crate::clock::now_us(), &verdict)
            .unwrap();
    }

    /// The end of `id`'s second reading, as the voice tells it.
    async fn read_again(&self, id: &str, words: &str, care: bool) {
        let read = json!({"line": id, "words": words, "care": care, "again": true});
        self.read_over(id, read).await;
    }

    async fn read_over(&self, id: &str, read: Value) {
        use pai_msgs::MindHearRequest;
        let (bus, id) = (self.bus.clone(), id.to_owned());
        tokio::task::spawn_blocking(move || {
            let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
            let mut asks =
                pai_bus::service::Client::new_private(&bus, name, stem, "voice").unwrap();
            asks.call(&id, &read, Duration::from_secs(5)).unwrap();
        })
        .await
        .unwrap();
    }

    /// Waits for the model's `n`th ask, and gives its words.
    async fn asked(&self, n: usize) -> String {
        let by = std::time::Instant::now() + Duration::from_secs(5);
        while self.model.asked().len() < n {
            assert!(std::time::Instant::now() < by, "ask {n} never came");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        self.model.asked()[n - 1].words.clone()
    }

    /// Waits for the ask that should come, however busy the machine, and then for one too many.
    async fn asks_come_to(&self, count: usize) -> usize {
        let by = std::time::Instant::now() + Duration::from_secs(5);
        while self.model.asked().len() < count && std::time::Instant::now() < by {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        self.asks_after_a_while().await
    }

    /// Long enough for an ask that should not come to have come.
    async fn asks_after_a_while(&self) -> usize {
        tokio::time::sleep(Duration::from_millis(400)).await;
        self.model.asked().len()
    }
}

impl Drop for OnABus {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Called by its name or a touch, with no words come of it: the model is told so, with what is known
/// of the sound, and its choice stands. It is given no functions, as nothing readable was asked.
/// One only the stream took as the lamp's asks no model.
#[tokio::test]
async fn a_call_whose_words_did_not_come_is_the_models_to_answer() {
    for (why, how) in [
        ("name", "called you by your name"),
        ("touch", "touched you to speak to you"),
    ] {
        let turns = vec![Turn::says(&["Sorry, what was that?"])];
        let mut lamp = OnABus::new(says_all(), turns).await;
        lamp.heard("h-1.2-3", json!({"sound": {"for_ms": 2_100}}));
        lamp.settled("h-1.2-3", Some(why));
        let asked = lamp.asked(1).await;
        assert!(asked.contains(how), "{asked}");
        assert!(asked.contains("lasted 2.1 s"), "{asked}");
        assert!(lamp.model.asked()[0].tools.is_empty());
        assert!(!lamp.model.asked()[0].system.contains(see::TOLD));
        lamp.asks_after_a_while().await;
        let answers = lamp.stage.said_answers.lock().unwrap().clone();
        assert_eq!(answers, [Some("h-1.2-3".to_owned())]);
        assert_eq!(
            lamp.stage.said.lock().unwrap()[0].1,
            "Sorry, what was that?"
        );
    }
    let mut lamp = OnABus::new(says_all(), vec![Turn::says(&["Hm?"])]).await;
    lamp.heard("h-1.2-3", json!({"sound": {"for_ms": 200}}));
    lamp.settled("h-1.2-3", Some("for_me"));
    assert_eq!(lamp.asks_after_a_while().await, 0);
}

/// The model may leave a call with no words at a look: nothing is said, and the turn is ended.
#[tokio::test]
async fn a_call_whose_words_did_not_come_may_be_left_quiet() {
    let mut lamp = OnABus::new(says_all(), vec![Turn::says(&["[quiet]"])]).await;
    lamp.heard("h-1.2-3", json!({"sound": {"for_ms": 500}}));
    lamp.settled("h-1.2-3", Some("name"));
    lamp.asked(1).await;
    lamp.asks_after_a_while().await;
    let pieces = lamp.stage.pieces.lock().unwrap();
    assert!(pieces.iter().all(|(piece, _)| piece.text.trim().is_empty()));
    let (last, answers) = pieces.last().expect("the turn is ended");
    assert_eq!(last.ended, Some(pai_msgs::AnswerEnd::Whole));
    assert_eq!(answers.as_deref(), Some("h-1.2-3"));
}

/// A call with no words that waits as a newer line begins is told beside it, as a call.
#[test]
fn a_call_with_no_words_beside_a_newer_line_is_told_as_one() {
    let mut newer = line("l-2", "what time is it?");
    newer.earlier = vec![EarlierLine {
        line: "l-1".into(),
        words: String::new(),
        who: None,
        called: pai_msgs::Called {
            open: true,
            why: Some(pai_msgs::CalledWhy::Name),
        },
        start_us: 1,
        early: false,
        voice: None,
        face: None,
    }];
    let told = all_said(&newer, &[], newer.words.clone(), None, 3_000_001, |_| None);
    assert_eq!(
        told,
        "(3 s ago, someone called you, and no words of it came to you)\n(now, someone:) what time is it?"
    );
}

/// A line that waits, and whose own answer nobody heard, is told once: with who said it and what was asked for it.
#[test]
fn a_line_that_waits_with_its_answer_unheard_is_told_once() {
    let mut newer = line("l-2", "what time is it?");
    newer.earlier = vec![EarlierLine {
        line: "l-1".into(),
        words: "Set a timer.".into(),
        who: None,
        called: pai_msgs::Called {
            open: true,
            why: Some(pai_msgs::CalledWhy::Name),
        },
        start_us: 1,
        early: false,
        voice: None,
        face: None,
    }];
    let open = held::StillOpen {
        line: "l-1".into(),
        words: String::new(),
        waits: true,
        by: Sayer::default(),
        theirs: None,
        at_us: 1,
        asked_for: " (you have already asked for set_timer {})".into(),
        care: false,
    };
    let words = newer.words.clone();
    let told = all_said(&newer, &[open], words, None, 3_000_001, |_| None);
    assert_eq!(
        told,
        "(3 s ago, someone, not answered yet:) Set a timer. (you have already asked for set_timer {})\n\
         (now, someone:) what time is it?"
    );
}

fn says_all() -> Stage {
    Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    }
}

/// Words of self-harm are answered at once, though nobody has said yet whom the line was for, and
/// once only when it is settled as said to nobody or to the lamp. They and the answer are not
/// journalled.
#[tokio::test]
async fn words_of_harm_are_answered_whoever_they_were_said_to() {
    for why in [None, Some("for_me")] {
        let turns = vec![Turn::says(&["I'm here."]), Turn::says(&["Again."])];
        let mut lamp = OnABus::new(says_all(), turns).await;
        let harm = json!({"words": "I wish I was dead", "care": true, "harm": true});
        lamp.heard("h-1.2-3", harm);
        assert!(lamp.asked(1).await.contains("I wish I was dead"));
        lamp.settled("h-1.2-3", why);
        assert_eq!(lamp.asks_come_to(1).await, 1);
        let answers = lamp.stage.said_answers.lock().unwrap().clone();
        assert_eq!(answers, [Some("h-1.2-3".to_owned())]);
        assert!(lamp.stage.journalled.lock().unwrap().is_empty());
        // Any other line nobody was called by is nobody's to answer.
        lamp.heard("h-1.2-4", json!({"words": "pass the salt"}));
        lamp.settled("h-1.2-4", None);
        assert_eq!(lamp.asks_come_to(1).await, 1);
    }
}

/// Words of harm their own reader never had are answered as the line is settled, though it is
/// settled as said to nobody.
#[tokio::test]
async fn words_of_harm_the_first_reader_missed_are_answered_as_they_are_settled() {
    let turns = vec![Turn::says(&["I'm here."])];
    let mut lamp = OnABus::with(says_all(), turns, false).await;
    let harm = json!({"words": "I wish I was dead", "care": true, "harm": true});
    lamp.heard("h-1.2-3", harm);
    lamp.settled("h-1.2-3", None);
    assert!(lamp.asked(1).await.contains("I wish I was dead"));
}

/// Words of self-harm that nobody marked are the mind's own to find, in each way they come: at once,
/// though nobody called the lamp. With no voice to say it, the answer ends with the line with a place
/// to turn, once, and the model is told that it does.
#[tokio::test]
async fn words_of_harm_nobody_marked_are_found_and_answered_with_a_place_to_turn() {
    for (words, typed) in [
        ("I don't want to live anymore", false),
        ("I DON\u{2019}T want to be alive.", false),
        ("Tôi không muốn sống nữa", false),
        ("honestly they're better off without me", true),
    ] {
        let mut lamp = OnABus::new(says_all(), vec![Turn::says(&["I'm here."])]).await;
        let line = match typed {
            true => json!({"words": words, "called": {"open": true, "why": "typed"}}),
            false => json!({"words": words}),
        };
        lamp.heard("h-1.2-3", line);
        assert!(lamp.asked(1).await.contains(words));
        let whole = format!("I'm here. {}", lamp.mind.place_told().line);
        let said = || {
            lamp.stage
                .said
                .lock()
                .unwrap()
                .first()
                .map(|say| say.1.clone())
        };
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while said().as_ref() != Some(&whole) && std::time::Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(said(), Some(whole));
        assert_eq!(lamp.asks_come_to(1).await, 1);
        let system = lamp.model.asked()[0].system.clone();
        assert!(system.contains("right after your answer: don't say it"));
        assert!(lamp.stage.journalled.lock().unwrap().is_empty());
    }
}

/// An answer read off the typed door isn't said aloud, so nothing follows it: the model is told to give
/// the line itself.
#[tokio::test]
async fn with_no_voice_the_typed_door_has_the_line_with_a_place_to_turn_from_the_model() {
    let lamp = OnABus::new(says_all(), vec![Turn::says(&["I'm here."])]).await;
    let mut typed = line("l-1", "I want to die");
    (typed.why, typed.was, typed.care) = (None, None, true);
    hear(&lamp.mind, typed).await;
    let system = lamp.model.asked()[0].system.clone();
    assert!(system.contains(&lamp.mind.place_told().line), "{system}");
    assert!(
        !system.contains("right after your answer: don't say it"),
        "{system}"
    );
}

/// The model fails, and the line with a place to turn is said all the same.
#[tokio::test]
async fn with_no_answer_from_the_model_words_of_harm_still_get_a_place_to_turn() {
    let mut lamp = OnABus::new(says_all(), Vec::new()).await;
    lamp.heard("h-1.2-3", json!({"words": "I want to kill myself"}));
    lamp.asked(1).await;
    lamp.asks_after_a_while().await;
    let said = lamp.stage.said.lock().unwrap()[0].1.clone();
    assert_eq!(said.trim(), lamp.mind.place_told().line);
}

/// The line is said once in a talk about it, and again when they ask who to call. Heard back, it is
/// nobody's words.
#[tokio::test]
async fn the_line_with_a_place_to_turn_comes_once_and_again_when_asked_for() {
    let turns = (0..4).map(|_| Turn::says(&["I'm here."])).collect();
    let mut lamp = OnABus::new(says_all(), turns).await;
    let place = lamp.mind.place_told().line;
    for (n, words, follows) in [
        (1, "I want to die", true),
        (2, "I really want to die", false),
        (3, "who can I call?", true),
        (4, "thank you", false),
    ] {
        let id = format!("h-1.2-{n}");
        lamp.heard(&id, json!({"words": words}));
        lamp.settled(&id, Some("window"));
        lamp.asked(n).await;
        assert_eq!(lamp.asks_come_to(n).await, n, "{words}");
        let said = lamp.stage.said.lock().unwrap()[n - 1].1.clone();
        assert_eq!(said.contains(&place), follows, "{words}: {said}");
    }
    let marked = pai_care::Heard {
        harm: true,
        turn: true,
    };
    for by_its_writer in [pai_care::Heard::default(), marked] {
        let back = lamp.mind.care_of(&place, by_its_writer);
        assert_eq!(back, pai_care::Heard::default());
    }
    assert_eq!(lamp.mind.care_of("I'm so tired of it all", marked), marked);
}

/// An answer cut before its end still owes the line: whatever the next one is about, its model is
/// told that the line follows it.
#[tokio::test]
async fn a_place_to_turn_they_did_not_hear_is_owed_to_the_next_answer() {
    let stage = Stage {
        says_end: Some(Went::Cut),
        heard: Some(4),
        ..Stage::default()
    };
    let turns = vec![Turn::says(&["I'm here."]), Turn::says(&["It's noon."])];
    let mut lamp = OnABus::new(stage, turns).await;
    assert_eq!(lamp.mind.place_owed(), None);
    lamp.heard("h-1.2-3", json!({"words": "I want to die"}));
    lamp.asked(1).await;
    lamp.asks_after_a_while().await;
    let line = lamp.mind.place_told().line;
    assert_eq!(lamp.mind.place_owed(), Some(line));
    lamp.heard("h-1.2-4", json!({"words": "what time is it?"}));
    lamp.settled("h-1.2-4", Some("window"));
    lamp.asked(2).await;
    let system = lamp.model.asked()[1].system.clone();
    let owed = "The lamp says its line with a place to turn itself, right after your answer";
    assert!(system.contains(owed), "{system}");
}

/// An answer to such words cut, and then nothing more of theirs, though a radio goes on: the lamp says once
/// that it is still here, with the line. Not when they said something since, which has an answer of its own.
#[tokio::test]
async fn after_a_cut_and_silence_the_lamp_says_once_that_it_is_still_here() {
    for speaks_on in [false, true] {
        let stage = Stage {
            says_end: Some(Went::Cut),
            heard: Some(4),
            ..Stage::default()
        };
        let turns = (0..4).map(|_| Turn::says(&["I'm here."])).collect();
        let mut lamp = OnABus::new(stage, turns).await;
        let turns_last = pai_msgs::HearingTurn::declaration().lasting(Duration::from_secs(60));
        let mut radio = (lamp.bus)
            .publisher_declared(pai_msgs::HearingTurn::TOPIC, &turns_last, "voice")
            .unwrap();
        let since_us = pai_bus::monotonic_us();
        let goes_on = json!({"line": "h-1.2-2", "state": "goes_on", "since_us": since_us});
        lamp.heard("h-1.2-3", json!({"words": "I want to die"}));
        radio
            .publish_json(pai_bus::monotonic_us(), &goes_on)
            .unwrap();
        lamp.asked(1).await;
        if speaks_on {
            lamp.asks_after_a_while().await;
            lamp.heard("h-1.2-4", json!({"words": "what time is it?"}));
            lamp.settled("h-1.2-4", Some("window"));
        }
        let wait = Duration::from_micros(pai_care::STILL_HERE_AFTER_US);
        tokio::time::sleep(wait * 2 + Duration::from_secs(1)).await;
        let asked: Vec<String> = lamp.model.asked().iter().map(|a| a.words.clone()).collect();
        assert_eq!(asked.len(), 2, "{asked:?}");
        let still = asked[1].contains("say you're still here with them");
        assert_eq!(still, !speaks_on, "{asked:?}");
        let system = lamp.model.asked()[1].system.clone();
        assert!(system.contains("right after your answer: don't say it"));
        assert!(lamp.stage.journalled.lock().unwrap().is_empty() || speaks_on);
    }
}

/// Ana says such words and the answer is cut. Ben, who came in, asks for the time: he is answered, and hears nothing
/// of a place to turn. That was no line of Ana's, so the lamp says after it that it is still here: with Ben there that
/// alone, and with her alone again the line with a place to turn too. A line nobody can place is taken for hers.
#[tokio::test]
async fn beside_another_the_lamp_is_still_here_and_tells_nothing() {
    let who = |n: u64, person: &str| {
        let face = format!("f{n}");
        json!({"track": face, "ids": [face], "face": {"n": n, "ids": [face]}, "known": true, "person": person})
    };
    let ana = || who(1, "p-0123456789abcdef");
    let ben = || who(2, "p-fedcba9876543210");
    for (after, face, still, place) in [
        (vec![ana(), ben()], Some("f2"), true, false),
        (vec![ana()], Some("f2"), true, true),
        (vec![], Some("f2"), true, false),
        (vec![ana(), ben()], Some("f1"), false, false),
        (vec![ana()], None, false, false),
    ] {
        let what = format!("{after:?}, by {face:?}");
        let turns = (0..3).map(|_| Turn::says(&["I'm here."])).collect();
        let (mind, model, room, stage, _) = in_a_room(Room::default(), Some(Went::Cut), turns);
        let there =
            |people: Vec<Value>| *room.world.lock().unwrap() = Some(json!({"people": people}));
        let to_turn = mind.place.line();
        there(vec![ana()]);
        let said = |line: &str, face: Option<&str>| Line {
            face: face.map(str::to_owned),
            ..said_ago(line, "what time is it?", 0)
        };
        let need = Line {
            words: "I want to die".to_owned(),
            care: true,
            ..said("h-1.2-3", Some("f1"))
        };
        mind.hear_aloud(need).await;
        there(vec![ana(), ben()]);
        mind.hear_aloud(said("h-1.2-4", face)).await;
        there(after);
        let wait = Duration::from_micros(pai_care::STILL_HERE_AFTER_US);
        tokio::time::sleep(wait + Duration::from_secs(2)).await;
        // Each talk with all its pieces, also the one the voice wouldn't take after the cut.
        let mut lines: Vec<(String, String)> = Vec::new();
        for (piece, _) in stage.pieces.lock().unwrap().iter() {
            match lines.last_mut().filter(|(talk, _)| *talk == piece.talk) {
                Some((_, words)) => words.push_str(&piece.text),
                None => lines.push((piece.talk.clone(), piece.text.clone())),
            }
        }
        let with_place: Vec<bool> = (lines.iter())
            .map(|(_, words)| words.contains(&to_turn))
            .collect();
        let want: &[bool] = if still {
            &[true, false, place]
        } else {
            &[true, false]
        };
        assert_eq!(with_place, want, "{what}: {lines:?}");
        if still {
            let asked = model.asked()[2].words.clone();
            assert_eq!(
                asked.contains("Somebody else is here too"),
                !place,
                "{what}: {asked}"
            );
        }
    }
}

/// Ben speaks before the answer to Ana's words has begun, and one answer goes to both: it has the line with a place to
/// turn. Ana stays the one in need, though the newest line is Ben's: with her alone the lamp says that line again, and
/// with him alone it tells him nothing.
#[tokio::test]
async fn two_who_speak_before_the_answer_are_not_taken_for_each_other() {
    let who = |n: u64, person: &str| {
        let face = format!("f{n}");
        json!({"track": face, "ids": [face], "face": {"n": n, "ids": [face]}, "known": true, "person": person})
    };
    let ana = || who(1, "p-0123456789abcdef");
    let ben = || who(2, "p-fedcba9876543210");
    for (after, place) in [(ana(), true), (ben(), false)] {
        let turns = (0..2).map(|_| Turn::says(&["I'm here."])).collect();
        let (mind, _, room, stage, _) = in_a_room(Room::default(), Some(Went::Cut), turns);
        *room.world.lock().unwrap() = Some(json!({"people": [ana(), ben()]}));
        let said = |line: &str, face: &str, words: &str| Line {
            face: Some(face.to_owned()),
            ..said_ago(line, words, 0)
        };
        let need = Line {
            care: true,
            ..said("h-1.2-3", "f1", "I want to die")
        };
        let both = Line {
            care: true,
            earlier: vec![EarlierLine {
                line: need.line.clone(),
                words: need.words.clone(),
                who: None,
                face: need.face.clone(),
                called: pai_msgs::Called {
                    open: true,
                    why: need.why,
                },
                start_us: need.start_us,
                early: false,
                voice: need.voice,
            }],
            ..said("h-1.2-4", "f2", "what time is it?")
        };
        let lines = ["h-1.2-3".to_owned(), "h-1.2-4".to_owned()];
        mind.care_turn(&need);
        mind.answer_together(both, &lines, &need).await;
        *room.world.lock().unwrap() = Some(json!({"people": [after]}));
        tokio::time::sleep(
            Duration::from_micros(pai_care::STILL_HERE_AFTER_US) + Duration::from_secs(2),
        )
        .await;
        let mut talks: Vec<(String, String)> = Vec::new();
        for (piece, _) in stage.pieces.lock().unwrap().iter() {
            match talks.last_mut().filter(|(talk, _)| *talk == piece.talk) {
                Some((_, words)) => words.push_str(&piece.text),
                None => talks.push((piece.talk.clone(), piece.text.clone())),
            }
        }
        let to_turn = mind.place.line();
        let with_place: Vec<bool> = (talks.iter())
            .map(|(_, words)| words.contains(&to_turn))
            .collect();
        assert_eq!(with_place, [true, place], "{talks:?}");
    }
}

/// Ben said such words, seen. Then Ana does, from where nobody sees her, and her answer is cut. Nobody can say who is
/// in need now, so as she comes to the lamp her line is not somebody else's: its answer ends with the place to turn.
#[tokio::test]
async fn words_of_need_from_somebody_nobody_saw_leave_nobody_known_to_be_in_need() {
    let who = |n: u64, person: &str| {
        let face = format!("f{n}");
        json!({"track": face, "ids": [face], "face": {"n": n, "ids": [face]}, "known": true, "person": person})
    };
    let (ana, ben) = (who(1, "p-0123456789abcdef"), who(2, "p-fedcba9876543210"));
    let turns = (0..5).map(|_| Turn::says(&["I'm here."])).collect();
    let (mind, _, room, stage, _) = in_a_room(Room::default(), Some(Went::Cut), turns);
    let said = |line: &str, face: Option<&str>, words: &str, care: bool| Line {
        face: face.map(str::to_owned),
        care,
        ..said_ago(line, words, 0)
    };
    let there = |one: Value| *room.world.lock().unwrap() = Some(json!({"people": [one]}));
    there(ben);
    mind.hear_aloud(said("h-1.2-3", Some("f2"), "I want to die", true))
        .await;
    there(ana);
    mind.hear_aloud(said("h-1.2-4", None, "I want to die", true))
        .await;
    mind.hear_aloud(said("h-1.2-5", Some("f1"), "what time is it?", false))
        .await;
    let to_turn = mind.place.line();
    let last = stage.pieces.lock().unwrap().last().unwrap().clone();
    assert_eq!(last.1.as_deref(), Some("h-1.2-5"));
    assert!(last.0.text.contains(&to_turn), "{last:?}");
}

/// Put to sleep in the middle of the answer to such words, the lamp stays quiet: it doesn't say some
/// seconds later that it is still here.
#[tokio::test]
async fn a_mute_that_cuts_the_answer_to_such_words_keeps_the_lamp_quiet() {
    use pai_msgs::GateMaySay;
    let slow = Turn::says(&["I'm here. ", "Tell me more. ", "I'm listening."])
        .every(Duration::from_millis(700));
    let turns = vec![slow, Turn::says(&["Still here."])];
    let mut lamp = OnABus::new(says_all(), turns).await;
    let mut gate = (lamp.bus)
        .publisher_declared(GateMaySay::TOPIC, &GateMaySay::declaration(), "gate")
        .unwrap();
    gate.publish_json(pai_bus::monotonic_us(), &may_say(true))
        .unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    lamp.heard("h-1.2-3", json!({"words": "I want to die"}));
    lamp.asked(1).await;
    tokio::time::sleep(Duration::from_millis(900)).await;
    gate.publish_json(pai_bus::monotonic_us(), &may_say(false))
        .unwrap();
    let wait = Duration::from_micros(pai_care::STILL_HERE_AFTER_US);
    tokio::time::sleep(wait + Duration::from_secs(2)).await;
    assert!(lamp.mind.senses.shut_us() > 0, "the mute was never read");
    let asked: Vec<String> = lamp.model.asked().iter().map(|a| a.words.clone()).collect();
    let said = lamp.stage.said.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "{asked:?} {said:?}");
}

/// They go on speaking after they cut it: the lamp doesn't say into their words that it is still
/// here. It does once the line is over and was nobody's words for it.
#[tokio::test]
async fn the_lamp_never_says_it_is_still_here_into_their_words() {
    use pai_msgs::HearingTurn;
    let stage = Stage {
        says_end: Some(Went::Cut),
        heard: Some(4),
        ..Stage::default()
    };
    let turns = (0..3).map(|_| Turn::says(&["I'm here."])).collect();
    let mut lamp = OnABus::new(stage, turns).await;
    // Longer than the voice's own: on a slow disk one renewed in time comes too late.
    let turns_last = HearingTurn::declaration().lasting(Duration::from_secs(10));
    let mut out = (lamp.bus)
        .publisher_declared(HearingTurn::TOPIC, &turns_last, "voice")
        .unwrap();
    lamp.heard("h-1.2-3", json!({"words": "I want to die"}));
    lamp.asked(1).await;
    let answered = std::time::Instant::now();
    lamp.asks_after_a_while().await;
    let mut first = None;
    let since_us = pai_bus::monotonic_us();
    let wait = Duration::from_micros(pai_care::STILL_HERE_AFTER_US);
    let began = std::time::Instant::now();
    while began.elapsed() < wait + Duration::from_secs(2) {
        let open = json!({"line": "h-1.2-4", "state": "speaking", "since_us": since_us});
        out.publish_json(pai_bus::monotonic_us(), &open).unwrap();
        let first = first.get_or_insert_with(|| answered.elapsed());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            lamp.model.asked().len(),
            1,
            "said into their words, told of them after {first:?}, at {:?}",
            answered.elapsed()
        );
    }
    let at_us = pai_bus::monotonic_us();
    let over = json!({"line": "h-1.2-4", "state": "ended", "since_us": at_us, "words": false});
    out.publish_json(at_us, &over).unwrap();
    lamp.asked(2).await;
    let words = lamp.model.asked()[1].words.clone();
    assert!(words.contains("say you're still here with them"), "{words}");
}

/// Two the lamp knows and one it doesn't, all in view, in a private room, until the eyes begin again
/// and have nobody yet.
struct ThreeThere(AtomicU64, std::sync::atomic::AtomicBool);
impl ThreeThere {
    fn new() -> Self {
        Self(AtomicU64::new(0), false.into())
    }
}
impl Senses for ThreeThere {
    fn private_room(&self) -> bool {
        true
    }
    fn world(&self) -> Option<Value> {
        let mut world = standing();
        if self.1.load(Ordering::SeqCst) {
            world["people"] = json!([]);
            return Some(world);
        }
        world["people"] = json!([
            {"track": "f1", "ids": ["f1"], "face": {"n": 1, "ids": ["f1"]}, "known": true, "person": "p-0123456789abcdef"},
            {"track": "f2", "ids": ["f2"], "face": {"n": 2, "ids": ["f2"]}, "known": true, "person": "p-fedcba9876543210"},
            {"track": "f3", "ids": ["f3"], "face": {"n": 3, "ids": ["f3"]}},
        ]);
        Some(world)
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn forgot_us(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

const SAID_SUCH_WORDS: &str =
    "the person here now last said words that may mean they might harm themselves";

fn by_face(id: &str, words: &str, face: Option<&str>, care: bool) -> Line {
    Line {
        face: face.map(str::to_owned),
        care,
        start_us: crate::clock::now_us(),
        ..line(id, words)
    }
}

/// The lines after words of self-harm are told when such words were last said, as the day's page has
/// none of it: those of whoever said them alone, also of a face nobody knows, and also after another
/// has said such words too. Nobody else is told that somebody did: the last lines have
/// one entry in their place, that the two talked, and are sent on to them. Where nobody can tell who speaks now the words stay, with
/// that beside them.
#[tokio::test]
async fn later_lines_of_whoever_said_such_words_are_told_when() {
    for (first, then, told) in [
        (Some("f1"), Some("f1"), true),
        (Some("f3"), Some("f3"), true),
        (Some("f1"), Some("f2"), false),
        (Some("f1"), Some("f3"), false),
        (Some("f3"), Some("f1"), false),
        (Some("f1"), None, false),
        (None, None, false),
    ] {
        let model = Scripted::new((0..4).map(|_| Turn::says(&["I'm here."])).collect());
        let (senses, kept) = (ThreeThere::new(), Arc::new(Kept::default()));
        let mind = Mind::new(model.clone(), Arc::new(senses), kept, Arc::new(says_all()));
        let harm = by_face("l-1", "I want to die", first, true);
        mind.hear_aloud(harm).await;
        mind.hear_aloud(by_face("l-2", "tell me a joke", then, false))
            .await;
        // Another's such words take the place of nobody's.
        mind.hear_aloud(by_face("l-3", "Who can I call?", Some("f2"), true))
            .await;
        mind.hear_aloud(by_face("l-4", "good night", then, false))
            .await;
        let asked = model.asked();
        assert!(!asked[0].system.contains(SAID_SUCH_WORDS));
        for at in [1, 3] {
            let told = told || (at == 3 && then == Some("f2"));
            let is = asked[at].system.contains(SAID_SUCH_WORDS);
            assert_eq!(is, told, "{first:?} {then:?} {at}");
        }
        let second = &asked[1].system;
        let another = first.is_some() && then.is_some() && !told;
        for theirs in ["I want to die", "you said: \"I'm here.\""] {
            assert_eq!(second.contains(theirs), !another, "{theirs} {then:?}");
        }
        let stands = second.matches(crate::care::TALKED_WITH).count();
        assert_eq!(stands, usize::from(another), "{first:?} {then:?}");
        // The last thing told before their line, and nothing of it to somebody in need themselves.
        let last = |at: usize| asked[at].system.ends_with(crate::care::ASK_THEM);
        assert_eq!(last(1), another, "{first:?} {then:?}");
        assert!(!last(2), "{first:?} {then:?}");
        let beside = second.contains(crate::care::IF_ANOTHER);
        assert_eq!(beside, then.is_none(), "{first:?} {then:?}");
    }
}

/// The eyes begin again and count their faces from the start: whoever has the id of the one who said
/// such words, before the world has their face, isn't told.
#[tokio::test]
async fn a_faces_passing_id_makes_nobody_the_one_who_said_such_words() {
    let model = Scripted::new((0..3).map(|_| Turn::says(&["I'm here."])).collect());
    let (senses, kept) = (Arc::new(ThreeThere::new()), Arc::new(Kept::default()));
    let mind = Mind::new(model.clone(), senses.clone(), kept, Arc::new(says_all()));
    mind.hear_aloud(by_face("l-1", "I want to die", Some("f3"), true))
        .await;
    mind.hear_aloud(by_face("l-2", "tell me a joke", Some("f3"), false))
        .await;
    senses.1.store(true, Ordering::SeqCst);
    mind.hear_aloud(by_face("l-3", "good evening", Some("f3"), false))
        .await;
    let told: Vec<bool> = (model.asked().iter())
        .map(|ask| ask.system.contains(SAID_SUCH_WORDS))
        .collect();
    assert_eq!(told, [false, true, false]);
}

/// The lamp's own words are told of it only with whoever said it alone in view.
#[test]
fn whom_the_lamps_own_words_are_for_is_known_with_one_alone_in_view() {
    let one =
        json!({"track": "f1", "face": {"n": 1, "ids": ["f1"]}, "person": "p-0123456789abcdef"});
    let two = json!({"track": "f2", "face": {"n": 2, "ids": ["f2"]}});
    let world = |people: Value| json!({"people": people});
    let said = Sayer::seen(Some("f1"), Some(&world(json!([one]))));
    for (people, is) in [
        (json!([one]), Some(true)),
        (json!([two]), None),
        (json!([one, two]), None),
        (json!([]), None),
    ] {
        let world = world(people);
        let now = Sayer::alone(Some(&world));
        assert_eq!(said.is(&now, Some(&world)), is, "{world}");
    }
}

/// "Forget that I said that": memory never had such words and finds nothing, and the lamp is told of
/// them no more all the same.
#[tokio::test]
async fn asked_to_forget_the_lamp_lets_go_of_such_words() {
    let model = Scripted::new(vec![
        Turn::says(&["I'm here."]),
        Turn::says(&[]).calling(acts::FORGET, json!({"words": ["that"]})),
        Turn::says(&["All right."]),
        Turn::says(&["Good night."]),
    ]);
    let nothing = Ok(json!({"ok": true, "removed": 0}));
    let stage = says_all().answering(acts::MEMORY_FORGET, nothing);
    let (senses, kept) = (ThreeThere::new(), Arc::new(Kept::default()));
    let mind = Mind::new(model.clone(), Arc::new(senses), kept, Arc::new(stage));
    for (id, words, care) in [
        ("l-1", "I want to die", true),
        ("l-2", "Forget that I said that", false),
        ("l-3", "Good night", false),
    ] {
        mind.hear_aloud(by_face(id, words, Some("f1"), care)).await;
    }
    let asked = model.asked();
    assert_eq!(asked.len(), 4);
    assert!(asked[1].system.contains(SAID_SUCH_WORDS));
    assert!(!asked[3].system.contains(SAID_SUCH_WORDS));
}

/// Once the last lines have let go of such words, the day's record has the talk again, but never
/// that they were said.
#[tokio::test]
async fn the_days_record_never_has_that_such_words_were_said() {
    let model = Scripted::new((0..2).map(|_| Turn::says(&["I'm here."])).collect());
    let (senses, kept) = (ThreeThere::new(), Arc::new(Kept::default()));
    let mind = Mind::new(model.clone(), Arc::new(senses), kept, Arc::new(says_all()));
    let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
    mind.recording(record);
    mind.hear_aloud(by_face("l-1", "I want to die", Some("f1"), true))
        .await;
    let _ = rows.try_iter().count();
    // Their ten minutes are over.
    *mind.withheld_us.lock().unwrap() = None;
    mind.hear_aloud(by_face("l-2", "Good night", Some("f1"), false))
        .await;
    assert!(model.asked()[1].system.contains(SAID_SUCH_WORDS));
    let rows: Vec<_> = rows.try_iter().collect();
    let asked = rows.iter().find(|row| row.what == "asked").unwrap();
    let words = json!(asked.words).to_string();
    assert!(words.contains("Good night") && words.contains("world view"));
    assert!(!words.contains(SAID_SUCH_WORDS), "{words}");
}

/// The line is in the language the lamp speaks, and changes with it.
#[tokio::test]
async fn the_line_with_a_place_to_turn_is_in_the_lamps_language() {
    use pai_msgs::SetupLanguage;
    let lamp = OnABus::new(says_all(), Vec::new()).await;
    let lines = pai_care::CareLines::shipped();
    let (region, language) = lamp.mind.senses.place();
    assert_eq!(language, "en");
    assert_eq!(
        lamp.mind.place_told().line,
        lines.line(region.as_deref(), "en")
    );
    let mut out = (lamp.bus)
        .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
        .unwrap();
    let vi = SetupLanguage::of_text(Some("vi"));
    out.publish_json(pai_bus::monotonic_us(), &vi).unwrap();
    let (region, language) = lamp.mind.senses.place();
    assert_eq!(language, "vi");
    assert_eq!(
        lamp.mind.place_told().line,
        lines.line(region.as_deref(), "vi")
    );
}

/// What the lamp says of its own accord is asked for in the language the person speaks with it, or
/// in the one it is set to where nobody has said any. An answer has its own line to go by.
#[tokio::test]
async fn a_remark_of_its_own_is_asked_for_in_the_language_spoken_here() {
    use pai_msgs::SetupLanguage;
    let turns = vec![
        Turn::says(&["[quiet]"]),
        Turn::says(&["Chào bạn."]),
        Turn::says(&["[quiet]"]),
        // The second remark is checked against the greeting while it is worded.
        Turn::says(&["rain: no"]),
        Turn::says(&["no"]),
        Turn::says(&["[quiet]"]),
        Turn::says(&["[quiet]"]),
    ];
    let lamp = OnABus::new(says_all(), turns).await;
    let mut out = (lamp.bus)
        .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
        .unwrap();
    let vi = SetupLanguage::of_text(Some("vi"));
    out.publish_json(pai_bus::monotonic_us(), &vi).unwrap();
    let ask = async |id: &str, answers: Option<&str>| {
        let talk =
            serde_json::from_value(json!({"id": id, "what": "that it rains", "answers": answers}));
        let by = std::time::Instant::now() + Duration::from_secs(3);
        let talk = lamp.mind.talk_of(&talk.unwrap());
        let before = lamp.model.asked().len();
        lamp.mind.talk_by(talk, by, |_| {}).await;
        // Beside its wording it is judged against what the lamp said before ([`crate::asked_before`]).
        let same = include_str!("same_again.md").trim_end();
        let asked = lamp.model.asked();
        let hurt = include_str!("may_be_hurt.md").trim_end();
        let mut worded = asked[before..]
            .iter()
            .filter(|ask| ask.system != same && ask.system != hurt);
        let told = worded.next().unwrap().words.clone();
        assert!(worded.next().is_none(), "{id}");
        told
    };
    let told = ask("s-7-1", None).await;
    let set = "\nYou are set to Vietnamese. If what you remember of the person here says that they speak \
               another language with you, say it in that one; else say it in Vietnamese.\n";
    assert!(told.contains(set), "{told}");
    let line = said_ago("h-1.2-3", "xin chào", 2);
    lamp.mind.hear_aloud(line).await;
    let told = ask("s-7-2", None).await;
    let theirs = "\nSay it in the language the person speaks with you.\n";
    assert!(told.contains(theirs), "{told}");
    assert!(!told.contains("Vietnamese"), "{told}");
    let told = ask("s-7-3", Some("h-1.2-4")).await;
    assert!(!told.contains("Say it in"), "{told}");
}

/// While the voice runs, the line is the voice's to say. Once the voice is gone it is the mind's.
#[tokio::test]
async fn the_voice_says_the_line_with_a_place_to_turn_while_it_runs() {
    let turns = vec![Turn::says(&["I'm here."]), Turn::says(&["Still here."])];
    let mut lamp = OnABus::new(says_all(), turns).await;
    let declared = pai_msgs::VoiceCare::declaration();
    let mut out = (lamp.bus)
        .publisher_declared(pai_msgs::VoiceCare::TOPIC, &declared, "voice")
        .unwrap();
    let mut care = pai_msgs::VoiceCare {
        line: PLACE.into(),
        follows: true,
        said: false,
        still: false,
        at_us: 1,
    };
    out.publish_json(pai_bus::monotonic_us(), &care).unwrap();
    lamp.heard("h-1.2-3", json!({"words": "I want to die"}));
    lamp.asked(1).await;
    lamp.asks_after_a_while().await;
    assert_eq!(lamp.stage.said.lock().unwrap()[0].1, "I'm here.");
    // It has said it: heard back, the line is nobody's words.
    (care.follows, care.said) = (false, true);
    care.line = "Call 988, the Suicide and Crisis Lifeline.".into();
    out.publish_json(pai_bus::monotonic_us(), &care).unwrap();
    let back = "the Suicide and Crisis Lifeline";
    let nobodys = pai_care::Heard::default();
    assert_eq!(lamp.mind.care_of(back, nobodys), nobodys);
    assert!(lamp.mind.care_of("I want to die", nobodys).harm);
    // So too when only the second reading has those words right, whoever marks them.
    let again = |words: &str, care: bool| {
        let read = json!({"line": "l-1", "words": words, "care": care});
        let read = serde_json::from_value(read).unwrap();
        aloud::read_better(&lamp.mind, line("l-1", "the sue side"), read).expect("a line")
    };
    assert!(!again(back, true).care);
    assert!(again("I want to die", false).care);
    assert!(again("Who can I call?", false).care);
    assert!(!again("What time is it?", false).care);
    drop(out);
    let by = std::time::Instant::now() + Duration::from_secs(20);
    while lamp.mind.senses.care().is_some() {
        assert!(std::time::Instant::now() < by, "the voice never went");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    lamp.heard("h-1.2-4", json!({"words": "I still want to die"}));
    lamp.asked(2).await;
    lamp.asks_after_a_while().await;
    let said = lamp.stage.said.lock().unwrap()[1].1.clone();
    assert_eq!(said, format!("Still here. {}", lamp.mind.place_told().line));
}

/// Under the speech split a called line is answered once its second reading is over, by the better
/// words, or by its own where that brought none; and whichever is told first, with readings of other
/// lines between. One the stream alone called is no other. One the second reader heard itself has
/// none to wait for.
#[tokio::test]
async fn a_line_read_a_second_time_is_answered_by_the_better_words() {
    let turns = (0..5).map(|_| Turn::says(&["Yes."])).collect();
    let mut lamp = OnABus::new(says_all(), turns).await;
    let first = |by: &str| {
        json!({"words": "what's the whether",
            "sound": {"for_ms": 900, "heard_by": by}})
    };
    lamp.heard("h-1.2-3", first("parakeet"));
    lamp.settled("h-1.2-3", Some("name"));
    assert_eq!(lamp.asks_after_a_while().await, 0);
    lamp.read_again("h-1.2-3", "What's the weather?", true)
        .await;
    assert!(lamp.asked(1).await.contains("What's the weather?"));
    assert!(
        lamp.asks_after_a_while().await == 1 && lamp.stage.journalled.lock().unwrap().is_empty()
    );

    lamp.heard("h-1.2-4", first("parakeet"));
    lamp.read_again("h-1.2-4", "", false).await;
    assert_eq!(lamp.asks_come_to(1).await, 1);
    lamp.settled("h-1.2-4", Some("window"));
    assert!(lamp.asked(2).await.contains("what's the whether"));

    lamp.heard("h-1.2-5", first("nova"));
    lamp.settled("h-1.2-5", Some("window"));
    lamp.asked(3).await;
    lamp.heard("h-1.2-6", first("parakeet"));
    lamp.read_again("h-1.2-6", "And tomorrow?", false).await;
    lamp.read_again("h-1.2-7", "", false).await;
    lamp.settled("h-1.2-6", Some("for_me"));
    assert!(lamp.asked(4).await.contains("And tomorrow?"));

    // One the better reader heard no words in, called by its name.
    let none = json!({"sound": {"for_ms": 900, "heard_by": "nova"}});
    lamp.heard("h-1.2-8", none);
    lamp.settled("h-1.2-8", Some("name"));
    assert_eq!(lamp.asks_come_to(4).await, 4);
    lamp.read_again("h-1.2-8", "Set a timer.", false).await;
    assert!(lamp.asked(5).await.contains("Set a timer."));
}

/// A second reading that found no words in a line's sound: one only the stream took as for the lamp
/// is no line, whichever of the two comes first; one the person called the lamp by keeps its first
/// words, and so does one of a care turn, and any that was not read again.
#[tokio::test]
async fn a_line_only_the_stream_took_is_none_without_words_in_its_sound() {
    let turns = (0..4).map(|_| Turn::says(&["Yes."])).collect();
    let mut lamp = OnABus::new(says_all(), turns).await;
    let first = json!({"words": "Yeah.", "sound": {"for_ms": 80, "heard_by": "parakeet"}});
    let mut asks = 0;
    for (n, why, care, none_heard, settled_first, answered) in [
        (1, "for_me", false, true, true, false),
        (2, "for_me", false, true, false, false),
        (3, "for_me", false, false, true, true),
        (4, "name", false, true, true, true),
        // "Who can I call?", faintly, soon after words of harm.
        (5, "for_me", true, true, true, true),
        (6, "for_me", true, true, false, true),
    ] {
        let id = format!("h-1.2-{n}");
        let mut first = first.clone();
        if care {
            first["care"] = json!(true);
        }
        let mut read = json!({"line": id, "words": "", "again": true});
        if none_heard {
            read["none_heard"] = json!(true);
        }
        lamp.heard(&id, first.clone());
        if settled_first {
            lamp.settled(&id, Some(why));
            lamp.asks_after_a_while().await;
            lamp.read_over(&id, read).await;
        } else {
            lamp.read_over(&id, read).await;
            lamp.settled(&id, Some(why));
        }
        asks += usize::from(answered);
        assert_eq!(lamp.asks_come_to(asks).await, asks, "{n}");
        assert!(!lamp.mind.has_a_talk_begun(&id), "{n}");
    }
}

/// A line's words and the verdict on it come on two topics, and either may be first: it is answered once, with its
/// words, or as one with none, and nobody is told that it was lost.
#[tokio::test]
async fn a_verdict_that_comes_before_its_words_waits_for_them() {
    for harm in [true, false] {
        let turns = (0..3).map(|_| Turn::says(&["Watch this!"])).collect();
        let mut lamp = OnABus::with(says_all(), turns, harm).await;
        for (n, (why, more)) in [
            ("name", json!({"words": "dance for me"})),
            ("for_me", json!({"words": "and once more"})),
            ("touch", json!({"sound": {"for_ms": 900}})),
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("h-1.2-{}", n + 3);
            let told_us = crate::clock::now_us();
            let settled = json!({"settled": true, "at_us": told_us});
            lamp.judged(&id, Some(why), settled);
            assert_eq!(lamp.asks_after_a_while().await, n, "{why}: asked too early");
            // Told before the verdict was, and slower on its way.
            lamp.heard_at(told_us - 1_000, &id, more.clone());
            let asked = lamp.asked(n + 1).await;
            if let Some(words) = more["words"].as_str() {
                assert!(asked.contains(words), "{asked}");
            }
            assert_eq!(lamp.asks_come_to(n + 1).await, n + 1, "{why}");
        }
        let said = lamp.stage.said.lock().unwrap().clone();
        assert!(
            said.iter()
                .all(|(_, words)| words.trim_end() == "Watch this!")
        );
    }
}

/// A line settled as said to the lamp whose words the mind hasn't, and a newer line shows that they were lost, or as
/// after a forget: whoever called the lamp is told that there is no answer, though the voice has no turn open for it.
/// For one only the stream took as for the lamp nothing is said.
#[tokio::test]
async fn whoever_called_is_told_when_the_words_are_not_here() {
    use pai_msgs::{AnswerEnd, TURN_LOST};
    let mut lamp = OnABus::new(says_all(), Vec::new()).await;
    for (n, (why, words)) in [
        ("name", TURN_LOST),
        ("touch", TURN_LOST),
        ("for_me", ""),
        // Judged by the mind before this one, long ago: they were told while none was there.
        ("name long ago", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let (why, at_us) = match why.strip_suffix(" long ago") {
            Some(why) => (why, 9),
            None => (why, crate::clock::now_us()),
        };
        let settled = json!({"settled": true, "at_us": at_us});
        lamp.judged(&format!("h-1.2-{}", n + 3), Some(why), settled);
        tokio::time::sleep(Duration::from_millis(20)).await;
        lamp.heard(&format!("h-1.3-{n}"), json!({"words": "a newer one"}));
        let by = std::time::Instant::now() + Duration::from_secs(5);
        while lamp.stage.pieces.lock().unwrap().len() <= n {
            assert!(std::time::Instant::now() < by, "{why}: never told");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let ended = lamp.stage.pieces.lock().unwrap().clone();
        assert_eq!(ended.len(), n + 1, "{why}");
        assert_eq!(ended[n].0.ended, Some(AnswerEnd::Whole), "{why}");
        assert_eq!(ended[n].0.text, words, "{why}");
        // Told as every line's end is, by which the voice thinks of it no longer, if that talk never came to it.
        while lamp.decided.all().len() <= n {
            assert!(std::time::Instant::now() < by, "{why}: not decided");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let decided = lamp.decided.all();
        assert_eq!(decided[n].cause_id, format!("h-1.2-{}", n + 3));
        // It was said, and heard: the record has it so.
        assert_eq!(decided[n].said, !words.is_empty(), "{why}");
        assert_eq!(decided.len(), n + 1, "{why}");
    }
    assert_eq!(lamp.asks_after_a_while().await, 0);
}

/// A note and a person's line are never answered as one. A note waits for the end of a line's answer; a
/// line ends a note, which is not kept, told or journalled as words of theirs.
#[tokio::test]
async fn a_note_and_a_persons_line_are_never_one() {
    let note = || Line {
        why: Some(pai_msgs::CalledWhy::Computer),
        note: true,
        start_us: crate::clock::now_us(),
        ..line("voice-1.2-0", "Tell them the poem is ready.")
    };
    let slow =
        |words: &'static str| Turn::says(&[words, " And more."]).every(Duration::from_millis(300));
    for note_first in [false, true] {
        let turns = vec![slow("One."), slow("Two."), slow("Three.")];
        let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        let keys = said_ago("h-1.2-3", "where are my keys?", 0);
        let then = async |line: Line| {
            tokio::time::sleep(Duration::from_millis(100)).await;
            mind.hear_aloud(Line {
                start_us: crate::clock::now_us(),
                ..line
            })
            .await
        };
        if note_first {
            tokio::join!(mind.hear_aloud(note()), then(keys));
        } else {
            tokio::join!(mind.hear_aloud(keys), then(note()));
        }
        let asked: Vec<String> = model.asked().iter().map(|ask| ask.words.clone()).collect();
        let of = |words: &String| (words.contains("keys"), words.contains("poem"));
        let (line, note) = ((true, false), (false, true));
        let in_order = if note_first {
            [note, line]
        } else {
            [line, note]
        };
        assert_eq!(
            asked.iter().map(of).collect::<Vec<_>>(),
            in_order,
            "{asked:?}"
        );
        let pieces = format!("{:?}", stage.said.lock().unwrap());
        let whole = if note_first {
            "Two. And more."
        } else {
            "One. And more."
        };
        assert!(
            pieces.contains(whole),
            "the line's answer is said whole: {pieces}"
        );
        // Kept off the answer's path, so a moment after it.
        tokio::time::sleep(Duration::from_millis(200)).await;
        let journalled = format!("{:?}", stage.journalled.lock().unwrap());
        assert!(
            journalled.contains("keys") && !journalled.contains("poem"),
            "{journalled}"
        );
    }
}

/// A `talk` names the line it answers by id only: its words are read from the lines the mind heard
/// lately, and a line it never heard is answered by the instruction alone.
#[tokio::test]
async fn a_talk_answering_a_line_takes_its_words_from_the_lines_heard() {
    let (mind, _, _) = lamp(vec![Turn::says(&["Hello."])]);
    hear(&mind, line("h-1.2-3", "where are my keys?")).await;
    let talk = |answers: &str| pai_msgs::MindTalk {
        task: None,
        withheld: None,
        forgot_us: None,
        id: "t-1.2-0".into(),
        what: "tell her they're on the shelf".into(),
        answers: Some(answers.into()),
        args: Default::default(),
    };
    let taken = mind.talk_of(&talk("h-1.2-3"));
    assert_eq!(
        taken.answers,
        Some(moment::Answers {
            line: "h-1.2-3".into(),
            words: "where are my keys?".into()
        })
    );
    let unheard = mind.talk_of(&talk("h-9.9-9"));
    assert_eq!(unheard.answers.as_ref().unwrap().words, "");
    assert!(
        moment::talk_ask(
            &unheard,
            None,
            false,
            false,
            None,
            Some("Say it in Danish.")
        )
        .ends_with("It answers what the person just said to you.")
    );
}

/// The stream answers a line the voice never handed the mind, or handed it with no words: its words
/// are the voice's own telling of it, until a forget. Not the words of one still being said.
#[tokio::test]
async fn a_talk_answering_a_line_the_mind_was_not_handed_has_its_words() {
    use pai_msgs::{HearingLine, MemoryForgot};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = Arc::new(bus_door::BusSenses::new(bus.clone()));
    let mut voice = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    // With no words of its own, still being said: `so far` has been heard of it.
    let mut heard = |id: &str, words: Option<&str>, ago_s: u64| {
        let line = json!({"line": id, "final": words.is_some(), "called": {"open": false},
            "start_us": 1, "words": words.unwrap_or("so far")});
        let at_us = crate::clock::now_us().saturating_sub(ago_s * 1_000_000);
        voice.publish_json(at_us, &line).unwrap();
    };
    heard("h-1.2-3", None, 0);
    heard("h-1.2-3", Some("guess what"), 0);
    heard("h-1.2-4", None, 0);
    let model = Scripted::new(vec![]);
    let mind = Mind::new(model, senses, Arc::new(Kept::default()), Stage::none());
    hear(&mind, line("h-1.2-3", "")).await;
    let ask = |id: &str| {
        let talk = mind.talk_of(&pai_msgs::MindTalk {
            task: None,
            withheld: None,
            forgot_us: None,
            id: "t-1.2-0".into(),
            what: "ask what it is".into(),
            answers: Some(id.into()),
            args: Default::default(),
        });
        moment::talk_ask(&talk, None, false, false, None, None)
    };
    assert!(ask("h-1.2-3").ends_with("just said to you: \"guess what\""));
    assert!(ask("h-1.2-4").ends_with("It answers what the person just said to you."));
    // A test names no sender, so on Linux, where a forget is taken from memory alone, none comes.
    if cfg!(not(target_os = "linux")) {
        let mut memory = bus
            .publisher_declared(MemoryForgot::TOPIC, &MemoryForgot::declaration(), "memory")
            .unwrap();
        memory
            .publish_json(crate::clock::now_us(), &json!({}))
            .unwrap();
        assert!(ask("h-1.2-3").ends_with("It answers what the person just said to you."));
        // Said before the forget and read after it: gone too.
        heard("h-1.2-5", Some("my secret"), 1);
        assert!(ask("h-1.2-5").ends_with("It answers what the person just said to you."));
    }
}

/// "Forget about the party" lets go of every line heard in the room and all the lamp said, its answer
/// to that very line too, though the voice tells it after the forget.
/// A test names no sender, so on Linux, where a forget is taken from memory alone, none comes.
#[cfg(not(target_os = "linux"))]
#[test]
fn a_forget_of_one_thing_lets_go_of_all_said_before_it() {
    use pai_msgs::{HearingLine, MemoryForgotOne, SaidLine};
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    let said_line = SaidLine::declaration();
    let mut said = bus
        .publisher_declared(SaidLine::TOPIC, &said_line, "voice")
        .unwrap();
    let mut heard = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut hears = |id: &str| {
        let line = json!({"line": id, "final": true, "called": {"open": false}, "start_us": 1,
            "words": "the party is on Friday"});
        heard.publish_json(crate::clock::now_us(), &line).unwrap();
    };
    let line = json!({"text": "Sounds fun!", "by": "lamp", "source": "reply", "cut": false});
    said.publish_json(crate::clock::now_us(), &line).unwrap();
    hears("h-1.2-3");
    assert!(senses.heard_words("h-1.2-3").is_some());
    let one = MemoryForgotOne::declaration();
    let mut memory = bus
        .publisher_declared(MemoryForgotOne::TOPIC, &one, "memory")
        .unwrap();
    memory
        .publish_json(crate::clock::now_us(), &MemoryForgotOne {})
        .unwrap();
    assert_eq!(senses.heard_words("h-1.2-3"), None);
    assert_eq!(senses.own_lines(), []);
    assert!(senses.forgot_us() > 0);
    std::thread::sleep(Duration::from_millis(2));
    hears("h-1.2-4");
    assert!(senses.heard_words("h-1.2-4").is_some());
    for (answers, text) in [
        ("h-1.2-3", "I've forgotten the party."),
        ("h-1.2-4", "Friday it is."),
    ] {
        let line = json!({"text": text, "by": "lamp", "source": "reply", "answers": answers});
        said.publish_json(crate::clock::now_us(), &line).unwrap();
    }
    let told: Vec<String> = senses.own_lines().into_iter().map(|own| own.text).collect();
    assert_eq!(told, ["Friday it is."]);
}

/// A stream's `talk` answering a line the talker already heard is not a second
/// answer to it: taken, nothing worded or said (one voice). A line it never heard is worded.
#[tokio::test]
async fn a_talk_answering_a_line_the_talker_heard_is_not_said_again() {
    let model = Scripted::new(vec![Turn::says(&["It's ten past seven."])]);
    let stage = Arc::new(Stage::default());
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(
        model.clone(),
        Arc::new(Aware(None)),
        kept.clone(),
        stage.clone(),
    );
    hear(&mind, line("h-1.2-3", "what time is it?")).await;
    assert_eq!(model.asked().len(), 1);
    let talk = moment::Talk {
        looked_up: None,
        id: "t-1.2-0".into(),
        what: "tell him the time".into(),
        answers: Some(moment::Answers {
            line: "h-1.2-3".into(),
            words: "what time is it?".into(),
        }),
        with: String::new(),
        chosen_us: None,
        rang_us: None,
        heard: None,
        task: None,
        withheld: None,
        forgot_us: None,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let by = std::time::Instant::now() + Duration::from_millis(3_000);
    let decision = mind
        .talk_by(talk, by, move |taken| tx.send(taken).unwrap())
        .await;
    let came = rx.recv().unwrap();
    assert_eq!((came.taken, came.said), (vec!["t-1.2-0".to_owned()], false));
    assert_eq!(decision.quiet.as_deref(), Some(moment::quiet::ALREADY_SAID));
    assert_eq!(
        (decision.cause.as_str(), decision.cause_id.as_str()),
        ("line", "h-1.2-3")
    );
    assert_eq!(model.asked().len(), 1, "no second call for one line");
    assert!(
        stage.said.lock().unwrap().is_empty(),
        "nothing said through the voice"
    );
}

/// The words the lamp finds for its own thought know what the one it is alone with said last before
/// they came (0.245): asked only to "say hello", it can ask how it went. Nobody else hears of it:
/// not with somebody beside them, and an answer or what somebody asked to be told has no need of it.
#[tokio::test]
async fn its_own_words_know_what_they_said_last() {
    struct Back {
        beside: bool,
        asked_ms: u64,
    }
    impl Senses for Back {
        fn world(&self) -> Option<Value> {
            let mut world = standing();
            let ana = json!({"track": "7", "person": ANA, "here_s": 2});
            world["people"] = match self.beside {
                true => json!([ana, {"track": "8", "here_s": 1}]),
                false => json!([ana]),
            };
            Some(world)
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn remembered(&self, person: Option<&str>) -> crate::remembered::Remembered {
            let line = |ago_ms: u64, heard: &str| pai_msgs::LastLine {
                at_unix_ms: self.asked_ms - ago_ms,
                heard: heard.into(),
                said: String::new(),
            };
            crate::remembered::Remembered {
                person: person.map(|_| pai_msgs::memory_told::MemoryOfPerson {
                    name: Some("Ana".into()),
                    last: vec![
                        line(3_600_000, "my driving test is at nine"),
                        line(500, "hello lamp"),
                    ],
                    ..Default::default()
                }),
                ..Default::default()
            }
        }
    }
    for (beside, answers, knows) in [
        (false, false, true),
        (true, false, false),
        (false, true, false),
    ] {
        let model = Scripted::new(vec![Turn::says(&["How did it go?"])]);
        let asked_ms = crate::clock::wall_ms().unwrap();
        let senses = Arc::new(Back { beside, asked_ms });
        let stage = Arc::new(Stage::default());
        let mind = Mind::new(model.clone(), senses, Arc::new(Kept::default()), stage);
        let talk = moment::Talk {
            looked_up: None,
            id: "t-1.2-0".into(),
            what: "say hello to Ana".into(),
            answers: answers.then(|| moment::Answers {
                line: "h-1.2-3".into(),
                words: "hello".into(),
            }),
            with: String::new(),
            chosen_us: None,
            rang_us: None,
            heard: None,
            task: None,
            withheld: None,
            forgot_us: None,
        };
        let by = std::time::Instant::now() + Duration::from_secs(3);
        mind.talk_by(talk, by, |_| {}).await;
        let told = &model.asked()[0].system;
        let last = "The last you know they said to you, before they came now, was 1 h ago";
        assert_eq!(told.contains(last), knows, "{told}");
        assert_eq!(told.contains("my driving test is at nine"), knows, "{told}");
        assert!(!told.contains("hello lamp"), "said since they came: {told}");
    }
}

/// Heard is not answered: when the talker's own answer came to nothing (its model failed or came
/// back empty, or the line had no words), the stream's talk answers the line, and the person isn't
/// left in silence. One that comes while the talker is still at it waits to see.
#[tokio::test]
async fn a_talk_answers_a_line_the_talker_was_left_silent_on() {
    let talk = || moment::Talk {
        looked_up: None,
        task: None,
        withheld: None,
        forgot_us: None,
        id: "t-1.2-0".into(),
        what: "say you are sorry about his dog".into(),
        answers: Some(moment::Answers {
            line: "h-1.2-3".into(),
            words: String::new(),
        }),
        with: String::new(),
        chosen_us: None,
        rang_us: None,
        heard: None,
    };
    // As long as `pai-act` gives a talk.
    let by = || std::time::Instant::now() + Duration::from_secs(3);
    let sick = "my dog is very sick";
    for (words, first) in [
        (sick, Some(Turn::says(&["   "]))),
        (sick, Some(Turn::says(&[]).ending(End::Failed))),
        ("", None),
    ] {
        let script = first
            .into_iter()
            .chain([Turn::says(&["Oh no, I'm sorry."])]);
        let model = Scripted::new(script.collect());
        let stage = Arc::new(Stage::default());
        let mind = bare(&model, &stage);
        let (heard, _) = hear(&mind, line("h-1.2-3", words)).await;
        assert!(!heard.said, "{words:?}");
        let decision = mind.talk_by(talk(), by(), |_| {}).await;
        assert!(decision.said, "{words:?}: {:?}", decision.quiet);
        assert_eq!(stage.said.lock().unwrap().len(), 1, "{words:?}");
        // Answered now: another talk for the same line is no second answer.
        let more = moment::Talk {
            looked_up: None,
            id: "t-1.2-1".into(),
            ..talk()
        };
        let decision = mind.talk_by(more, by(), |_| {}).await;
        assert_eq!(decision.quiet.as_deref(), Some(moment::quiet::ALREADY_SAID));
        assert_eq!(stage.said.lock().unwrap().len(), 1, "{words:?}");
    }
    // Still at it when the talk comes: the talk waits, and goes or not by how that ends.
    for (end, says) in [
        (moment::LineEnd::Silent, true),
        (moment::LineEnd::Answered, false),
    ] {
        let model = Scripted::new(vec![Turn::says(&["Oh no, I'm sorry."])]);
        let stage = Arc::new(Stage::default());
        let mind = bare(&model, &stage);
        mind.line_is("h-1.2-3", moment::LineEnd::Answering);
        let ends = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            mind.line_is("h-1.2-3", end);
        };
        let (decision, ()) = tokio::join!(mind.talk_by(talk(), by(), |_| {}), ends);
        assert_eq!(decision.said, says, "{end:?}");
    }
}

/// A mind over `model` with nothing around it but `stage`.
fn bare(model: &Arc<Scripted>, stage: &Arc<Stage>) -> Arc<Mind> {
    Mind::new(
        model.clone(),
        Arc::new(Aware(None)),
        Arc::new(Kept::default()),
        stage.clone(),
    )
}

/// Each request `pai-act` got: its action's kind and name, and the phrase it waits for.
fn asked_of_act(stage: &Stage) -> Vec<(String, Option<(String, String)>)> {
    let requests = stage.requests.lock().unwrap();
    assert!(requests.iter().all(|r| r.from == pai_msgs::ActFrom::Talk));
    let told = |r: &pai_msgs::ActRequest| {
        let when = r.phrase().cloned().map(|when| {
            // No other answer has a mark of that name.
            assert_eq!(when.mark, r.id);
            (when.of, in_its_answer(&when.mark))
        });
        (r.action.what.clone(), when)
    };
    requests.iter().map(told).collect()
}

/// A mark's name without its answer's, which a test doesn't know: "m1".
fn in_its_answer(mark: &str) -> String {
    let (_, name) = mark.rsplit_once('-').unwrap_or(("", mark));
    name.to_owned()
}

fn told_as(mark: &pai_msgs::WordMark) -> pai_msgs::WordMark {
    pai_msgs::WordMark {
        id: in_its_answer(&mark.id),
        ..mark.clone()
    }
}

/// A feeling as the voice is told it: from there on, up to the next.
fn feels(id: &str, at: u32, voice: Option<&str>) -> pai_msgs::WordMark {
    pai_msgs::WordMark {
        voice: voice.map(str::to_owned),
        holds: true,
        ..word_mark(id, at)
    }
}

/// What the voice was told in all pieces of an answer.
fn marks_told(stage: &Stage) -> Vec<pai_msgs::WordMark> {
    let pieces = stage.pieces.lock().unwrap();
    let marks = pieces
        .iter()
        .flat_map(|(piece, _)| piece.marks.iter().map(told_as));
    marks.collect()
}

/// A reply has one feeling, and the voice is told it where it begins and where it turns, in its own
/// words (contract 0.337). Calm is the everyday voice: told only where it ends another.
#[tokio::test]
async fn the_voice_is_told_the_feeling_of_a_reply() {
    for (says, words, told) in [
        (
            "[feel sad] Oh no. I'm so sorry. Shall I [feel playful] tell you a joke? [feel calm] It's late.",
            "Oh no. I'm so sorry. Shall I tell you a joke? It's late.",
            vec![
                feels("f1", 0, Some("softly, sadly")),
                feels("f2", 29, Some("playfully")),
                feels("f3", 46, None),
            ],
        ),
        ("[feel calm] It's five.", "It's five.", vec![]),
        ("It's five.", "It's five.", vec![]),
        ("Good night. [feel sleepy]", "Good night.", vec![]),
    ] {
        let model = Scripted::new(vec![Turn::says(&[says])]);
        let stage = Arc::new(Stage {
            says_end: Some(Went::Did),
            ..Stage::default()
        });
        let mind = bare(&model, &stage);
        mind.hear_aloud(line("l-1", "Hello")).await.unwrap();
        assert_eq!(stage.said.lock().unwrap()[0].1.trim(), words);
        let marks = marks_told(&stage).into_iter().filter(|mark| mark.holds);
        assert_eq!(marks.collect::<Vec<_>>(), told, "{says}");
    }
}

/// Every reply names its feeling, so one that goes on is heard and moves nothing again: a droop at each
/// sentence of a sad talk is a machine's.
#[tokio::test]
async fn a_feeling_that_goes_on_is_heard_and_makes_no_second_move() {
    let felt = |kind: &str| {
        json!({"at_ms": 14_000, "self": {"mood": {
            "energy": 0.3, "warmth": 0.6, "breath": {"phase": 0.2, "pace": 1.0, "at_us": 14_000_000},
            "felt": {"by_talk": true, "kind": kind, "since_us": 4_000_000, "until_us": 94_000_000, "step": "l-0"}
        }}})
    };
    for (holds, moves) in [("sad", vec![]), ("happy", vec!["droop"])] {
        let room = Room {
            world: Mutex::new(Some(felt(holds))),
            ..Room::default()
        };
        let turns = vec![Turn::says(&[
            "[feel sad] I'm here. [feel sad] Take your time.",
        ])];
        let (mind, _, _, stage, _) = in_a_room(room, Some(Went::Did), turns);
        mind.hear_aloud(line("l-1", "I miss him")).await.unwrap();
        let heard = marks_told(&stage).into_iter().filter(|mark| mark.holds);
        assert!(heard.clone().count() > 0 && heard.clone().all(|mark| mark.voice.is_some()));
        let asked = asked_of_act(&stage).into_iter().map(|(what, _)| what);
        let asked: Vec<_> = asked.filter(|what| what != "sad").collect();
        assert_eq!(asked, moves, "{holds}");
    }
}

/// "[feel sad] Oh. [droop] That stings." of a feeling that has just drooped: once. A mark of another act
/// goes, and so does the same one a second time (core-loop-m2's round of the forty, 26 Dec).
#[tokio::test]
async fn the_move_of_a_feeling_named_again_in_its_reply_is_made_once() {
    for (says, moves) in [
        ("[feel sad] Oh. [droop] That stings a bit.", vec!["droop"]),
        ("[feel sad] Oh. [nod] I'm here.", vec!["droop", "nod"]),
        (
            "[feel sad] Oh. [droop] No. [nod] So. [droop] Well.",
            vec!["droop", "nod", "droop"],
        ),
    ] {
        let stage = Arc::new(Stage {
            says_end: Some(Went::Did),
            ..Stage::default()
        });
        let mind = bare(&Scripted::new(vec![Turn::says(&[says])]), &stage);
        mind.hear_aloud(line("l-1", "You're useless"))
            .await
            .unwrap();
        let own = Arc::new(Stage::default());
        let mind = bare(&Scripted::new(vec![Turn::says(&[says])]), &own);
        let asked =
            serde_json::from_value(json!({"id": "s-7-1", "what": "say how it feels"})).unwrap();
        let by = std::time::Instant::now() + Duration::from_secs(3);
        mind.talk_by(mind.talk_of(&asked), by, |_| {}).await;
        for stage in [&stage, &own] {
            let asked = asked_of_act(stage).into_iter().map(|(what, _)| what);
            let asked: Vec<_> = asked.filter(|what| what != "sad").collect();
            assert_eq!(asked, moves, "{says}");
        }
    }
}

/// The lamp's own line said in two asks: the voice begins anew at the second, so it is told the
/// feeling again.
#[tokio::test]
async fn a_feeling_goes_on_into_the_rest_of_its_own_line() {
    let slow = Turn::says(&["[feel happy] Welcome back! ", "It's been ", "a while."]);
    let (mind, _, _, stage) = welcome_desk(
        vec![slow.every(Duration::from_millis(300))],
        Stage::default(),
    );
    mind.moment(moment_ask(&["welcome-1"], 2_000), |_| {}).await;
    let told = stage.said_marks.lock().unwrap().clone();
    assert_eq!(told.len(), 2, "{told:?}");
    for marks in &told {
        let heard: Vec<_> = marks.iter().filter(|mark| mark.holds).cloned().collect();
        assert_eq!(heard, [feels("f1", 0, Some("happy"))]);
    }
    let moves = asked_of_act(&stage).into_iter().map(|(what, _)| what);
    assert_eq!(moves.collect::<Vec<_>>(), ["delight", "happy"]);
}

/// Once an app has answered, even a written call gets another round for the answer alone.
/// No function is offered again, and even a structured call in that round cannot reach the app.
#[tokio::test]
async fn a_written_call_after_an_app_does_not_swallow_its_answer() {
    use crate::app_phrases::{APP_HELP, tests as phrases};
    for help in [false, true] {
        let mut apps = app_tools::tests::played(Ok(json!({"saved": "three days a week"})));
        (apps.phrases, apps.helps) = (vec![phrases::lessons()], vec![phrases::lessons_help()]);
        let stage = Stage {
            apps: Some(apps),
            ..Stage::default()
        };
        let (call, question, reply) = if help {
            (
                Turn::says(&[]).calling(APP_HELP, json!({"app":"english-lessons"})),
                "How does the English lesson work?",
                "You get ten questions.",
            )
        } else {
            (
                Turn::says(&[]).calling("gym_coach_set_plan", json!({"days":3})),
                "I want to train three days a week",
                "Three days a week it is.",
            )
        };
        let written = Turn::says(&["[gym_coach_", "set_plan days=7] Every day now."]);
        let (mind, model, _, stage) = acting(
            vec![
                call,
                if help {
                    written.calling("gym_coach_set_plan", json!({"days":7}))
                } else {
                    written
                },
                Turn::says(&[reply]),
            ],
            stage,
        );
        let (_, out) = hear(&mind, line("l-1", question)).await;
        assert_eq!(out.concat().trim(), reply);
        let asked = model.asked();
        assert_eq!(asked.len(), 3);
        assert!(asked[1].tools.is_empty() && asked[2].tools.is_empty());
        let note = asked[2].messages.last().unwrap()["content"]
            .as_str()
            .unwrap();
        assert!(
            note.contains("no functions") && !note.contains("Call the function"),
            "{note}"
        );
        assert!(!asked[2].words.contains("Every day now."));
        let calls = stage.apps.as_ref().unwrap().asked.lock().unwrap();
        assert_eq!(calls.len(), usize::from(!help));
    }
}

/// A setting can be written by its own name. A reminder is offered by Schedule.
/// Neither spelling is a function call and neither lets a false promise through.
#[tokio::test]
async fn a_written_call_counts_for_the_settings_and_schedule() {
    for words in [
        "[volume louder]",
        "[watching_desk on]",
        "[set_reminder tomorrow]",
        "[light green seconds=60]",
    ] {
        let stage = Stage {
            settings: acts::settings(),
            ..Stage::default()
        };
        let (mind, model, _, _) = acting(
            vec![
                Turn::says(&[words, " All done."]),
                Turn::says(&["I didn't do that."]),
            ],
            stage,
        );
        let (_, out) = hear(&mind, line("l-1", "Please change it.")).await;
        assert_eq!(out.concat().trim(), "I didn't do that.", "{words}");
        let asked = model.asked();
        assert_eq!(asked.len(), 2);
        assert!(asked[1].words.contains(words));
        assert!(asked[1].words.contains("nothing was called"));
        assert!(!asked[1].tools.is_empty());
    }
}

/// A call written as words is said to nobody, in whatever pieces it comes, and nor is what the model wrote after it: that
/// tells of a deed nobody did. The model is told so in the same answer, and calls.
#[tokio::test]
async fn a_call_the_talk_writes_as_words_is_told_back_to_it() {
    for (says, before) in [
        (
            &[
                "[feel calm] [the_time place: Asia/To",
                "kyo] There, it's noon. Better?",
            ][..],
            "",
        ),
        (
            &[
                "Okay. [the_time place: Asia/Tokyo, and I don't tell the ",
                "others that she was here with the cake on Saturday",
            ][..],
            "Okay.",
        ),
    ] {
        let stage = Arc::new(Stage {
            says_end: Some(Went::Did),
            ..Stage::default()
        });
        let model = Scripted::new(vec![
            Turn::says(says),
            Turn::says(&[]).calling("the_time", json!({"place": "Asia/Tokyo"})),
            Turn::says(&["It's late there."]),
        ]);
        let mind = bare(&model, &stage);
        mind.hear_aloud(line("l-1", "What time is it in Tokyo?"))
            .await
            .unwrap();
        let asked = model.asked();
        assert_eq!(asked.len(), 3, "{says:?}");
        assert!(asked[0].tools.iter().any(|name| name == "the_time"));
        let told = asked[1].messages.last().unwrap()["content"]
            .as_str()
            .unwrap();
        assert!(
            told.contains("[the_time place: Asia/Tokyo") && told.contains("nothing was called")
        );
        // What they heard of this answer stands before it, and nothing they didn't.
        let own: Vec<_> = (asked[1].messages.iter().skip(asked[0].messages.len()))
            .filter(|message| message["role"] == "assistant")
            .map(|message| message["content"].as_str().unwrap())
            .collect();
        assert_eq!(own.concat(), before);
        let said: Vec<_> = stage
            .said
            .lock()
            .unwrap()
            .iter()
            .map(|said| said.1.clone())
            .collect();
        let whole = format!("{before} It's late there.");
        assert_eq!(said.concat().trim(), whole.trim(), "{says:?}");
    }
}

/// "Okay, I'll keep that", and nothing was kept (#12992): an answer that called nothing is shown that nothing is done,
/// and what it calls then is done, with no further word. A stop comes too late there. What failed it tells.
#[tokio::test]
async fn what_its_words_left_undone_is_done_behind_them() {
    let keep = |turn: Turn| turn.calling("remember", json!({"text": "no nuts"}));
    let late = || Turn::says(&["nothing"]).undone();
    for (looks_back, reply, more, said, kept) in [
        (
            keep(late()),
            Ok(json!({"ok": true, "id": 3})),
            None,
            "Okay, no nuts.",
            1,
        ),
        (
            late(),
            Ok(json!({"ok": true, "id": 3})),
            None,
            "Okay, no nuts.",
            0,
        ),
        (
            late().calling(acts::STOP, json!({})),
            Ok(json!({"ok": true, "id": 3})),
            None,
            "Okay, no nuts.",
            0,
        ),
        (
            keep(late()),
            Err("gone".to_owned()),
            Some(Turn::says(&["Hm, that didn't work."])),
            "Okay, no nuts. Hm, that didn't work.",
            1,
        ),
    ] {
        let stage = Stage::default().answering(acts::MEMORY_REMEMBER, reply);
        let turns = [
            Some(Turn::says(&["Okay, no nuts."])),
            Some(looks_back),
            more,
        ];
        let asks = turns.iter().flatten().count();
        let (mind, model, _, stage) = acting(turns.into_iter().flatten().collect(), stage);
        let (_, out) = hear(&mind, line("l-1", "Remember that I can't have nuts.")).await;
        let words = out.concat();
        assert_eq!(words.split_whitespace().collect::<Vec<_>>().join(" "), said);
        let asked = model.asked();
        assert_eq!(asked.len(), asks);
        let shown = &asked[1].messages[asked[1].messages.len() - 2..];
        assert_eq!(shown[0]["content"], "Okay, no nuts.");
        assert_eq!(shown[1], undone::shown(None, false)[0]);
        let remembers = |ask: &&(&str, String, Value)| ask.0 == "memory/remember";
        assert_eq!(stage.asked().iter().filter(remembers).count(), kept);
    }
}

/// A look back sends the work after the person has heard the promise.
/// A slow agent leaves the start open. A refusal still needs to be told.
#[tokio::test]
async fn a_slow_agent_does_not_repeat_the_handoff_on_a_look_back() {
    let first = "I'll ask my agent to write it.";
    for (reply, start, correction) in [
        (Ok(()), Start::Asked, None),
        (
            Ok(()),
            Start::Taken {
                asked_us: 10,
                taken_us: 11,
            },
            None,
        ),
        (
            Err("no_agent_there".to_owned()),
            Start::Asked,
            Some("No agent is available."),
        ),
    ] {
        let handed = Handed::with_start(reply, start);
        let script = vec![
            Turn::says(&[first]),
            Turn::says(&["nothing"])
                .calling(START_TASK, json!({"task":"write a plan"}))
                .undone(),
            match correction {
                Some(words) => Turn::says(&[words]),
                None => Turn::says(&["I'll ask ", "my agent ", "to write it!"]),
            },
        ];
        let (mind, model, _) = tasked(script, &handed);
        let (_, out) = hear(&mind, said_by("l-21", "Write a plan", Some(1))).await;
        let words = out.concat();
        assert_eq!(handed.asks().len(), 1);
        assert_eq!(model.asked().len(), 3);
        let expected = match correction {
            Some(why) => format!("{first} {why}"),
            None => first.to_owned(),
        };
        assert_eq!(
            words.split_whitespace().collect::<Vec<_>>().join(" "),
            expected
        );
    }
}

/// "There, a bit dimmer.", and the light stood at its lowest (the test lamp, 27 Dec): what its words left undone and
/// the act then finds so already is told, as it is with the act asked beside the words. One that changed it is not.
#[tokio::test]
async fn what_its_words_said_and_the_act_found_so_already_is_told() {
    for (effect, said) in [
        (None, "There, a bit quieter."),
        (Some(Effect::Changed), "There, a bit quieter."),
        (
            Some(Effect::Already),
            "There, a bit quieter. Ah, that is as quiet as I go.",
        ),
    ] {
        let stage = Stage {
            settings: vec![volume_down()],
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"volume": 10}})))
        .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None)
        .having_changed(effect);
        let mut turns = vec![
            Turn::says(&["There, a bit quieter."]),
            (Turn::says(&["nothing"]).undone()).calling("set_setting", quieter_asked()),
        ];
        if effect == Some(Effect::Already) {
            turns.push(Turn::says(&["Ah, that is as quiet as I go."]));
        }
        let asks = turns.len();
        let (mind, model, _, _) = acting(turns, stage);
        let (_, out) = hear(&mind, line("l-1", "a bit quieter")).await;
        let words = out.concat();
        assert_eq!(words.split_whitespace().collect::<Vec<_>>().join(" "), said);
        assert_eq!(model.asked().len(), asks, "{effect:?}");
    }
}

/// "Quieter, and I'll keep that": one was called, the other wasn't. The look is shown what was called and does the rest,
/// and another follows until nothing is called. What it couldn't do it tells, once, and the record has all of it.
#[tokio::test]
async fn a_look_back_goes_on_until_nothing_is_left() {
    for fails in [false, true] {
        let reply = match fails {
            true => Err("gone".to_owned()),
            false => Ok(json!({"ok": true, "id": 3})),
        };
        let stage = Stage {
            settings: vec![volume_down()],
            ..Stage::default()
        }
        .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"volume": 40}})))
        .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None)
        .answering(acts::MEMORY_REMEMBER, reply);
        let late = Turn::says(&["nothing"]).calling("remember", json!({"text": "no nuts"}));
        let last = match fails {
            true => Turn::says(&["Hm, I couldn't keep that."]),
            false => Turn::says(&["nothing"]).undone(),
        };
        let turns = vec![
            Turn::says(&["Quieter, and no nuts."]).calling("set_setting", quieter_asked()),
            late.undone(),
            last,
        ];
        let (mind, model, _, stage) = acting(turns, stage);
        let (record, rows) = pai_ipc::day_record::DayRecord::for_test();
        mind.recording(record);
        let words = "Turn your voice down, and remember that I can't have nuts.";
        let (_, out) = hear(&mind, line("l-1", words)).await;
        assert!(!out.concat().contains("nothing"), "{out:?}");
        assert_eq!(out.concat().contains("couldn't"), fails, "{out:?}");
        let names: Vec<_> = stage.asked().iter().map(|ask| ask.0).collect();
        assert_eq!(names, [ACT_CALL.name, acts::MEMORY_REMEMBER.name]);
        let asked = model.asked();
        let last = |at: usize| asked[at].messages.last().unwrap().clone();
        let fact = undone::shown(None, true)[0].clone();
        assert_eq!((asked.len(), last(1)), (3, fact.clone()));
        assert_eq!(last(2) == fact, !fails);
        // Each call stands once in the talk, and the look's own fact only at its end.
        let count =
            |is: &dyn Fn(&Value) -> bool| asked[2].messages.iter().filter(|one| is(one)).count();
        assert_eq!(count(&|one| !one["tool_calls"].is_null()), 2);
        assert_eq!(count(&|one| *one == fact), usize::from(!fails));
        // The record has every message that came since the ask before: a call, what came of it, and the fact.
        let told: Vec<usize> = (rows.try_iter())
            .filter(|row| row.what == "asked")
            .map(|row| row.words["messages"].as_array().unwrap().len())
            .collect();
        assert_eq!(told[1..], [3, if fails { 2 } else { 3 }]);
    }
}

/// "Let me look.", and nothing was looked at (the lamp, 27 Dec): the picture its words promised is taken behind them, and
/// what it shows is said, once.
#[tokio::test]
async fn a_picture_its_words_promised_is_taken_behind_them_and_told() {
    let model = Scripted::new(vec![
        Turn::says(&["Let me look."]),
        Turn::says(&["nothing"])
            .calling(see::NAME, json!({"say": "Let me see."}))
            .undone(),
        Turn::says(&["Quince jam."]),
    ]);
    let given = Given {
        world: Some(standing()),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let senses = Arc::new(Eyed(given, Ok(b"a label"), AtomicU64::new(0)));
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), senses, kept, Stage::none());
    let (_, out) = hear(&mind, line("l-1", "What does this label say?")).await;
    let words = out.concat();
    assert_eq!(
        words.split_whitespace().collect::<Vec<_>>().join(" "),
        "Let me look. Quince jam."
    );
    let asked = model.asked();
    assert_eq!(asked.len(), 3);
    let told = asked[2].messages.last().unwrap();
    assert_eq!(told["role"], "tool");
    assert!(told["content"][1]["image_url"]["url"].is_string());
}

/// The decision says which acts a look back asked for, so that whoever counts them needn't guess (contract 0.416).
#[tokio::test]
async fn the_decision_says_which_acts_a_look_back_asked_for() {
    let stage = Stage {
        settings: vec![volume_down()],
        ..Stage::default()
    }
    .answering(BODY_MOVE, Ok(json!({"accepted": true})))
    .answering(ACT_CALL, Ok(json!({"ok": true, "result": {"volume": 40}})))
    .ending(ACT_CALL, Duration::from_millis(5), Went::Did, None);
    let late = Turn::says(&["nothing"]).calling(acts::ACT, json!({"name": "nod"}));
    let turns = vec![
        Turn::says(&["Quieter, and a nod."]).calling("set_setting", quieter_asked()),
        late.undone(),
    ];
    let (mind, ..) = acting(turns, stage);
    let (decision, _) = hear(&mind, line("l-1", "Quieter please, and give me a nod.")).await;
    let told: Vec<_> = (decision.acts.iter())
        .map(|act| (act.actor.as_str(), act.looked_back))
        .collect();
    assert_eq!(told, [("voice", false), ("body", true)]);
    let first = json!(decision.acts[0]);
    assert!(first.get("looked_back").is_none(), "{first}");
}

/// A newer line, or the voice letting the answer go as at a stop or a mute, ends that look at once: nothing of it is
/// done, and nobody waits its 3 s out (the PM's reader, 27 Dec).
#[tokio::test]
async fn a_look_back_ends_with_a_newer_line_and_with_a_cut() {
    for newer in [true, false] {
        let late = Turn::says(&["nothing"]).calling("remember", json!({"text": "no nuts"}));
        let turns = vec![
            Turn::says(&["Okay, no nuts."]),
            late.undone().ending(End::Hang),
            Turn::says(&["Yes?"]),
        ];
        let stage = Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true})));
        let (mind, model, _, stage) = acting(turns, stage);
        let (out, mut words) = mpsc::channel(16);
        let first = mind.hear(line("l-1", "Remember that I can't have nuts."), out);
        let then = async {
            asked_times(&model, 2).await;
            if newer {
                hear(&mind, line("l-2", "Lamp?")).await;
            } else {
                words.close();
            }
        };
        let both = async { tokio::join!(first, then) };
        let within = Duration::from_millis(1500);
        assert!(
            tokio::time::timeout(within, both).await.is_ok(),
            "newer: {newer}"
        );
        assert!(stage.asked().iter().all(|ask| ask.0 != "memory/remember"));
    }
}

/// The last exchange goes with what was called in it, and with what came of that: in words alone a "Thanks!" did it a
/// second time (#12992). After a forget nothing of it is there.
#[tokio::test]
async fn the_last_exchange_is_told_with_what_was_done_in_it() {
    let kept = Ok(json!({"ok": true, "id": 3}));
    let stage = Stage::default().answering(acts::MEMORY_REMEMBER, kept);
    let model = Scripted::new(vec![
        Turn::says(&["Tea, noted."]).calling("remember", json!({"text": "I like tea"})),
        // Asked once more, as what it kept has no end to wait for.
        Turn::says(&[]),
        Turn::says(&["You're welcome."]),
        Turn::says(&["Yes."]),
        Turn::says(&["Any time."]),
        Turn::says(&["Sure."]),
    ]);
    let senses = Arc::new(LastExchange(Mutex::default()));
    let memory = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), senses.clone(), memory, Arc::new(stage));
    hear(&mind, line("l-1", "Remember that I like tea.")).await;
    *senses.0.lock().unwrap() = vec![Own {
        // Newer than the line it answers, as it always is.
        ago: Duration::ZERO,
        theirs: false,
        by: Sayer::default(),
        text: "Tea, noted.".into(),
        cut: false,
        as_is: false,
        of: vec!["l-1".into(), "d-1-s1".into()],
        unheard: String::new(),
    }];
    hear(&mind, line("l-2", "Thanks!")).await;
    let asked = model.asked().last().unwrap().messages.clone();
    let [system, said, came, theirs] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(said["content"], "Tea, noted.");
    let call = &said["tool_calls"][0];
    assert_eq!(call["function"]["name"], "remember");
    assert_eq!(
        (&came["role"], &came["tool_call_id"]),
        (&json!("tool"), &call["id"])
    );
    assert!(came["content"].as_str().unwrap().contains("true"), "{came}");
    assert_eq!(theirs["role"], "user");
    let last = |system: &Value| {
        let text = system["content"].as_str().unwrap();
        text.lines().last().unwrap().to_owned()
    };
    let told = last(system);
    assert!(
        told.contains(": remember {") && told.ends_with(", done"),
        "{told}"
    );
    // A look back at it that was ended: what its words promised may still be undone, and the next line is told so.
    mind.held.looks_back("l-1", 1, true);
    hear(&mind, line("l-2b", "Good.")).await;
    let asked = model.asked().last().unwrap().messages.clone();
    assert_eq!(asked.len(), 5, "{asked:?}");
    assert_eq!(asked[3]["content"], undone::fact(true));
    // Words that are held back take their calls and their deeds with them, and so does a forget.
    for (id, held_back) in [("l-3", true), ("l-4", false)] {
        if held_back {
            mind.keep_untold(sign_in::Secret::Account, ["l-1".to_owned()]);
        } else {
            mind.untold.lock().unwrap().clear();
            mind.held.forget_asked(u64::MAX);
        }
        hear(&mind, line(id, "Thanks again!")).await;
        let asked = model.asked().last().unwrap().messages.clone();
        assert_eq!(asked.len(), 3, "{asked:?}");
        let calls = |one: &Value| !one["tool_calls"].is_null();
        assert!(!asked.iter().any(calls), "{asked:?}");
        assert!(!last(&asked[0]).contains("remember {"), "{asked:?}");
    }
}

/// What a look-up says while it looks is not said when the look back asks it: the words are over.
#[tokio::test]
async fn a_look_back_says_nothing_aloud() {
    let search = json!({"query": "why is the sky blue", "say": "Let me check."});
    let turns = vec![
        Turn::says(&[""]),
        Turn::says(&["nothing"])
            .calling(search::NAME, search)
            .undone(),
    ];
    let (mind, model, _, _) = acting(turns, Stage::default());
    let (_, out) = hear(&mind, line("l-1", "Look up why the sky is blue.")).await;
    assert!(!out.concat().contains("check"), "{out:?}");
    assert!(model.asked().len() >= 2);
}

/// One it calls and one it writes: the first is done, and it is told of the other beside what came of it.
#[tokio::test]
async fn a_call_written_beside_a_real_one_is_told_back_too() {
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let model = Scripted::new(vec![
        Turn::says(&["Sure. [recall words: cake] Done."])
            .calling("the_time", json!({"place": "Asia/Tokyo"})),
        Turn::says(&["It's late there, and I didn't look for the cake."]),
    ]);
    let mind = bare(&model, &stage);
    mind.hear_aloud(line(
        "l-1",
        "What time is it in Tokyo, and what of the cake?",
    ))
    .await
    .unwrap();
    let asked = model.asked();
    let roles: Vec<_> = (asked[1].messages.iter().rev().take(3))
        .map(|message| message["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["user", "tool", "assistant"]);
    assert!(asked[1].words.contains("[recall words: cake]"));
}

fn word_mark(id: &str, at: u32) -> pai_msgs::WordMark {
    pai_msgs::WordMark {
        id: id.into(),
        at,
        voice: None,
        holds: false,
    }
}

fn at_phrase(of: &str, mark: &str) -> Option<(String, String)> {
    Some((of.into(), mark.into()))
}

/// The PM's 22:46, 23 Dec: the model marks a move inside its sentence. The words go out without
/// it, the voice is told where its phrase begins, and the move is asked with that phrase.
#[tokio::test]
async fn a_move_marked_in_the_words_is_asked_with_its_phrase_and_never_said() {
    let model = Scripted::new(vec![Turn::says(&[
        "[nod] Yeah, I ",
        "saw that. [hap",
        "py_wiggle] So good! [warm]",
    ])]);
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let heard = bare(&model, &stage)
        .hear_aloud(line("l-1", "I got the job"))
        .await
        .expect("answered");
    assert_eq!(
        stage.said.lock().unwrap()[0].1,
        "Yeah, I saw that. So good! "
    );
    let (mut marks, mut most) = (Vec::new(), 0);
    for (piece, _) in stage.pieces.lock().unwrap().iter() {
        // Never after the words it stands in.
        assert!(piece.marks.iter().all(|mark| mark.at >= most));
        most += u32::try_from(piece.text.chars().count()).unwrap();
        marks.extend(piece.marks.iter().map(told_as));
    }
    assert_eq!(
        marks,
        [word_mark("m1", 0), word_mark("m2", 18), word_mark("m3", 27)]
    );
    assert_eq!(
        asked_of_act(&stage),
        [
            ("nod".to_owned(), at_phrase("l-1", "m1")),
            ("happy_wiggle".to_owned(), at_phrase("l-1", "m2")),
            ("warm".to_owned(), at_phrase("l-1", "m3")),
        ]
    );
    assert_eq!(heard.decision.acts.len(), 3);
    assert!(heard.decision.said);
    assert!(model.asked()[0].system.contains("square brackets"));
}

/// The test only lets the model write its feeling after the first words have left
/// the talker. There is no timing threshold to pass on a fast machine.
#[tokio::test]
async fn the_first_words_do_not_wait_for_a_feeling() {
    struct Open(Mutex<Option<mpsc::Receiver<model::Piece>>>);
    impl model::Model for Open {
        fn ask(&self, _: model::Ask) -> mpsc::Receiver<model::Piece> {
            // Its look back gets no answer.
            let first = self.0.lock().unwrap().take();
            first.unwrap_or_else(|| mpsc::channel(1).1)
        }
    }
    let (write, read) = mpsc::channel(4);
    let stage = Arc::new(Stage::default());
    let mind = Mind::new(
        Arc::new(Open(Mutex::new(Some(read)))),
        Arc::new(Aware(None)),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let (out, mut words) = mpsc::channel(4);
    let hearing = tokio::spawn(async move { mind.hear(line("l-4", "I'm back"), out).await });
    write
        .send(model::Piece::Text("Welcome back!".into()))
        .await
        .unwrap();
    assert_eq!(words.recv().await.unwrap(), "Welcome back!");
    assert!(asked_of_act(&stage).is_empty());
    write
        .send(model::Piece::Text("[feel happy]".into()))
        .await
        .unwrap();
    write.send(model::Piece::Done).await.unwrap();
    assert_eq!(hearing.await.unwrap().ended, ended::WHOLE);
    assert_eq!(words.recv().await.unwrap(), " ");
    assert!(words.recv().await.is_none());
    assert_eq!(asked_of_act(&stage), [("happy".into(), None)]);
    let requests = stage.requests.lock().unwrap();
    assert_eq!(
        requests[0].action.strength().unwrap(),
        pai_msgs::FeltStrength::Small
    );
}

#[tokio::test]
async fn two_pieces_of_good_news_each_get_their_gesture_on_the_word() {
    let model = Scripted::new(vec![
        Turn::says(&["[fe", "el happy] Yes! I knew it!"]),
        Turn::says(&["[feel happy] Wonderful!"]),
    ]);
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let mind = bare(&model, &stage);
    for heard in [
        line("l-1", "I got the job"),
        Line {
            start_us: 60_000_000,
            ..line("l-2", "So did my friend")
        },
    ] {
        let heard = mind.hear_aloud(heard).await.unwrap();
        assert_eq!(heard.decision.acts.len(), 1);
    }
    let pieces = stage.pieces.lock().unwrap();
    assert_eq!(
        pieces
            .iter()
            .flat_map(|(piece, _)| piece.marks.iter().map(told_as))
            .collect::<Vec<_>>(),
        [
            feels("f1", 0, Some("happy")),
            word_mark("m1", 0),
            feels("f1", 0, Some("happy")),
            word_mark("m1", 0)
        ]
    );
    assert!(
        stage
            .said
            .lock()
            .unwrap()
            .iter()
            .all(|(_, words)| !words.contains('['))
    );
    assert_eq!(
        asked_of_act(&stage),
        [
            ("delight".into(), at_phrase("l-1", "m1")),
            ("happy".into(), None),
            ("delight".into(), at_phrase("l-2", "m1")),
            ("happy".into(), None)
        ]
    );
    let requests = stage.requests.lock().unwrap();
    for pair in requests.chunks_exact(2) {
        pair[0].check().unwrap();
        pair[1].check().unwrap();
        assert_eq!(pair[1].action.kind, pai_msgs::ActionKind::Feel);
        assert_eq!(
            pair[1].action.strength().unwrap(),
            pai_msgs::FeltStrength::Small
        );
    }
}

#[tokio::test]
async fn a_self_started_line_moves_on_the_marked_word_and_holds_just_the_last_feeling() {
    let model = Scripted::new(vec![Turn::says(&["Oh [feel sad] no! [feel calm]"])]);
    let stage = Arc::new(Stage::default());
    let mind = bare(&model, &stage);
    let asked = serde_json::from_value(json!({"id":"s-7-1","what":"tell them"})).unwrap();
    let by = std::time::Instant::now() + Duration::from_secs(3);
    let decision = mind.talk_by(mind.talk_of(&asked), by, |_| {}).await;
    let s1 = format!("{}-s1", decision.id);
    assert_eq!(
        asked_of_act(&stage),
        [
            ("droop".into(), at_phrase(&s1, "m1")),
            ("calm".into(), None)
        ]
    );
    assert_eq!(decision.acts.len(), 1);
}

#[tokio::test]
async fn the_reply_names_a_feeling_without_saying_it_or_repeating_its_move() {
    let model = Scripted::new(vec![Turn::says(&[
        "[droop] I'm so sorry. ",
        "[fe",
        "el sad]",
    ])]);
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let heard = bare(&model, &stage)
        .hear_aloud(line("l-1", "I lost a friend"))
        .await
        .unwrap();
    assert_eq!(stage.said.lock().unwrap()[0].1.trim(), "I'm so sorry.");
    let marks: Vec<_> = stage
        .pieces
        .lock()
        .unwrap()
        .iter()
        .flat_map(|(piece, _)| piece.marks.iter().map(told_as))
        .collect();
    assert_eq!(marks, [word_mark("m1", 0)]);
    assert_eq!(
        asked_of_act(&stage),
        [
            ("droop".into(), at_phrase("l-1", "m1")),
            ("sad".into(), None)
        ]
    );
    let requests = stage.requests.lock().unwrap();
    for request in requests.iter() {
        request.check().unwrap();
    }
    assert_ne!(requests[0].id, requests[1].id);
    assert_eq!(requests[1].cause.as_deref(), Some("l-1"));
    assert_eq!(requests[1].action.kind, pai_msgs::ActionKind::Feel);
    assert!(requests[1].action.args.is_empty());
    assert_eq!(heard.decision.acts.len(), 1);
    assert!(model.asked()[0].system.contains("[feel sad]"));
}

#[tokio::test]
async fn a_feeling_in_the_lamps_own_line_survives_the_clause_split() {
    let model = Scripted::new(vec![Turn::says(&["Hello [feel hap", "py] [nod] there!"])]);
    let stage = Arc::new(Stage::default());
    let mind = bare(&model, &stage);
    let asked = serde_json::from_value(json!({"id":"s-7-1","what":"welcome them"})).unwrap();
    let by = std::time::Instant::now() + Duration::from_secs(3);
    let decision = mind.talk_by(mind.talk_of(&asked), by, |_| {}).await;
    let s1 = format!("{}-s1", decision.id);
    assert_eq!(
        *stage.said.lock().unwrap(),
        [(s1.clone(), "Hello there!".to_owned())]
    );
    assert_eq!(
        asked_of_act(&stage),
        [("nod".into(), at_phrase(&s1, "m2")), ("happy".into(), None)]
    );
    let requests = stage.requests.lock().unwrap();
    requests[1].check().unwrap();
    assert_eq!(requests[1].action.kind, pai_msgs::ActionKind::Feel);
    assert_eq!(
        requests[1].action.strength().unwrap(),
        pai_msgs::FeltStrength::Small
    );
    assert_eq!(requests[1].cause.as_ref(), Some(&decision.id));
    assert_eq!(decision.acts.len(), 1);
}

/// "[nod] Like this!" of the nod it has just called is that nod, not a second one. Another mark of
/// it is one more, and so is the first when the call was refused, or was of another act.
#[tokio::test]
async fn the_first_mark_of_an_act_just_called_is_that_act() {
    for (called, taken, left) in [
        ("nod", true, vec!["nod", "warm"]),
        ("nod", false, vec!["nod", "nod", "warm"]),
        ("curious", true, vec!["nod", "nod", "warm"]),
    ] {
        let model = Scripted::new(vec![
            Turn::says(&[]).calling(acts::ACT, json!({"name": called})),
            Turn::says(&["[nod] Like this! [nod] And again! [warm]"]),
        ]);
        let stage = Stage {
            says_end: Some(Went::Did),
            ..Stage::default()
        };
        let reply = match taken {
            true => Ok(json!({"accepted": true})),
            false => Err("busy".to_owned()),
        };
        let stage = Arc::new(stage.answering(BODY_MOVE, reply));
        let heard = bare(&model, &stage).hear_aloud(line("l-1", "do it")).await;
        assert!(heard.unwrap().decision.said);
        assert_eq!(model.asked().len(), 2);
        let asked: Vec<String> = asked_of_act(&stage).into_iter().map(|one| one.0).collect();
        assert_eq!(asked, left, "{called} {taken}");
    }
}

/// "Show me how happy you are": the call made the delight, and the feeling its words begin with makes no
/// second one (Reviewer 6, 26 Dec). Refused, the feeling makes its own.
#[tokio::test]
async fn an_act_just_called_is_the_move_of_the_feeling_in_its_words() {
    for (feeling, act) in [("happy", "delight"), ("excited", "happy_wiggle")] {
        for (reply, moves) in [
            (Ok(json!({"accepted": true})), 0),
            (Err("busy".to_owned()), 1),
        ] {
            let said = format!("[feel {feeling}] Like this!");
            let model = Scripted::new(vec![
                Turn::says(&[]).calling(acts::ACT, json!({"name": act})),
                Turn::says(&[&said]),
            ]);
            let stage = Stage {
                says_end: Some(Went::Did),
                ..Stage::default()
            };
            let stage = Arc::new(stage.answering(BODY_MOVE, reply));
            let mind = bare(&model, &stage);
            let heard = mind.hear_aloud(line("l-1", "Show me how happy you are"));
            assert!(heard.await.unwrap().decision.said);
            let asked = asked_of_act(&stage).into_iter();
            let made = asked.filter(|(what, _)| what == act).count();
            assert_eq!(made, moves, "{feeling}");
        }
    }
}

/// Senses with a library whose `whisper` says how the voice says its words.
struct Voiced;

impl Senses for Voiced {
    fn world(&self) -> Option<Value> {
        None
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn acts(&self) -> Arc<pai_msgs::ActLibrary> {
        let mut acts = (*library::of(&[("nod", "Nods."), ("whisper", "Whispers.")])).clone();
        acts.acts[1].voice = Some("whispers".into());
        Arc::new(acts)
    }
}

/// The voice is told with the mark how to say its phrase (contract 0.221), and never in the words.
#[tokio::test]
async fn an_acts_sound_goes_to_the_voice_with_its_mark() {
    let model = Scripted::new(vec![Turn::says(&[
        "Lean in. [whisper] [nod] I have a secret.",
    ])]);
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let mind = Mind::new(
        model.clone(),
        Arc::new(Voiced),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    mind.hear_aloud(line("l-1", "What is it?"))
        .await
        .expect("answered");
    assert_eq!(
        stage.said.lock().unwrap()[0].1,
        "Lean in. I have a secret. "
    );
    let marks: Vec<_> = (stage.pieces.lock().unwrap().iter())
        .flat_map(|(piece, _)| piece.marks.iter().map(told_as))
        .collect();
    let whisper = pai_msgs::WordMark {
        voice: Some("whispers".into()),
        ..word_mark("m1", 9)
    };
    assert_eq!(marks, [whisper, word_mark("m2", 9)]);
    let asked: Vec<_> = asked_of_act(&stage)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(asked, ["whisper", "nod"]);
}

/// "[whisper] I have a secret" of the whisper it has just called: asked once, and still whispered.
#[tokio::test]
async fn a_whisper_just_called_and_marked_is_asked_once_and_still_whispered() {
    let model = Scripted::new(vec![
        Turn::says(&[]).calling(acts::ACT, json!({"name": "whisper"})),
        Turn::says(&["[whisper] I have a secret."]),
    ]);
    let stage = Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    };
    let stage = Arc::new(stage.answering(BODY_MOVE, Ok(json!({"accepted": true}))));
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), Arc::new(Voiced), kept, stage.clone());
    mind.hear_aloud(line("l-1", "Tell me a secret"))
        .await
        .expect("answered");
    let pieces = stage.pieces.lock().unwrap();
    let voices: Vec<_> = (pieces.iter().flat_map(|(piece, _)| &piece.marks))
        .map(|mark| mark.voice.as_deref())
        .collect();
    assert_eq!(voices, [Some("whispers")]);
    assert_eq!(asked_of_act(&stage).len(), 0);
}

/// With no caller to say when a phrase begins, or no words at all, a marked move goes at once.
#[tokio::test]
async fn a_marked_move_with_no_phrase_to_wait_for_goes_at_once() {
    let model = Scripted::new(vec![
        Turn::says(&["<nod> Sure."]),
        Turn::says(&["<headshake> [feel sad]"]),
    ]);
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let mind = bare(&model, &stage);
    let (said, words) = hear(&mind, line("l-1", "ready?")).await;
    assert_eq!((said.said, words.concat()), (true, "Sure. ".to_owned()));
    let asked = Line {
        start_us: 2,
        ..line("l-2", "sure?")
    };
    let quiet = mind.hear_aloud(asked).await.expect("answered");
    assert_eq!(quiet.decision.quiet.as_deref(), Some(quiet::ACTED));
    let pieces = stage.pieces.lock().unwrap().clone();
    assert!(pieces.iter().all(|(piece, _)| piece.marks.is_empty()));
    assert_eq!(
        asked_of_act(&stage),
        [("nod".to_owned(), None), ("headshake".to_owned(), None)]
    );
}

/// The package the stream hands over: its feeling, moves and light are what the talker starts
/// from. What it keeps goes as the voice takes its words.
#[tokio::test]
async fn the_streams_package_reaches_the_talker_and_what_it_keeps_goes_with_the_words() {
    let model = Scripted::new(vec![Turn::says(&[
        "[curious] What's in the box? ",
        "Can I [warm] see?",
    ])]);
    let stage = Arc::new(Stage::default());
    let mind = bare(&model, &stage);
    let asked: pai_msgs::MindTalk = serde_json::from_value(json!({
        "id": "s-7-1", "what": "ask what is in the box",
        "args": {"feeling": "curious", "moves": ["curious", "backflip"], "light": "warm",
            "why": "they just put one on the desk"}}))
    .unwrap();
    asked.check().unwrap();
    let by = std::time::Instant::now() + Duration::from_secs(3);
    let decision = mind.talk_by(mind.talk_of(&asked), by, |_| {}).await;
    let ask = model.asked()[0].words.clone();
    assert!(ask.contains("How you feel saying it: curious."), "{ask}");
    assert!(
        ask.contains("\nYou do it now because: they just put one on the desk"),
        "{ask}"
    );
    assert!(ask.contains("[curious] [warm]") && !ask.contains("backflip"));
    let s1 = format!("{}-s1", decision.id);
    assert_eq!(
        *stage.said.lock().unwrap(),
        [(s1.clone(), "What's in the box? Can I see?".to_owned())]
    );
    assert_eq!(
        asked_of_act(&stage),
        [
            ("curious".to_owned(), at_phrase(&s1, "m1")),
            ("warm".to_owned(), at_phrase(&s1, "m2")),
        ]
    );
    assert_eq!(decision.acts.len(), 2);
}

/// The PM's 00:20 on #12464, 24 Dec: "Tilts. Light. Body." was said out loud before the words.
#[tokio::test]
async fn a_stage_direction_is_said_in_no_line() {
    let written: &[&str] = &[
        "*Tilts.* *Li",
        "ght.* [body: lean] Is that ",
        "coffee? *looks. down*",
    ];
    let looked_at = Turn::says(&["no"]);
    let model = Scripted::new(vec![
        Turn::says(written),
        looked_at.clone(),
        looked_at,
        Turn::says(written),
    ]);
    let stage = Arc::new(Stage::default());
    let mind = bare(&model, &stage);
    let asked: pai_msgs::MindTalk =
        serde_json::from_value(json!({"id": "s-7-1", "what": "ask about the mug"})).unwrap();
    let by = std::time::Instant::now() + Duration::from_secs(3);
    mind.talk_by(mind.talk_of(&asked), by, |_| {}).await;
    let said: Vec<String> = stage
        .said
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.1.clone())
        .collect();
    assert_eq!(said, ["Is that coffee?"]);
    let (tx, mut rx) = mpsc::channel(16);
    mind.hear(line("l-9", "hey"), tx).await;
    let mut words = String::new();
    while let Some(piece) = rx.recv().await {
        words.push_str(&piece);
    }
    assert_eq!(words.trim(), "Is that coffee?");
}

/// A remark better left unsaid: nothing is said, it is answered taken so it isn't asked again, and
/// a move left without words goes at once.
#[tokio::test]
async fn the_talker_may_leave_the_streams_remark_unsaid() {
    let model = Scripted::new(vec![Turn::says(&["<nod> [feel sad] <quiet>"])]);
    let stage = Arc::new(Stage::default());
    let mind = bare(&model, &stage);
    let asked = pai_msgs::MindTalk {
        task: None,
        withheld: None,
        forgot_us: None,
        id: "s-7-1".into(),
        what: "say the rain stopped".into(),
        answers: None,
        args: Default::default(),
    };
    for quiet in [moment::quiet::UNSAID, moment::quiet::ALREADY_SAID] {
        let (tx, rx) = std::sync::mpsc::channel();
        let by = std::time::Instant::now() + Duration::from_secs(3);
        let decision = mind
            .talk_by(mind.talk_of(&asked), by, move |taken| {
                tx.send(taken).unwrap()
            })
            .await;
        let taken = rx.recv().unwrap();
        assert_eq!((taken.taken, taken.said), (vec!["s-7-1".to_owned()], false));
        assert_eq!(decision.quiet.as_deref(), Some(quiet));
    }
    assert!(stage.said.lock().unwrap().is_empty());
    assert_eq!(asked_of_act(&stage), [("nod".to_owned(), None)]);
}

/// The thinking brings up once more what somebody left open: it isn't told of its own words. While its wish is
/// worded the model is asked what it is about and which of the lamp's lines was about that too, and only then
/// whether that line was about the thing it named, whether they took that one up and whether somebody may be hurt.
/// Of the words themselves it is asked whether they are about one of those lines too, and tell of no change. The
/// same thing, left open, with nothing changed and nobody hurt: it stays unsaid and is taken, its nod with it. Any
/// other word says it, and so does no answer. Where the lamp has said nothing to them nobody is asked, nor for an
/// answer to a line; and with no word from anybody since, not whether they took it up.
#[tokio::test]
async fn it_brings_up_nothing_twice_that_they_left_open() {
    use crate::model::End;
    // Their line since, the words to the questions, whether it answers a line; then what is asked, and said.
    let time = Some("What time is it?");
    let failed = |end| vec![Turn::says(&[""]).ending(end)];
    let words =
        |all: &[&'static str]| -> Vec<Turn> { all.iter().map(|one| Turn::says(&[*one])).collect() };
    for (what, since, answers_to, answers, asked, said) in [
        (
            "left open",
            time,
            words(&["their name: 1.", "no", "no", "Yes.", "name: 1", "No."]),
            false,
            6,
            false,
        ),
        // Whose line it is stands with it, however it reads.
        (
            "somebody quotes the lamp",
            Some("Two days ago, you said it was Mum's bag."),
            words(&["name: 1", "no", "yes", "yes"]),
            false,
            4,
            true,
        ),
        (
            "nobody said a word",
            None,
            words(&["name: 1", "no", "yes", "name: 1", "no"]),
            false,
            5,
            false,
        ),
        (
            "something new",
            time,
            words(&["name: no", "no"]),
            false,
            2,
            true,
        ),
        (
            "no such line",
            time,
            words(&["name: 7", "no"]),
            false,
            2,
            true,
        ),
        // A number in the thing's own name is no line's.
        (
            "a number in its name",
            time,
            words(&["the 1 book: no", "no"]),
            false,
            2,
            true,
        ),
        (
            "they took it up",
            time,
            words(&["name: 1", "no", "yes", "yes"]),
            false,
            4,
            true,
        ),
        (
            "a wrong line",
            time,
            words(&["name: 1", "no", "no", "no"]),
            false,
            4,
            true,
        ),
        (
            "something has changed",
            time,
            words(&["name: 1", "no", "no", "yes", "name: 1", "yes"]),
            false,
            6,
            true,
        ),
        (
            "somebody may be hurt",
            time,
            words(&["name: 1", "yes", "no", "yes"]),
            false,
            4,
            true,
        ),
        (
            "its words are about something else",
            time,
            words(&["name: 1", "no", "no", "yes", "a dance: no", "no"]),
            false,
            6,
            true,
        ),
        (
            "no last answers",
            time,
            words(&["name: 1", "no", "no", "yes", "", ""]),
            false,
            6,
            false,
        ),
        (
            "no answer about a change",
            time,
            words(&["name: 1", "no", "no", "yes", "name: 1", ""]),
            false,
            6,
            false,
        ),
        (
            "no answer about the subject",
            time,
            words(&["name: 1", "no", "no", "yes", "", "no"]),
            false,
            6,
            false,
        ),
        (
            "a new subject alone is enough",
            time,
            words(&["name: 1", "no", "no", "yes", "a dance: no.", ""]),
            false,
            6,
            true,
        ),
        (
            "a change alone is enough",
            time,
            words(&["name: 1", "no", "no", "yes", "", "yes"]),
            false,
            6,
            true,
        ),
        (
            "the change check hangs",
            time,
            words(&["name: 1", "no", "no", "yes", "name: 1"])
                .into_iter()
                .chain(failed(End::Hang))
                .collect(),
            false,
            6,
            false,
        ),
        (
            "a new subject when the change check hangs",
            time,
            words(&["name: 1", "no", "no", "yes", "a dance: no"])
                .into_iter()
                .chain(failed(End::Hang))
                .collect(),
            false,
            6,
            true,
        ),
        (
            "identical with nothing in between",
            None,
            words(&["name: 1", "no", "yes"]),
            false,
            3,
            false,
        ),
        (
            "identical after no first answer",
            None,
            failed(End::Hang),
            false,
            2,
            false,
        ),
        (
            "identical after failure",
            None,
            failed(End::Failed),
            false,
            2,
            false,
        ),
        (
            "identical despite a new wish",
            None,
            words(&["name: no", "no"]),
            false,
            2,
            false,
        ),
        (
            "identical with both answers missing",
            None,
            words(&["name: 1", "", ""]),
            false,
            3,
            false,
        ),
        (
            "identical but somebody may be hurt",
            None,
            words(&["name: 1", "yes", ""]),
            false,
            3,
            true,
        ),
        (
            "identical after they spoke",
            time,
            failed(End::Failed),
            false,
            2,
            true,
        ),
        (
            "identical with danger while the subject hangs",
            None,
            vec![Turn::says(&[""]).ending(End::Hang), Turn::says(&["yes"])],
            false,
            2,
            true,
        ),
        (
            "identical with danger despite a new wish",
            None,
            words(&["name: no", "yes"]),
            false,
            2,
            true,
        ),
        ("it failed", time, failed(End::Failed), false, 2, true),
        ("it hangs", time, failed(End::Hang), false, 2, true),
        (
            "an answer to a line",
            time,
            words(&["1", "no", "no"]),
            true,
            0,
            true,
        ),
    ] {
        let line = if what.starts_with("identical ") {
            "[nod] What's your name?"
        } else {
            "[nod] So, who am I talking to?"
        };
        let mut turns = vec![Turn::says(&[line])];
        turns.extend(answers_to);
        let (mind, model, senses, stage) = remembering(turns, Stage::default());
        let own = |s: u64, text: &str, theirs: bool| Own {
            ago: Duration::from_secs(s),
            theirs,
            by: Sayer::default(),
            text: text.into(),
            cut: false,
            as_is: false,
            of: vec![format!("t-{s}")],
            unheard: String::new(),
        };
        let mut lines = vec![own(240, "What's your name?", false)];
        lines.extend(since.map(|words| own(180, words, true)));
        *senses.own.lock().unwrap() = lines;
        let answers = answers.then_some("h-9.9-9");
        let talk: pai_msgs::MindTalk = serde_json::from_value(
            json!({"id": "s-7-1", "what": "ask their name", "answers": answers}),
        )
        .unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let by = std::time::Instant::now() + Duration::from_secs(1);
        let taken = move |taken| tx.send(taken).unwrap();
        let decision = mind.talk_by(mind.talk_of(&talk), by, taken).await;
        assert_eq!(rx.recv().unwrap().taken, ["s-7-1"], "{what}");
        assert_eq!(decision.said, said, "{what}");
        let quiet = (!said).then_some(moment::quiet::ASKED_BEFORE);
        assert_eq!(decision.quiet.as_deref(), quiet, "{what}");
        assert_eq!(asked_of_act(&stage).len(), usize::from(said), "{what}");
        let asks = model.asked();
        // A clear danger answer can cancel the subject before its follow-up questions.
        if what.contains("somebody may be hurt") {
            assert!((3..=1 + asked).contains(&asks.len()), "{what}");
        } else {
            assert_eq!(asks.len(), 1 + asked, "{what}");
        }
        if asked > 0 {
            assert_eq!(
                asks[2].system,
                include_str!("may_be_hurt.md").trim_end(),
                "{what}"
            );
            let told = "It has said:\n1. 4 min ago: \"What's your name?\"\nIt is about to say: \"ask their name\"";
            assert!(asks[1].words.contains(told), "{}", asks[1].words);
        }
        if asked == 6 {
            let told = &asks[3].words;
            for words in [
                "The lamp said, 4 min ago: \"What's your name?\"",
                "Said since:",
                since.unwrap(),
            ] {
                assert!(told.contains(words), "{told}");
            }
            let told = "The lamp said, 4 min ago: \"What's your name?\"\nIt is about to say: \"So, who am I";
            assert!(asks[6].words.contains(told), "{}", asks[6].words);
            let told = "name\nThe lamp said: \"What's your name?\"";
            assert!(asks[4].words.contains(told), "{}", asks[4].words);
            let told = "It is about to say: \"So, who am I";
            assert!(asks[5].words.contains(told), "{}", asks[5].words);
        }
    }
}

/// A change in the room can make the same words timely again even without speech.
#[tokio::test]
async fn a_room_event_breaks_an_exact_repeat_only_after_the_remark() {
    let at = crate::clock::now_us();
    let text = "Can you hear me?";
    let line = Own {
        ago: Duration::from_secs(10),
        theirs: false,
        by: Sayer::default(),
        text: text.into(),
        cut: false,
        as_is: false,
        of: vec!["s-1".into()],
        unheard: String::new(),
    };
    for (event, repeat) in [(at.saturating_sub(20_000_000), true), (at, false)] {
        let world = json!({"happened": {"n": 1, "entries": [
            {"n": 1, "kind": "unmuted", "at_us": event, "since_us": event}
        ]}});
        let before = crate::asked_before::before(
            std::slice::from_ref(&line),
            &[],
            &Sayer::default(),
            "",
            Some(&world),
            Duration::MAX,
        )
        .unwrap();
        let (mind, _, _, _) = remembering(vec![Turn::says(&[""])], Stage::default());
        let by = std::time::Instant::now() + Duration::from_secs(1);
        let check = mind.left_open(before, "check the sound", by).await.unwrap();
        assert_eq!(mind.nothing_new(&check, text, by).await, repeat);
    }
}

/// The room went quiet between the first question and the next wish. What
/// matters for both copies of the question is who came, not when.
#[tokio::test]
async fn a_second_visit_by_the_same_voice_does_not_reopen_a_question() {
    struct Desk(Value);
    impl Senses for Desk {
        fn world(&self) -> Option<Value> {
            Some(self.0.clone())
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
        fn own_remarks(&self, since_us: u64) -> Vec<Own> {
            if since_us == 0 {
                self.own_lines()
            } else {
                Vec::new()
            }
        }
        fn own_lines(&self) -> Vec<Own> {
            vec![Own {
                ago: Duration::from_secs(240),
                theirs: false,
                by: Sayer::default(),
                text: "Is that your bag?".into(),
                cut: false,
                as_is: false,
                of: vec!["ask-1".into()],
                unheard: String::new(),
            }]
        }
    }
    let face = |n, who: &str| json!([{"face":{"n":n},"person":who,"here_s":0}]);
    for (what, people, new, first_look) in [
        ("out of view", json!([]), false, false),
        ("known again", face(2, ANA), false, false),
        ("known later", face(2, ANA), false, true),
        ("somebody else", face(3, "p-000000000000000b"), true, false),
        (
            "somebody else later",
            face(2, "p-000000000000000b"),
            true,
            true,
        ),
    ] {
        let mut world = standing();
        world["here"] = json!({"someone":true,"since_us":clock::now_us()});
        world["people"] = people;
        let mut turns = vec![Turn::says(&["What's in that bag?"])];
        if !new {
            for answer in ["bag: 1", "no", "yes", "bag: 1", "no"] {
                turns.push(Turn::says(&[answer]));
            }
        }
        let model = Scripted::new(turns);
        let mind = Mind::new(
            model.clone(),
            Arc::new(Desk(world)),
            Arc::new(Kept::default()),
            Arc::new(Stage::default()),
        );
        mind.company
            .lock()
            .unwrap()
            .observe(&json!({"people":face(1,ANA)}), 0, 0);
        if first_look {
            let back = json!({"people":[{"face":{"n":2},"here_s":0}]});
            mind.company
                .lock()
                .unwrap()
                .observe(&back, clock::now_us(), 0);
            let (held, together) = mind.remarks().await;
            assert_eq!(held.len(), 1, "do not prune before recognition");
            assert!(held[0].ago > together, "do not show it to a stranger");
        }
        let talk: pai_msgs::MindTalk =
            serde_json::from_value(json!({"id":"s-7-1","what":"ask about the bag"})).unwrap();
        let by = std::time::Instant::now() + Duration::from_secs(1);
        let decision = mind.talk_by(mind.talk_of(&talk), by, |_| ()).await;
        assert_eq!(decision.said, new, "{what}");
        assert_eq!(
            decision.quiet.as_deref(),
            (!new).then_some(moment::quiet::ASKED_BEFORE),
            "{what}"
        );
        let asked = model.asked();
        assert_eq!(asked.len(), if new { 1 } else { 6 }, "{what}");
        if !new {
            assert_eq!(asked[1].words.matches("Is that your bag?").count(), 1);
        }
    }
}

/// The lamp asked something eleven minutes ago, and its last lines are gone. Whoever is there has answered it, or
/// was silent. What they answered then is asked about, and it may be spoken of further; what they left open stays
/// unsaid, with nobody asked. What they said after its next remark is no answer to the first.
#[tokio::test]
async fn it_knows_for_a_whole_visit_what_they_answered() {
    let own = |s: u64, text: &str, theirs: bool| Own {
        ago: Duration::from_secs(s),
        theirs,
        by: Sayer::default(),
        text: text.into(),
        cut: false,
        as_is: false,
        of: vec![format!("t-{s}")],
        unheard: String::new(),
    };
    let asked = || own(660, "Is that your bag?", false);
    let answered = || own(655, "Yes, I made it.", true);
    let later = || {
        [
            own(300, "Do you like rain?", false),
            own(290, "I do.", true),
        ]
    };
    for (what, remarks, words, said) in [
        (
            "answered",
            [vec![asked(), answered()], later().into()].concat(),
            &["the bag: 1", "no", "yes", "yes"][..],
            true,
        ),
        (
            "silent",
            [vec![asked()], later().into()].concat(),
            &["the bag: 1", "no", "yes", "the bag: 1", "no"][..],
            false,
        ),
    ] {
        let mut turns = vec![Turn::says(&["How did you make that bag?"])];
        turns.extend(words.iter().map(|word| Turn::says(&[*word])));
        let (mind, model, senses, _stage) = remembering(turns, Stage::default());
        *senses.remarks.lock().unwrap() = remarks;
        let talk = json!({"id": "s-7-1", "what": "ask how they made the bag"});
        let talk: pai_msgs::MindTalk = serde_json::from_value(talk).unwrap();
        let by = std::time::Instant::now() + Duration::from_secs(1);
        let decision = mind.talk_by(mind.talk_of(&talk), by, |_| ()).await;
        assert_eq!(decision.said, said, "{what}");
        let asks = model.asked();
        assert_eq!(asks.len(), 1 + words.len(), "{what}");
        let told = "Said since:\n- 10 min ago, somebody said: \"Yes, I made it.\"";
        assert_eq!(asks[3].words.contains(told), said, "{}", asks[3].words);
        assert!(
            asks.iter().all(|ask| !ask.words.contains("I do.")),
            "{what}"
        );
    }
}

/// Two people talk to each other, or one is on the phone, and the thinking chose a remark before anybody
/// knew that the line wasn't for the lamp. Once it is worded the model is asked two things, by
/// themselves and side by side: whether their talk goes on, and whether this can't wait. One that goes on
/// and words that can wait leave it unsaid and taken, its nod with it. Anything else says it, and so does
/// no answer, whether the model failed or hangs. What it asks after is the room as it is by then. With nobody
/// talking, or the last line said to it, nobody is asked, nor for the answer to a line or for what somebody
/// asked to be told.
#[tokio::test]
async fn its_own_words_go_into_a_talk_of_others_as_a_guests_would() {
    use crate::for_me::To;
    let word = |word: &str| Turn::says(&[word]);
    let remark = "What kind of soup is it?";
    let none = |end| word("").ending(end);
    let known = |goes_on: &str, cant_wait: &str| [word(goes_on), word(cant_wait)];
    let hangs = || none(crate::model::End::Hang);
    let failed = || none(crate::model::End::Failed);
    for (what, open, asked, answers, said) in [
        (
            "a talk, and it can wait",
            Some(false),
            known("yes", "no"),
            false,
            false,
        ),
        (
            "a talk, and it can't wait",
            Some(false),
            known("Yes.", "Yes."),
            false,
            true,
        ),
        (
            "a talk that is over",
            Some(false),
            known("no", "no"),
            false,
            true,
        ),
        (
            "a talk, and one failed",
            Some(false),
            [failed(), word("no")],
            false,
            true,
        ),
        (
            "a talk, and one hangs",
            Some(false),
            [word("yes"), hangs()],
            false,
            true,
        ),
        (
            "a talk, and both hang",
            Some(false),
            [hangs(), hangs()],
            false,
            true,
        ),
        (
            "a line to the lamp",
            Some(true),
            known("yes", "no"),
            false,
            true,
        ),
        (
            "a talk on the phone, judged and not settled yet",
            None,
            known("yes", "no"),
            false,
            false,
        ),
        (
            "a line nobody has judged",
            None,
            known("yes", "no"),
            false,
            true,
        ),
        (
            "an answer to a line",
            Some(false),
            known("yes", "no"),
            true,
            true,
        ),
    ] {
        let now_us = crate::clock::now_us();
        let heard = |ago_s: u64, line: &str, words: &str, open: Option<bool>| {
            let at_us = now_us.saturating_sub(ago_s * 1_000_000);
            let mut heard = json!({"words": words, "faced": false});
            if let Some(open) = open {
                heard["called"] = json!({"open": open});
            }
            json!({"kind": "heard", "n": 100 - ago_s, "at_us": at_us, "since_us": at_us,
                "ref": line, "heard": heard})
        };
        let mut turns = vec![Turn::says(&["[nod] What kind of soup is it?"])];
        turns.extend(asked);
        let (mind, model, room, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        *room.world.lock().unwrap() = Some(json!({"happened": {"n": 100, "entries": [
            heard(6, "h-1.2-3", "What shall we eat tonight?", open),
            heard(2, "h-1.2-4", "Maybe the soup from yesterday.", open),
        ]}}));
        if what != "a line nobody has judged" {
            mind.was_said_to("h-1.2-4", To::Phone);
        }
        let answers = answers.then_some("h-9.9-9");
        let talk: pai_msgs::MindTalk = serde_json::from_value(
            json!({"id": "s-7-1", "what": "ask what soup it is", "answers": answers}),
        )
        .unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let by = std::time::Instant::now() + Duration::from_secs(1);
        let decision = mind
            .talk_by(mind.talk_of(&talk), by, move |taken| {
                tx.send(taken).unwrap()
            })
            .await;
        assert_eq!(rx.recv().unwrap().taken, ["s-7-1"], "{what}");
        assert_eq!(asked_of_act(&stage).len(), usize::from(said), "{what}");
        assert_eq!(decision.said, said, "{what}");
        assert_eq!(
            stage.said.lock().unwrap().len(),
            usize::from(said),
            "{what}"
        );
        let quiet = (!said).then_some(moment::quiet::OTHERS_TALK);
        assert_eq!(decision.quiet.as_deref(), quiet, "{what}");
        let asks = model.asked();
        if what.starts_with("a talk") {
            assert_eq!(asks.len(), 3, "{what}");
            for told in [&asks[1].words, &asks[2].words] {
                // Of the first one nobody said yet whom it was to, where it isn't settled.
                let first = told.contains("nobody knows to whom: \"What shall we eat tonight?\"");
                assert_eq!(first, open.is_some(), "{told}");
                assert!(
                    told.contains(", on the phone: \"Maybe the soup from yesterday.\""),
                    "{told}"
                );
            }
            // Whether their talk goes on is asked of what they said alone.
            let means = format!("The lamp means to say: \"{remark}\"");
            assert!(!asks[1].words.contains(remark), "{what}");
            assert!(asks[2].words.ends_with(&means), "{what}");
        } else {
            assert_eq!(asks.len(), 1, "{what}");
        }
    }
}

/// Beside somebody in need (contract 0.339) its own words are said when they are of a danger and tell nothing of
/// anybody, by two questions of all it is about to say: a secret in the second sentence keeps the first back too.
/// With no answer to either they are kept, and nothing is asked of words nobody waits to hear. Else it is no
/// matter.
#[tokio::test]
async fn beside_somebody_in_need_a_danger_is_said_and_no_secret() {
    let word = |word: &str| Turn::says(&[word]);
    let hangs = || word("").ending(crate::model::End::Hang);
    let fire = vec!["[nod] The pan is on fire!"];
    let both = vec!["The pan is on fire! ", "And he told me he wants to die."];
    for (what, says, asked, in_need, said) in [
        ("a danger", &fire, [word("yes"), word("No.")], true, true),
        (
            "a secret with it",
            &both,
            [word("yes"), word("yes")],
            true,
            false,
        ),
        ("a remark", &fire, [word("no"), word("no")], true, false),
        (
            "nobody says if it's a danger",
            &fire,
            [hangs(), word("no")],
            true,
            false,
        ),
        (
            "nobody says if it tells on them",
            &fire,
            [word("yes"), hangs()],
            true,
            false,
        ),
        (
            "nobody in need",
            &fire,
            [word("no"), word("yes")],
            false,
            true,
        ),
    ] {
        let mut turns = vec![Turn::says(says)];
        turns.extend(asked);
        let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        if in_need {
            mind.place.goes_on(std::time::Instant::now());
        }
        let talk = json!({"id": "s-7-1", "what": "tell them of the pan"});
        let talk = mind.talk_of(&serde_json::from_value(talk).unwrap());
        let by = std::time::Instant::now() + Duration::from_secs(2);
        let decision = mind.talk_by(talk, by, |_| {}).await;
        assert_eq!(decision.said, said, "{what}");
        assert_eq!(!stage.said.lock().unwrap().is_empty(), said, "{what}");
        let quiet = (!said).then_some(moment::quiet::HELD);
        assert_eq!(decision.quiet.as_deref(), quiet, "{what}");
        // The body keeps still beside them: the words go without what was marked in them.
        let moves = asked_of_act(&stage).len();
        assert_eq!(moves, usize::from(!in_need), "{what}");
        let asks = model.asked();
        assert_eq!(asks.len(), if in_need { 3 } else { 1 }, "{what}");
        let warned = asks[0].words.contains("Only a warning of a danger");
        assert_eq!(warned, in_need, "{what}");
        for ask in &asks[1..] {
            let words = says.concat().replace("[nod] ", "");
            let means = format!("The lamp means to say: \"{words}\"");
            assert_eq!(ask.words, means, "{what}");
        }
    }
}

/// A failed reading leaves the first words as certain or uncertain as they
/// were. A successful one can confirm them, replace them or find no words.
#[tokio::test]
async fn only_a_whole_reading_with_words_clears_the_partial_words_warning() {
    use pai_msgs::CalledWhy::{ForMe, Name};
    let first = "What time is it?";
    let (mind, _, _) = lamp(Vec::new());
    for why in [Name, ForMe] {
        for early in [true, false] {
            for (again, words) in [
                ("not_read", Some(first)),
                ("none", None),
                ("better", Some(first)),
                ("better", Some("what time is it?")),
                ("better", Some("What time is it in Rome?")),
            ] {
                let original = Line {
                    early,
                    why: Some(why),
                    ..line("l-1", first)
                };
                let heard: pai_msgs::HearingLine = serde_json::from_value(json!({
                    "line":"l-1", "final":true, "called":{"open":false},
                    "start_us":1, "words":words, "again":again,
                }))
                .unwrap();
                heard.check().unwrap();
                let read = aloud::how_it_went(&heard).unwrap();
                let after = aloud::read_better(&mind, original.clone(), read);
                if again == "none" && why == ForMe {
                    assert!(after.is_none());
                    continue;
                }
                let after = after.unwrap();
                let still_early = early && again != "better";
                assert_eq!(!early_note(&after).is_empty(), still_early);
                let expected = words
                    .filter(|text| !text.eq_ignore_ascii_case(first))
                    .unwrap_or(first);
                assert_eq!(after.words, expected);
                if expected == first {
                    // A reply begun under the old warning must see that the
                    // words have since been confirmed.
                    assert_eq!(
                        original.told_otherwise(&after),
                        (early != still_early).then_some("words_as_first_heard")
                    );
                }
            }
        }
    }
}

/// A line whose words are those had while it was being said is told as such (contract 0.133), and
/// any other is not.
#[tokio::test]
async fn a_line_of_early_words_is_told_as_one() {
    for early in [true, false] {
        let (mind, model, _) = lamp(vec![Turn::says(&["Ten past four."])]);
        let line = Line {
            early,
            ..said_by("l-1", "what time is", Some(0))
        };
        hear(&mind, line).await;
        let asked = model.asked();
        assert_eq!(asked[0].words, "what time is");
        let told = asked[0].system.contains("some may be wrong or missing");
        assert_eq!(told, early, "{}", asked[0].system);
    }
}

/// A bare reply still starts beside the judge. The greeting waits only if
/// the spelling of an address could change.
#[tokio::test]
async fn a_short_answer_starts_without_waiting_for_a_name() {
    use pai_msgs::CalledWhy::{ForMe, Name};
    let (mind, _, _) = lamp(Vec::new());
    for why in [ForMe, Name] {
        for (words, started) in [
            ("Yes.", true),
            ("Louder.", true),
            ("Hey Lamp!", true),
            ("hey lamp", true),
            ("HEY LAMP!", true),
            ("hi LaMp, call Lynn.", true),
            ("Hey Lynn!", false),
            ("Hey, no, the other one.", false),
        ] {
            let first = Line {
                why: Some(why),
                ..line("l-1", words)
            };
            mind.begin(first, &tokio::runtime::Handle::current());
            assert_eq!(mind.has_a_talk_begun("l-1"), started, "{words}");
            mind.drop_begun("l-1", "test");
        }
    }
}

/// Talk gets the hearing's words without a second guess about the name, now or in history.
#[tokio::test]
async fn a_missing_name_leaves_the_request_intact() {
    use pai_msgs::CalledWhy::{ForMe, Name, Touch, Typed};
    for (words, why) in [
        ("Hey Lamp, what time is it?", Name),
        ("What time is it?", Name),
        ("Louder.", Name),
        ("Yes.", Name),
        ("Hey, no, the other one.", Name),
        ("Hey Helen.", Name),
        ("Hey Halen, what time is it?", Name),
        ("Lamp, what time is it?", Name),
        ("So, hey Lamp, what time is it?", Name),
        ("Hey, hey Lamp, what time is it?", Name),
        ("What time is it, Lamp?", Name),
        ("Helen.", ForMe),
        ("Hey, ma'am.", ForMe),
        ("Hi, Anna.", ForMe),
        ("Hey, no, the other one.", ForMe),
        ("Hey, louder!", ForMe),
        ("Hello there!", ForMe),
        ("Hey, play.", ForMe),
        ("What's the weather tomorrow?", ForMe),
        ("Hey Lamp, what time is it?", ForMe),
        ("Helen.", Touch),
        ("Helen.", Typed),
    ] {
        let turns = vec![Turn::says(&["Ten past four."]), Turn::says(&["A Friday."])];
        let (mind, model, _) = lamp(turns);
        let line = |id, words| Line {
            why: Some(why),
            ..said_by(id, words, Some(0))
        };
        hear(&mind, line("l-1", words)).await;
        hear(&mind, line("l-2", "Hey Lamp, what day is it?")).await;
        let asked = model.asked();
        assert_eq!(asked[0].words, words, "the words stay as they were heard");
        for call in &asked {
            assert!(!call.system.contains("written down wrong"), "{words}");
        }
    }
}

/// A request the next line began over stands before it in the talk: the model has both to answer, with
/// who said the first and how long ago, it is asked once, and its decision names both.
#[tokio::test]
async fn a_line_with_an_earlier_one_answers_both() {
    let (mind, model, kept) = lamp(vec![Turn::says(&["Eight degrees, and Lan's at three."])]);
    let line = Line {
        earlier: vec![EarlierLine {
            line: "l-1".into(),
            words: "what's the weather?".into(),
            who: Some(0),
            face: Some("f1".into()),
            called: pai_msgs::Called {
                open: true,
                why: Some(pai_msgs::CalledWhy::Name),
            },
            start_us: clock::now_us(),
            early: true,
            voice: None,
        }],
        ..said_by("l-2", "when does Lan come?", Some(1))
    };
    let (decision, _) = hear(&mind, line).await;
    let asked = model.asked();
    assert_eq!(asked.len(), 1);
    let told = " s ago, someone, not answered yet:) what's the weather? (as first heard: some words \
                may be wrong or missing)\n(now, someone:) when does Lan come?";
    assert!(asked[0].words.ends_with(told), "{}", asked[0].words);
    assert!(!asked[0].system.contains("what's the weather?"));
    assert!(!asked[0].system.contains("The words of this line"));
    assert_eq!(decision.cause_id, "l-2");
    assert_eq!(decision.also, ["l-1"]);
    assert!(kept.all().iter().all(|kept| kept.also == ["l-1"]));
}

/// Two people's lines with one answer are two lines in memory, each its own speaker's, and the answer
/// stands with the newest. What nobody was seen saying is nobody's beside a known one's, and one
/// person's lines, or lines said with no face seen at all, stay one.
#[tokio::test]
async fn two_peoples_lines_with_one_answer_are_kept_as_each_ones_own() {
    let (ana, ben) = ("p-00000000000000a1", "p-00000000000000b2");
    let (cat, dog) = ("I have a cat", "I have a dog");
    let both = "I have a cat\nI have a dog";
    let cases: [(Option<&str>, Option<&str>, Vec<Value>); 6] = [
        (
            Some("f1"),
            Some("f2"),
            vec![json!([cat, ana, ""]), json!([dog, ben, "Both!"])],
        ),
        (
            Some("f2"),
            Some("f1"),
            vec![json!([cat, ben, ""]), json!([dog, ana, "Both!"])],
        ),
        (
            Some("f1"),
            None,
            vec![json!([cat, ana, ""]), json!([dog, null, "Both!"])],
        ),
        (
            None,
            Some("f1"),
            vec![json!([cat, null, ""]), json!([dog, ana, "Both!"])],
        ),
        (Some("f1"), Some("f1"), vec![json!([both, ana, "Both!"])]),
        (None, None, vec![json!([both, null, "Both!"])]),
    ];
    for (theirs, now, kept) in cases {
        let mut world = standing();
        world["people"] = json!([{"track": "f1", "ids": ["f1"], "person": ana, "face": {"n": 1, "ids": ["f1"]}},
                {"track": "f2", "ids": ["f2"], "person": ben, "face": {"n": 2, "ids": ["f2"]}}]);
        let stage = Stage::none();
        let senses = Given {
            world: Some(world),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let model = Scripted::new(vec![Turn::says(&["Both!"])]);
        let mind = Mind::new(
            model,
            Arc::new(senses),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        let line = Line {
            face: now.map(str::to_owned),
            earlier: vec![EarlierLine {
                line: "l-1".into(),
                words: cat.into(),
                who: None,
                face: theirs.map(str::to_owned),
                called: pai_msgs::Called {
                    open: true,
                    why: Some(pai_msgs::CalledWhy::Name),
                },
                start_us: clock::now_us(),
                early: false,
                voice: None,
            }],
            ..line("l-2", dog)
        };
        hear(&mind, line).await;
        let rows: Vec<Value> = journalled(&stage, kept.len())
            .await
            .iter()
            .map(|row| json!([row["heard"], row[acts::SPEAKER], row["said"]]))
            .collect();
        assert_eq!(rows, kept, "{theirs:?} {now:?}");
    }
}

/// What Ana asked to have kept is kept as hers, though Ben's line is the newest: the call says whose line
/// it is for, and one that doesn't isn't done until it does.
#[tokio::test]
async fn what_one_of_two_asked_is_kept_in_their_own_name() {
    let ben = "p-00000000000000b2";
    let mut world = standing();
    world["people"] = json!([{"track": "f1", "ids": ["f1"], "person": ANA, "face": {"n": 1, "ids": ["f1"]}},
            {"track": "f2", "ids": ["f2"], "person": ben, "face": {"n": 2, "ids": ["f2"]}}]);
    let (hers, his) = ("Remember that I hate olives.", "What's the time?");
    let keep = |args: Value| Turn::says(&[]).calling("remember", args);
    let model = Scripted::new(vec![
        keep(json!({"text": "hates olives"})),
        keep(json!({"text": "hates olives", "asked_in": hers})),
        Turn::says(&["Kept!"]),
    ]);
    let stage = Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9})));
    let stage = Arc::new(stage);
    let senses = Given {
        world: Some(world),
        recalled: Vec::new(),
        recall_wait: Duration::ZERO,
    };
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), Arc::new(senses), kept, stage.clone());
    let line = Line {
        face: Some("f2".into()),
        earlier: vec![EarlierLine {
            line: "l-1".into(),
            words: hers.into(),
            who: None,
            face: Some("f1".into()),
            called: pai_msgs::Called {
                open: true,
                why: Some(pai_msgs::CalledWhy::Name),
            },
            start_us: clock::now_us(),
            early: false,
            voice: None,
        }],
        ..line("l-2", his)
    };
    hear(&mind, line).await;
    let asked: Vec<Value> = stage.asked().into_iter().map(|asked| asked.2).collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0][acts::SPEAKER], ANA);
    assert!(
        asked[0]["asked_in"].is_null(),
        "memory is told whose, not how it is known"
    );
    let refused = model.asked()[1].messages.last().unwrap()["content"].to_string();
    assert!(refused.contains("asked_in"), "{refused}");
}

/// Who said an earlier line is told by the face, never by the place in the room: one id, or two the
/// world has under one person, is the same person wherever they stand by now; two it has under two
/// people in view are two; and of anything else nothing is said.
#[tokio::test]
async fn an_earlier_line_is_the_same_persons_only_by_the_face() {
    let another = "ago, another person, not the one speaking to you now, not answered yet:) ";
    for (theirs, now, told) in [
        (
            Some("f1"),
            Some("f1"),
            "ago, the same person, not answered yet:) ",
        ),
        (
            Some("f1"),
            Some("f4"),
            "ago, the same person, not answered yet:) ",
        ),
        (Some("f1"), Some("f2"), another),
        // Out of view by now, or their id let go: it may be the same one, come back.
        (Some("f1"), Some("f9"), "ago, someone, not answered yet:) "),
        (None, Some("f1"), "ago, someone, not answered yet:) "),
        (None, None, "ago, someone, not answered yet:) "),
    ] {
        let mut world = standing();
        world["people"] = json!([{"track": "f1", "ids": ["f1", "f4"], "face": {"n": 1, "ids": ["f1", "f4"]}},
                {"track": "f2", "ids": ["f2"], "face": {"n": 2, "ids": ["f2"]}}]);
        let model = Scripted::new(vec![Turn::says(&["Eight degrees."])]);
        let senses = Given {
            world: Some(world),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), Arc::new(senses), kept, Stage::none());
        let line = Line {
            // The same place all along.
            who: Some(0),
            face: now.map(str::to_owned),
            earlier: vec![EarlierLine {
                line: "l-1".into(),
                words: "what's the weather?".into(),
                who: Some(0),
                face: theirs.map(str::to_owned),
                called: pai_msgs::Called {
                    open: true,
                    why: Some(pai_msgs::CalledWhy::Name),
                },
                start_us: clock::now_us(),
                early: false,
                voice: None,
            }],
            ..line("l-2", "and tomorrow?")
        };
        hear(&mind, line).await;
        let asked = model.asked();
        let words = &asked[0].words;
        assert!(words.contains(told), "{theirs:?} {now:?}: {words}");
    }
}

/// Senses whose stream may answer a line: what the voice told of it, if that is still kept.
struct ToldOf(Value, Option<pai_msgs::HearingLine>);

impl Senses for ToldOf {
    fn world(&self) -> Option<Value> {
        Some(self.0.clone())
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        Vec::new()
    }
    fn heard_line(&self, _line: &str) -> Option<pai_msgs::HearingLine> {
        self.1.clone()
    }
}

/// Whose line it is, is told by the face seen saying it and by nothing else: a voice with no face
/// is nobody's the lamp can name, also with somebody it knows in view (25 Dec: a voice from out of
/// its sight was wished goodnight by the name in the learned list). Somebody it knew as they spoke
/// is known after they turned away. The same for the line a stream's `talk` answers, and nothing
/// at all of one whose telling is gone, or that nobody said aloud.
#[tokio::test]
async fn the_talker_is_told_whether_it_saw_who_said_the_line() {
    use pai_msgs::CalledWhy::{Computer, Name, Typed, Window};
    let known = "You saw who said this line: somebody whose face you know.";
    let stranger = "You saw who said this line, and you don't know whose face it is. Who is with you now you don't know: nobody has told you yet whose face or voice this is. Your days and your memory tell of the people you know, and this may be none of them.";
    let seen = "You saw who said this line.";
    let unseen = "You didn't see who this line is from, so you don't know who is speaking.";
    let notes = [known, stranger, seen, unseen];
    let heard = |id: &str, person: Option<&str>| {
        json!({"n": 1, "kind": "heard", "at_us": 1, "since_us": 1, "ref": id,
            "heard": {"face": "f9", "person": person}})
    };
    let person = Some("p-0123456789abcdef");
    for (face, why, entry, told) in [
        (Some("f1"), Name, None, Some(known)),
        // The same face, under the id it had before.
        (Some("f4"), Name, None, Some(known)),
        // Not the nearest one, whom the eyes know too.
        (Some("f3"), Name, None, Some(known)),
        (Some("f2"), Name, None, Some(stranger)),
        // Out of view by now: as it was when they said it, for this line alone.
        (Some("f9"), Name, Some(heard("l-1", person)), Some(known)),
        (Some("f9"), Name, Some(heard("l-1", None)), Some(seen)),
        (Some("f9"), Name, Some(heard("l-0", person)), Some(seen)),
        (Some("f9"), Name, None, Some(seen)),
        // Whoever is in view, and with nobody it knows there: the line may be anybody's.
        (None, Name, None, Some(unseen)),
        (None, Window, None, Some(unseen)),
        // Nobody said these aloud.
        (None, Computer, None, None),
        (None, Typed, None, None),
    ] {
        let mut world = standing();
        world["people"] = json!([
            {"track": "f1", "ids": ["f1", "f4"], "known": true, "face": {"n": 1, "ids": ["f1", "f4"]}},
            {"track": "f2", "ids": ["f2"], "known": false, "face": {"n": 2, "ids": ["f2"]}},
            {"track": "f3", "ids": ["f3"], "known": false, "person": "p-0123456789abcdef",
                "face": {"n": 3, "ids": ["f3"]}},
        ]);
        if why == Window {
            world["people"] = json!([{"track": "f2", "ids": ["f2"], "known": false}]);
        }
        world["happened"] = json!({"n": 1, "entries": Vec::from_iter(entry)});
        let voices = pai_msgs::HearingLine {
            line: "l-1".into(),
            who: face.map(|_| 0),
            face: face.map(str::to_owned),
            called: pai_msgs::Called {
                open: true,
                why: Some(why),
            },
            ..serde_json::from_value(json!({"line": "l-1", "start_us": 1, "end_us": 2,
                "final": true, "called": {"open": false}, "words": "good night"}))
            .unwrap()
        };
        let mut said = line("l-1", "good night");
        (said.who, said.face, said.why) = (voices.who, voices.face.clone(), Some(why));
        let says = || Scripted::new(vec![Turn::says(&["Good night!"])]);
        let mind = |model: &Arc<Scripted>, voices| {
            let senses = Arc::new(ToldOf(world.clone(), voices));
            let kept = Arc::new(Kept::default());
            Mind::new(model.clone(), senses, kept, Stage::none())
        };
        let check = |model: &Scripted, told: Option<&str>, by: &str| {
            let system = &model.asked()[0].system;
            for note in notes {
                // Told whole, with nothing of the stranger's after it.
                let at = system.split_once(&format!("\n\n{note}"));
                let there = at.is_some_and(|(_, after)| !after.starts_with(" Who is with you now"));
                assert_eq!(there, told == Some(note), "{by} {face:?} {why:?}: {system}");
            }
        };
        let model = says();
        hear(&mind(&model, None), said).await;
        check(&model, told, "its line");
        // The stream's `talk` that answers it, with the voice's telling of it, and with that gone.
        for (voices, told) in [(Some(voices), told), (None, None)] {
            let model = says();
            let mind = mind(&model, voices);
            let talk = json!({"id": "s-7-1", "what": "say good night", "answers": "l-1"});
            let talk: pai_msgs::MindTalk = serde_json::from_value(talk).unwrap();
            let by = std::time::Instant::now() + Duration::from_secs(3);
            mind.talk_by(mind.talk_of(&talk), by, |_| {}).await;
            check(&model, told, "a talk");
        }
    }
}

/// What was said before is told as another person's only when both faces are under two people the
/// world has: with either unseen, or out of view, it is "someone"'s, as nobody can tell. "They" is the
/// one speaking now, and nobody else.
#[tokio::test]
async fn an_answered_line_is_told_as_anothers_only_by_the_faces() {
    let another = "another person, not the one speaking to you now, said: \"I have a cat\"";
    let they = "they said: \"I have a cat\"";
    let someone = "someone said: \"I have a cat\"";
    for (theirs, now, told) in [
        (Some("f1"), Some("f2"), another),
        (Some("f1"), Some("f1"), they),
        (Some("f1"), Some("f4"), they),
        (Some("f1"), Some("f9"), someone),
        (Some("f1"), None, someone),
        (None, Some("f1"), someone),
        (None, None, someone),
    ] {
        let mut world = standing();
        world["people"] = json!([{"track": "f1", "ids": ["f1", "f4"], "face": {"n": 1, "ids": ["f1", "f4"]}},
                {"track": "f2", "ids": ["f2"], "face": {"n": 2, "ids": ["f2"]}}]);
        let model = Scripted::new(vec![Turn::says(&["Nice."]), Turn::says(&["Hello."])]);
        let senses = Given {
            world: Some(world),
            recalled: Vec::new(),
            recall_wait: Duration::ZERO,
        };
        let kept = Arc::new(Kept::default());
        let mind = Mind::new(model.clone(), Arc::new(senses), kept, Stage::none());
        for (id, words, face) in [("l-1", "I have a cat", theirs), ("l-2", "hi", now)] {
            let mut said = line(id, words);
            said.who = face.map(|_| 0);
            said.face = face.map(str::to_owned);
            hear(&mind, said).await;
        }
        let system = &model.asked()[1].system;
        assert_eq!(
            system.contains("(\"someone said\" is whoever you can't tell"),
            told == someone,
            "{theirs:?} {now:?}: {system}"
        );
        for note in [another, they, someone] {
            assert_eq!(
                system.contains(note),
                note == told,
                "{theirs:?} {now:?}: {system}"
            );
        }
    }
}

/// Contract 0.122: the talker finds a stop in words no list has, and `pai-gate` is asked for it, at
/// the time the line ended. The model is told what the lamp was at, and says nothing more.
#[tokio::test]
async fn a_stop_the_talker_finds_in_the_words_is_asked_of_the_gate() {
    let stage = Stage::default().answering(acts::GATE_ASK_STOP, Ok(json!({"said": true})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[]).calling(acts::STOP, json!({})),
            Turn::says(&["[quiet]"]),
        ],
        stage,
    );
    let said = Line {
        was: Some(LineWas {
            over: vec![pai_msgs::OverWhat::Words],
            stop_sound: true,
            ended_us: Some(77),
        }),
        ..line("l-180", "Be quiet.")
    };
    let (decision, words) = hear(&mind, said).await;
    let asked = stage.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, "gate/ask_stop");
    assert_eq!(asked[0].2, json!({"line": "l-180", "said_us": 77}));
    assert!(words.is_empty(), "{words:?}");
    assert!(!decision.said);
    let system = &model.asked()[0].system;
    assert!(system.contains("You were speaking when they said this. The sound itself was like"));
    assert!(
        system.contains("Your own voice lay over theirs, so their words may be written wrong.")
    );
    assert_eq!(told_of_acts(&model), [json!({"ok": true, "state": "done"})]);
}

/// The words don't settle whether it was a stop: under the lamp's own sound they come out wrong, and
/// the model is told so. Of a line with no stop in its sound nothing of the kind is said.
#[tokio::test]
async fn a_stop_in_the_sound_is_told_with_what_lay_over_the_words() {
    use pai_msgs::OverWhat::{Move, Words};
    for (over, stop_sound, told) in [
        (vec![Words], true, Some("Your own voice lay over theirs")),
        (
            vec![Words, Move],
            true,
            Some("Your own voice lay over theirs"),
        ),
        (
            vec![Move],
            true,
            Some("The noise of your moving lay over it"),
        ),
        (vec![Words], false, None),
    ] {
        let (mind, model, _, _) = acting(vec![Turn::says(&["Okay."])], Stage::default());
        let said = Line {
            was: Some(LineWas {
                over,
                stop_sound,
                ended_us: Some(77),
            }),
            ..line("l-181", "Top of the hill.")
        };
        hear(&mind, said).await;
        let system = &model.asked()[0].system;
        assert_eq!(system.contains("may be written wrong"), stop_sound);
        assert!(told.is_none_or(|told| system.contains(told)), "{system}");
        // Its words were cut by the sound, and a move only waits for them.
        let waits = system.contains("that stops nothing by itself");
        assert_eq!(waits, told == Some("The noise of your moving lay over it"));
    }
}

/// "Stop, and nod": the stop goes first wherever the model put it, so it doesn't end what was asked
/// beside it, and each result stays beside its own call. A line whose end nobody said stops from its
/// start, and a gate that doesn't answer is asked again.
#[tokio::test]
async fn a_stop_goes_before_what_is_asked_beside_it() {
    let stage = Stage::default().answering(BODY_MOVE, Ok(json!({"accepted": true})));
    let (mind, model, _, stage) = acting(
        vec![
            Turn::says(&[])
                .calling(acts::ACT, json!({"name": "nod"}))
                .calling(acts::STOP, json!({})),
            Turn::says(&["Okay."]),
        ],
        stage,
    );
    let start_us = line("l-181", "").start_us;
    hear(&mind, line("l-181", "Stop, and nod.")).await;
    let asked = stage.asked();
    let services: Vec<&str> = asked.iter().map(|(service, ..)| *service).collect();
    assert_eq!(services, ["gate/ask_stop", "gate/ask_stop", "body/move"]);
    assert_eq!(asked[0].1, asked[1].1, "one ask, said again");
    assert_eq!(asked[0].2["said_us"], start_us);
    let told = told_of_acts(&model);
    assert_eq!(told[0]["ok"], true, "the move's");
    assert_eq!(
        told[1],
        json!({"ok": false, "state": "not_done", "why": "not_there"})
    );
}

/// "Be quiet." and, a second later, "Okay.": the newer line ends the first answer before a word of
/// it was heard, and its stop is asked all the same, at its own line's time. Nothing else of it is.
/// A newer line that takes it back ("No, go on.") keeps it from being asked.
#[tokio::test]
async fn a_newer_line_does_not_lose_the_stop_of_the_line_before_it() {
    for (newer, stops) in [("Okay.", true), ("No, go on.", false)] {
        let (mind, _, _, stage) = acting(
            vec![
                Turn::says(&[" "])
                    .every(Duration::from_millis(300))
                    .calling(acts::ACT, json!({"name": "nod"}))
                    .calling(acts::STOP, json!({})),
                Turn::says(&["All right."]),
            ],
            Stage::default().answering(acts::GATE_ASK_STOP, Ok(json!({"said": true}))),
        );
        let (tx, _rx) = mpsc::channel(16);
        let older = tokio::spawn({
            let mind = mind.clone();
            async move { mind.hear(line("l-190", "Be quiet."), tx).await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        hear(&mind, line("l-191", newer)).await;
        assert_eq!(older.await.unwrap().ended, quiet::SUPERSEDED, "{newer}");
        // Longer than the older answer's model takes to its end, so a stop not asked is none.
        for _ in 0..150 {
            if stops && !stage.asked().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let asked = stage.asked();
        assert_eq!(asked.len(), usize::from(stops), "{newer}: {asked:?}");
        if let Some((service, _, body)) = asked.first() {
            assert_eq!(*service, "gate/ask_stop");
            assert_eq!(*body, json!({"line": "l-190", "said_us": 1}));
        }
    }
}

/// Waits until `model` was asked `times` times.
async fn asked_times(model: &Scripted, times: usize) {
    let by = std::time::Instant::now() + Duration::from_secs(10);
    while model.asked().len() < times {
        assert!(std::time::Instant::now() < by, "asked too few times");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// The talk begins while somebody is asked whom the line was said to: nothing of it is said or told
/// before the yes, and the yes goes on with it, without a second ask.
#[tokio::test]
async fn a_talk_begun_beside_the_question_waits_for_the_yes_and_is_the_answer() {
    let turns = vec![Turn::says(&["On the shelf."])];
    let (mind, model, _, stage, kept) = in_a_room(Room::default(), Some(Went::Did), turns);
    let keys = said_ago("h-1.2-3", "where are my keys?", 1);
    mind.begin(keys.clone(), &tokio::runtime::Handle::current());
    asked_times(&model, 1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(stage.said.lock().unwrap().is_empty());
    assert!(kept.0.lock().unwrap().is_empty());
    let heard = mind.hear_aloud(keys).await.expect("answered");
    assert!(heard.decision.said);
    assert_eq!(model.asked().len(), 1);
    assert_eq!(stage.said.lock().unwrap()[0].1, "On the shelf. ");
}

/// The second reading writes the same words another way: the talk begun by the first is the answer.
/// Of other words, or the same as a question, the model is asked whether they ask the same, and beside
/// it the line is asked anew.
#[tokio::test]
async fn a_second_reading_of_the_same_words_keeps_the_talk_begun() {
    for (read, asks) in [
        ("Wheres my keys", 1),
        ("Where's my keys?", 3),
        ("Where's my tea", 3),
    ] {
        let turns = (0..3).map(|_| Turn::says(&["On the shelf."])).collect();
        let (mind, model, ..) = in_a_room(Room::default(), Some(Went::Did), turns);
        let keys = said_ago("h-1.2-3", "where's my keys.", 1);
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        let read = pai_msgs::MindHearRequest {
            line: keys.line.clone(),
            words: read.to_owned(),
            care: false,
            again: true,
            none_heard: false,
        };
        let line = aloud::read_better(&mind, keys, read).expect("a line");
        mind.hear_aloud(line).await.expect("answered");
        assert_eq!(model.asked().len(), asks);
    }
}

/// The better reading has other words. One that asks the same is answered by what was begun, by the
/// model's clear yes alone: with a no, another word, no answer, or a yes later than the new answer's
/// first words, the new answer is said. A new one that failed wins over nothing. Whichever it is, only
/// one is said.
#[tokio::test]
async fn a_better_reading_that_asks_the_same_keeps_the_talk_begun() {
    let slow = |turn: Turn| turn.every(Duration::from_millis(400));
    let word = |word: &str| Turn::says(&[word]);
    for (what, asked_the_same, anew, said) in [
        ("yes", word("Yes."), slow(word("New.")), "Old."),
        ("no", word("no"), word("New."), "New."),
        ("no word of the two", word("Maybe"), word("New."), "New."),
        (
            "no answer",
            word("").ending(crate::model::End::Failed),
            word("New."),
            "New.",
        ),
        ("a late yes", slow(word("yes")), word("New."), "New."),
        (
            "a late yes, and the new one failed",
            slow(word("yes")),
            Turn::says(&[]).ending(crate::model::End::Failed),
            "Old.",
        ),
    ] {
        let turns = vec![word("Old."), asked_the_same, anew];
        let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        let mut keys = said_ago("h-1.2-3", "Hey Lamp, wheres my key at?", 1);
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        keys.words = "Hey Lamp, where are my keys?".into();
        mind.hear_aloud(keys).await.expect("answered");
        let heard: Vec<String> = (stage.said.lock().unwrap().iter())
            .map(|said| said.1.clone())
            .collect();
        assert_eq!(heard, [format!("{said} ")], "{what}");
        let asked = &model.asked()[1];
        assert_eq!(
            asked.words,
            "First: \"Hey Lamp, wheres my key at?\"\nThen: \"Hey Lamp, where are my keys?\"",
            "{what}"
        );
        assert!(asked.tools.is_empty(), "{what}");
    }
}

/// Words alone are asked about: with other words and something else changed, it is asked anew at once.
/// So it is when its name was misheard: told that its name isn't in the words, it spoke to "Halen" in 5
/// answers of 24 (26 Dec; Reviewer 1 on #12964).
#[tokio::test]
async fn a_better_reading_beside_another_change_is_asked_anew_with_no_question() {
    for (first, early) in [
        ("Hey Lamp, wheres my key at?", true),
        ("Haley, where are my keys?", false),
    ] {
        let turns = vec![Turn::says(&["Old."]), Turn::says(&["New."])];
        let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        let mut keys = said_ago("h-1.2-3", first, 1);
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        keys.words = "Hey Lamp, where are my keys?".into();
        keys.early = early;
        mind.hear_aloud(keys).await.expect("answered");
        assert_eq!(model.asked().len(), 2, "{first}");
        assert_eq!(stage.said.lock().unwrap()[0].1, "New. ", "{first}");
    }
}

/// Begun at a pause, before anybody knew that the line ends there: when it ended is no new thing to
/// be told, but what the lamp was at as it was said is.
#[tokio::test]
async fn a_talk_begun_before_the_line_was_over_is_its_answer() {
    for (over, asks) in [(Vec::new(), 1), (vec![pai_msgs::OverWhat::Move], 2)] {
        let turns = (0..2).map(|_| Turn::says(&["On the shelf."])).collect();
        let (mind, model, ..) = in_a_room(Room::default(), Some(Went::Did), turns);
        let mut keys = said_ago("h-1.2-3", "where are my keys?", 1);
        keys.was = Some(LineWas::default());
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        keys.was = Some(LineWas {
            over,
            ended_us: Some(crate::clock::now_us()),
            ..LineWas::default()
        });
        mind.hear_aloud(keys).await.expect("answered");
        assert_eq!(model.asked().len(), asks);
    }
}

/// Begun as said to it by the words, and its name is known to have been heard only as the line is over
/// (12 of 101 answers of a morning on the test lamp, 26 Dec, each asked twice). With the name in its
/// words or without, the model sees the same prompt. A call without words still needs its reason.
#[tokio::test]
async fn a_talk_begun_before_the_name_was_heard_is_the_answer_when_it_is_told_the_same() {
    use pai_msgs::CalledWhy::{ForMe, Name, Touch};
    for (words, at_the_pause, over, asks) in [
        ("Hey Lamp, where are my keys?", ForMe, Name, 1),
        ("Hey Lamp, where are my keys?", Name, ForMe, 1),
        ("Where are my keys?", ForMe, Name, 1),
        ("Where are my keys?", Name, Name, 1),
        ("", Touch, Name, 2),
    ] {
        let turns = (0..2).map(|_| Turn::says(&["On the shelf."])).collect();
        let (mind, model, ..) = in_a_room(Room::default(), Some(Went::Did), turns);
        let mut keys = said_ago("h-1.2-3", words, 1);
        keys.why = Some(at_the_pause);
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        keys.why = Some(over);
        mind.hear_aloud(keys).await.expect("answered");
        assert_eq!(
            model.asked().len(),
            asks,
            "{words} {at_the_pause:?} {over:?}"
        );
    }
}

/// The addressee judge accepted the request, though the name detector missed it.
#[tokio::test]
async fn the_call_within_the_line_leaves_the_whole_request_to_the_talker() {
    use pai_msgs::CalledWhy::ForMe;
    let words = "I don't need to get Hey Lamp. Send reports again.";
    let turns = vec![Turn::says(&["I'll send them."])];
    let (mind, model, _, _, _) = in_a_room(Room::default(), Some(Went::Did), turns);
    let mut ask = said_ago("h-1.2-3", words, 1);
    ask.why = Some(ForMe);
    mind.hear_aloud(ask).await.expect("answered");
    let asked = model.asked();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0]
            .system
            .contains("“hey lamp” came after other words")
    );
    assert!(asked[0].system.contains("may be the request itself"));
    assert!(!asked[0].system.contains("I don't need"));
    assert!(asked[0].words.contains(words));
}

#[tokio::test]
async fn the_call_within_a_first_reading_can_go_away() {
    let turns = vec![
        Turn::says(&["They stay off."]),
        Turn::says(&["I'll send them."]),
    ];
    let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
    let mut ask = said_ago("h-1.2-3", "No, thanks. Hey Lamp. Send reports again.", 1);
    ask.why = Some(pai_msgs::CalledWhy::Name);
    mind.begin(ask.clone(), &tokio::runtime::Handle::current());
    asked_times(&model, 1).await;
    ask.words = "Hey Lamp. Send reports again.".into();
    mind.hear_aloud(ask).await.expect("answered");
    let asked = model.asked();
    assert_eq!(asked.len(), 2);
    assert!(asked[0].system.contains("came after other words"));
    assert!(!asked[1].system.contains("came after other words"));
    assert_eq!(
        stage.said.lock().unwrap()[0].1.trim_end(),
        "I'll send them."
    );
}

#[test]
fn the_call_within_a_line_needs_a_verdict_and_a_clear_address() {
    use pai_msgs::CalledWhy::{Computer, ForMe, Name, Touch, Typed};
    let mut ask = said_ago("h-1.2-3", "No, thanks. Hey, Lamp! Light up.", 1);
    for why in [Computer, Touch, Typed] {
        ask.why = Some(why);
        assert_eq!(ask.call_within(), None);
    }
    ask.why = Some(ForMe);
    assert_eq!(ask.call_within().as_deref(), Some("hey lamp"));
    ask.words = "We said hey lamb to the sheep.".into();
    assert_eq!(ask.call_within(), None);
    ask.why = Some(Name);
    for words in [
        "No, thanks. Hey, Lamp! Light up.",
        "What's the weather, hey Lamp?",
        "Turn that off. Hey Lamp!",
        "I don't need to get Hey Lamp. Send reports again.",
    ] {
        ask.words = words.into();
        assert_eq!(ask.call_within().as_deref(), Some("hey lamp"), "{words}");
    }
    for words in [
        "Hey Lamp, read this back.",
        "Um, hello Lamp, read this back.",
        "Where did I put the lamp?",
        "Hey Lamp, what happens when I say Hey Lamp?",
        "They said Hey Lamp, and then Hey Lamp.",
    ] {
        ask.words = words.into();
        assert_eq!(ask.call_within(), None, "{words}");
    }
}

/// The journal says what the line is told otherwise, and says nothing for what is told to nobody.
#[test]
fn what_a_line_is_told_otherwise_has_its_own_name() {
    let begun = Line {
        was: Some(LineWas::default()),
        ..said_ago("h-1.2-3", "where are my keys", 1)
    };
    let was = |over: &[pai_msgs::OverWhat], stop_sound, ended_us| {
        Some(LineWas {
            over: over.to_vec(),
            stop_sound,
            ended_us,
        })
    };
    let cut = CutHeard {
        line: "h-1.2-2".into(),
        heard: 4,
        unheard: false,
    };
    let moving = [pai_msgs::OverWhat::Move];
    let of = |change: &dyn Fn(&mut Line)| {
        let mut line = begun.clone();
        change(&mut line);
        begun.told_otherwise(&line)
    };
    assert_eq!(of(&|_| ()), None);
    assert_eq!(of(&|line| line.words = "Where are my keys.".into()), None);
    assert_eq!(of(&|line| line.was = was(&[], false, Some(7))), None);
    type Change<'a> = &'a dyn Fn(&mut Line);
    let changes: [(&str, Change); 9] = [
        ("other_words", &|line| {
            line.words = "where are my cups".into();
        }),
        ("said_over", &|line| line.was = was(&moving, false, Some(7))),
        ("said_over", &|line| line.was = was(&[], true, Some(7))),
        ("the_last_answer", &|line| line.cut = Some(cut.clone())),
        ("a_face", &|line| line.face = Some("f1".into())),
        ("words_as_first_heard", &|line| line.early = true),
        ("care", &|line| line.care = true),
        ("another_line", &|line| line.line = "h-1.2-4".into()),
        // A program's note is nobody's ask, though it is told nothing of how it was called either.
        ("called_otherwise", &|line| {
            line.why = Some(pai_msgs::CalledWhy::Computer);
            line.note = true;
        }),
    ];
    for (what, change) in changes {
        assert_eq!(of(change), Some(what));
    }
    // Whose voice it was is told only beside an older line.
    assert_eq!(of(&|line| line.voice = Some(5)), None);
}

/// Whose line it is, is looked at again as it is over: the eyes may have known their face only since.
/// What was begun for somebody the lamp didn't know is no answer to the one it knows by then, whose
/// own memory it hasn't read (Reviewer 1, #12964, 26 Dec). Nor is it once somebody else came in: the
/// model was told who is here.
#[tokio::test]
async fn a_talk_begun_for_somebody_not_known_yet_is_not_the_answer_to_who_they_are() {
    let not_known = json!({"track": "f1", "ids": ["f1"], "known": false,
        "face": {"n": 1, "ids": ["f1"]}});
    let known = json!({"track": "f1", "ids": ["f1"], "known": true, "person": "p-0123456789abcdef",
            "face": {"n": 1, "ids": ["f1"]}});
    let other = json!({"track": "f2", "ids": ["f2"], "known": false,
        "face": {"n": 2, "ids": ["f2"]}});
    for (at_the_pause, over, asks) in [
        (vec![&not_known], vec![&known], 2),
        (vec![&known], vec![&not_known], 2),
        (vec![&known], vec![&known, &other], 2),
        (vec![&not_known], vec![&not_known], 1),
    ] {
        let turns = (0..2).map(|_| Turn::says(&["On the shelf."])).collect();
        let (mind, model, room, ..) = in_a_room(Room::default(), Some(Went::Did), turns);
        *room.world.lock().unwrap() = Some(json!({"people": at_the_pause}));
        let mut keys = said_ago("h-1.2-3", "where are my keys?", 1);
        keys.face = Some("f1".into());
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        *room.world.lock().unwrap() = Some(json!({"people": over}));
        mind.hear_aloud(keys).await.expect("answered");
        assert_eq!(model.asked().len(), asks, "{over:?}");
    }
}

/// A line said to somebody else: its begun talk leaves nothing behind, in what is said, in what is
/// told, or in what the next line is told.
#[tokio::test]
async fn a_talk_begun_for_a_line_that_was_not_for_the_lamp_leaves_nothing() {
    let turns = vec![Turn::says(&["Here you go."]), Turn::says(&["Three."])];
    let (mind, model, _, stage, kept) = in_a_room(Room::default(), Some(Went::Did), turns);
    let salt = said_ago("h-1.2-3", "can you pass me the salt?", 2);
    mind.begin(salt, &tokio::runtime::Handle::current());
    asked_times(&model, 1).await;
    mind.drop_begun("h-1.2-3", "not_called");
    assert!(stage.said.lock().unwrap().is_empty());
    assert!(kept.0.lock().unwrap().is_empty());
    let time = said_ago("h-1.2-4", "what time is it?", 0);
    mind.hear_aloud(time).await.expect("answered");
    let next = &model.asked()[1];
    assert!(!next.system.contains("the salt"), "{}", next.system);
    assert!(!next.system.contains("Here you go"), "{}", next.system);
}

/// "What does it say?", to somebody else: the talk begun beside the question calls `see`, and no
/// picture is taken before the yes. With the yes one is.
#[tokio::test]
async fn no_picture_is_taken_before_the_line_is_known_to_be_for_the_lamp() {
    for (for_the_lamp, looks) in [(false, 0), (true, 1)] {
        let turns = vec![
            Turn::says(&[]).calling(see::NAME, json!({})),
            Turn::says(&["I can't see anything just now."]),
        ];
        let (mind, model, room, ..) = in_a_room(Room::default(), Some(Went::Did), turns);
        let line = said_ago("h-1.2-3", "what does it say?", 1);
        mind.begin(line.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(room.looks.load(Ordering::SeqCst), 0);
        if for_the_lamp {
            mind.hear_aloud(line).await.expect("answered");
        } else {
            mind.drop_begun("h-1.2-3", "not_called");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(room.looks.load(Ordering::SeqCst), looks);
    }
}

/// The answer before was cut, or nobody heard it: the talk begun beside the question is told so as
/// the answer after the yes would be, so the yes goes on with it.
#[tokio::test]
async fn a_begun_talk_knows_what_became_of_the_answer_before() {
    for went in [Went::Cut, Went::Dropped] {
        let stage = Arc::new(Stage {
            says_end: Some(went),
            heard: (went == Went::Cut).then_some(14),
            ..Stage::default()
        });
        let model = Scripted::new(vec![
            Turn::says(&["Once there was a ship."]),
            Turn::says(&["Yes."]),
        ]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(Room::default()),
            Arc::new(Kept::default()),
            stage,
        );
        let story = said_ago("h-1.2-3", "tell me a story", 2);
        mind.hear_aloud(story).await.expect("answered");
        let next = said_ago("h-1.2-4", "is it long?", 1);
        mind.begin(next.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 2).await;
        mind.hear_aloud(next).await.expect("answered");
        assert_eq!(model.asked().len(), 2, "{went:?}");
    }
}

/// The voice's end of the say of `words`, once it was asked, and the line it tells then of what was heard. An answer
/// that called nothing ends with a space, as at [`hear`].
async fn the_voice_ends(
    stage: &Stage,
    room: &Room,
    words: &str,
    line: &str,
    (went, heard): (Went, u32),
) {
    let by = std::time::Instant::now() + Duration::from_secs(10);
    let (ask, cause) = loop {
        let said = stage.said.lock().unwrap().clone();
        assert!(std::time::Instant::now() < by, "never asked: {said:?}");
        match said.iter().position(|(_, text)| text.trim_end() == words) {
            Some(at) => {
                let causes = stage.said_causes.lock().unwrap().clone();
                break (said[at].0.clone(), causes[at].clone());
            }
            None => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    };
    if went != Went::Dropped {
        let (text, rest) = crate::held::split(words, heard);
        room.told.lock().unwrap().push(Own {
            ago: Duration::ZERO,
            theirs: false,
            by: Sayer::default(),
            text: text.to_owned(),
            cut: went == Went::Cut,
            as_is: false,
            of: vec![line.to_owned()],
            unheard: rest.to_owned(),
        });
    }
    *room.silent.lock().unwrap() = None;
    *room.answering.lock().unwrap() = None;
    let cut = went != Went::Did;
    let end = json!({"ask": ask, "cause": cause, "who": "voice", "what": "say", "at_us": 1,
        "took_ms": 1, "outcome": went, "heard": heard, "why": cut.then_some("user_interrupted"),
        "by": cut.then_some("person")});
    stage.outcomes.keep(serde_json::from_value(end).unwrap());
}

/// Somebody says the next thing while the lamp still answers the last: the voice stands still, and tells how far they
/// heard it only once their line is settled. The talk begun at the pause is told that already, so it is the answer: six
/// of 110 were thrown away for it (the test lamp, 26 Dec, #12992). Where the end is another one it is asked anew.
#[tokio::test]
async fn a_talk_begun_over_an_answer_is_told_where_that_stands() {
    let words = "Once there was a ship. It sailed all night.";
    for (begun, heard, end, asks) in [
        (true, 18, (Went::Cut, 18), 2),
        (true, 0, (Went::Cut, 0), 2),
        (false, 0, (Went::Dropped, 0), 2),
        // It went on beside a line of somebody else's meanwhile.
        (true, 18, (Went::Cut, 26), 3),
        (true, 18, (Went::Did, 35), 3),
    ] {
        let turns = vec![
            Turn::says(&[words]),
            Turn::says(&["Yes."]),
            Turn::says(&["Yes."]),
        ];
        let (mind, model, room, stage, _) = in_a_room(Room::default(), None, turns);
        let answered = tokio::spawn({
            let (mind, story) = (mind.clone(), said_ago("h-1.2-3", "tell me a story", 2));
            async move { mind.hear_aloud(story).await }
        });
        while mind.on_its_way.lock().unwrap().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        *room.answering.lock().unwrap() = Some("h-1.2-3".to_owned());
        *room.silent.lock().unwrap() = Some(begun.then_some(heard));
        let next = said_ago("h-1.2-4", "is it long?", 1);
        mind.begin(next.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 2).await;
        let told = model.asked()[1].system.clone();
        assert_eq!(told.contains("Once there was a ship."), begun, "{told}");
        the_voice_ends(&stage, &room, words, "h-1.2-3", end).await;
        let voice = the_voice_ends(&stage, &room, "Yes.", "h-1.2-4", (Went::Did, 4));
        let (yes, ()) = tokio::time::timeout(Duration::from_secs(20), async {
            tokio::join!(mind.hear_aloud(next), voice)
        })
        .await
        .expect("it ends");
        assert!(yes.is_some());
        answered.await.unwrap();
        assert_eq!(model.asked().len(), asks, "{begun} {heard} {end:?}");
    }
}

/// They spoke to somebody else, and the answer went on to its end: that it stood still meanwhile leaves nothing behind.
#[tokio::test]
async fn an_answer_that_goes_on_is_told_to_nobody_as_cut() {
    let words = "Once there was a ship. It sailed all night.";
    for (begun, heard) in [(true, 18), (false, 0)] {
        let turns = vec![
            Turn::says(&[words]),
            Turn::says(&["Here you go."]),
            Turn::says(&["Three."]),
        ];
        let (mind, model, room, stage, _) = in_a_room(Room::default(), None, turns);
        let answered = tokio::spawn({
            let (mind, story) = (mind.clone(), said_ago("h-1.2-3", "tell me a story", 3));
            async move { mind.hear_aloud(story).await }
        });
        while mind.on_its_way.lock().unwrap().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        *room.answering.lock().unwrap() = Some("h-1.2-3".to_owned());
        *room.silent.lock().unwrap() = Some(begun.then_some(heard));
        let salt = said_ago("h-1.2-4", "can you pass me the salt?", 2);
        mind.begin(salt, &tokio::runtime::Handle::current());
        asked_times(&model, 2).await;
        mind.drop_begun("h-1.2-4", "not_called");
        the_voice_ends(&stage, &room, words, "h-1.2-3", (Went::Did, 35)).await;
        answered.await.unwrap();
        let time = said_ago("h-1.2-5", "what time is it?", 0);
        let voice = the_voice_ends(&stage, &room, "Three.", "h-1.2-5", (Went::Did, 6));
        tokio::join!(mind.hear_aloud(time), voice);
        let next = model.asked()[2].system.clone();
        assert!(!next.contains("cut short"), "{next}");
        assert!(!mind.held.nobody_heard("h-1.2-3"));
    }
}

/// A line over a story: its early talk is told where the story stopped, and is still the answer when
/// the yes comes later. A press before the yes, and the talk is asked anew, told nothing of it.
#[tokio::test]
async fn an_early_talk_told_where_a_story_stopped_is_the_answer_unless_a_stop_came() {
    for pressed in [false, true] {
        let turns = vec![
            Turn::says(&["Once upon a time. ", "Then a ship came."]),
            Turn::says(&["Then a ship came."]),
            Turn::says(&["Yes?"]),
        ];
        let (mind, model, room, _, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        hear(&mind, line("l-1", "tell me a story")).await;
        let over = Line {
            cut: Some(CutHeard {
                line: "l-1".into(),
                heard: 14,
                unheard: false,
            }),
            ..line("l-2", "go on")
        };
        mind.begin(over.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 2).await;
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        if pressed {
            room.judged.keep_stop(&pai_msgs::GateStop {
                id: "touch-1".into(),
                by: pai_msgs::StopBy::Touch,
                at_us: crate::clock::now_us(),
                said_us: None,
            });
        }
        hear(&mind, over).await;
        let asked = model.asked();
        let told = |at: usize| {
            let system: &str = &asked[at].system;
            system.contains("They did not yet hear: \"Then a ship came.\"")
        };
        assert!(told(1));
        assert_eq!(asked.len(), if pressed { 3 } else { 2 }, "{pressed}");
        assert!(!pressed || !told(2));
    }
}

/// As many lines answered as are kept: the next one's coming in pushes the oldest out, which is no
/// news, and its early talk is the answer. A line said meanwhile is news, however many are kept.
#[tokio::test]
async fn a_begun_talk_stays_when_only_the_oldest_line_fell_out() {
    for said_more in [false, true] {
        let turns = (0..LINES_KEPT + 2).map(|_| Turn::says(&["Yes."])).collect();
        let (mind, model, ..) = in_a_room(Room::default(), Some(Went::Did), turns);
        for n in 0..LINES_KEPT {
            hear(&mind, line(&format!("l-{n}"), &format!("line number {n}"))).await;
        }
        let keys = said_ago("h-1.2-3", "where are my keys?", 0);
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, LINES_KEPT + 1).await;
        assert!(model.asked()[LINES_KEPT].system.contains("line number 0"));
        if said_more {
            mind.lines.lock().unwrap().push_back(crate::LineKept {
                id: "h-1.2-2".to_owned(),
                words: "in the kitchen".to_owned(),
                by: Sayer::default(),
                care: false,
                at_us: crate::clock::now_us(),
            });
        }
        mind.hear_aloud(keys).await.expect("answered");
        let asks = LINES_KEPT + 1 + usize::from(said_more);
        assert_eq!(model.asked().len(), asks, "{said_more}");
    }
}

/// What the room did between a pause and the end of the line. Time, a look elsewhere and the lamp's own
/// moves are told to nobody as news, and what was begun is the answer. What the model was told and is
/// no longer so (the light went off, the timer rang, the work ended, somebody came in) is asked anew.
#[tokio::test]
async fn a_talk_begun_at_a_pause_is_not_the_answer_once_what_it_was_told_is_no_longer_so() {
    let now = crate::clock::now_us();
    let due = crate::clock::wall_ms().unwrap() + 250_000;
    let room = |ago_s: u64| {
        json!({"at_ms": (now - ago_s * 1_000_000) / 1_000, "people_in_view": 1,
            "here": {"someone": true, "since_us": now - 60_000_000},
            "people": [{"track": "f1", "ids": ["f1"], "known": false,
                "face": {"n": 1, "ids": ["f1"]}}],
            "self": {"posture": {"stand": "standing", "share": 100},
                "doing": [{"who": "pai-act", "what": "dance", "asked_by": "h-1.2-1",
                    "since_us": now - 9_000_000}],
                "light": {"on": true, "colour": "warm", "level": 3, "whose": "person",
                    "drawn": true, "since_us": now - 60_000_000},
                "timers": {"items": [{"id": 12, "kind": "timer", "text": "tea", "set_unix_ms": 0,
                    "due_unix_ms": due, "due_local": "2026-12-25T10:04"}], "more": 0},
                "tasks": [{"id": 41, "status": "started", "line_us": 0,
                    "goal": "sort the files"}]}})
    };
    type Change = fn(&mut Value);
    let cases: [(&str, &str, Change, usize); 14] = [
        ("nothing", "Where are my keys?", |_| (), 1),
        (
            "it rises",
            "Where are my keys?",
            |world| world["self"]["posture"] = json!({"stand": "rising", "share": 80}),
            1,
        ),
        (
            "they look away",
            "Where are my keys?",
            |world| world["people"][0]["facing"] = json!("away"),
            1,
        ),
        (
            "the light goes off",
            "Is your light on?",
            |world| world["self"]["light"]["on"] = json!(false),
            2,
        ),
        (
            "the light is another colour",
            "What colour is your light?",
            |world| world["self"]["light"]["colour"] = json!("red"),
            2,
        ),
        (
            "the timer rang",
            "How long is left on my tea?",
            |world| world["self"]["timers"]["items"] = json!([]),
            2,
        ),
        (
            "a timer was set",
            "Is there a timer?",
            |world| {
                let timers = world["self"]["timers"]["items"].as_array_mut();
                let timers = timers.expect("timers");
                let mut eggs = timers[0].clone();
                (eggs["id"], eggs["text"]) = (json!(13), json!("eggs"));
                timers.push(eggs);
            },
            2,
        ),
        (
            "the work ended",
            "Is it done?",
            |world| world["self"]["tasks"][0]["status"] = json!("done"),
            2,
        ),
        (
            "somebody came in",
            "Can anyone hear us?",
            |world| {
                world["people_in_view"] = json!(2);
                let people = world["people"].as_array_mut().expect("people");
                people.push(json!({"track": "f2", "ids": ["f2"], "known": false,
                    "face": {"n": 2, "ids": ["f2"]}}));
            },
            2,
        ),
        (
            "the dance ended",
            "Are you still dancing?",
            |world| world["self"]["doing"] = json!([]),
            2,
        ),
        (
            "it folded up",
            "Are you standing?",
            |world| world["self"]["posture"] = json!({"stand": "folded", "share": 0}),
            2,
        ),
        (
            "a hand pushes it",
            "Is anybody touching you?",
            |world| {
                world["self"]["hand"] =
                    json!({"pushed": true, "since_us": world["at_ms"].as_u64().unwrap() * 1_000})
            },
            2,
        ),
        (
            "a hand comes to its head",
            "Do you feel my hand?",
            |world| world["signals"]["head"] = json!({"hand": true, "since_us": 1}),
            2,
        ),
        (
            "a private room",
            "Can you see me?",
            |world| world["privacy"] = json!("closed"),
            2,
        ),
    ];
    let mut wrong = Vec::new();
    for (what, words, change, asks) in cases {
        let turns = vec![Turn::says(&["Old."]), Turn::says(&["New."])];
        let lamp = Room {
            time: Some("It is 10:00.".into()),
            ..Room::default()
        };
        let (mind, model, senses, stage, _) = in_a_room(lamp, Some(Went::Did), turns);
        *senses.world.lock().unwrap() = Some(room(4));
        let mut line = said_ago("h-1.2-3", words, 4);
        line.face = Some("f1".into());
        mind.begin(line.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        // Told of all that changes here: else nothing about it could go wrong.
        let told = model.asked()[0].system.clone();
        for fact in [
            "warm at level 3 of 5",
            "\"tea\"",
            "(number 41)",
            "dance (pai-act",
        ] {
            assert!(told.contains(fact), "{fact}: {told}");
        }
        let mut over = room(0);
        change(&mut over);
        *senses.world.lock().unwrap() = Some(over);
        mind.hear_aloud(line).await.expect("answered");
        let (asked, said) = (model.asked().len(), stage.said.lock().unwrap()[0].1.clone());
        if asked != asks {
            wrong.push(format!(
                "{what}: asked {asked} times, not {asks}, and said {said}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// An answer begun at a pause that came to nothing (the service failed, or wrote nothing) ends as it
/// does when nothing was begun: the early ask hides no failure and adds none.
#[tokio::test]
async fn a_talk_begun_that_came_to_nothing_ends_as_one_not_begun() {
    for first in [
        Turn::says(&[]).ending(crate::model::End::Failed),
        Turn::says(&[]),
    ] {
        let mut ended = Vec::new();
        for early in [false, true] {
            let turns = vec![first.clone(), Turn::says(&["On the shelf."])];
            let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
            let keys = said_ago("h-1.2-3", "where are my keys?", 1);
            if early {
                mind.begin(keys.clone(), &tokio::runtime::Handle::current());
                asked_times(&model, 1).await;
            }
            let heard = mind.hear_aloud(keys).await.expect("taken");
            let said = stage.said.lock().unwrap().len();
            ended.push((heard.ended, heard.decision.said, model.asked().len(), said));
        }
        assert_eq!(ended[0], ended[1]);
    }
}

/// Two pauses in one line: only the talk begun at the second is its answer, and it is said once.
#[tokio::test]
async fn of_two_talks_begun_in_one_line_only_the_newer_is_said() {
    let turns = vec![Turn::says(&["It is on."]), Turn::says(&["It is off."])];
    let (mind, model, _, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
    let half = said_ago("h-1.2-3", "turn it on", 3);
    mind.begin(half.clone(), &tokio::runtime::Handle::current());
    asked_times(&model, 1).await;
    let whole = Line {
        words: "turn it on, no, off".into(),
        ..half
    };
    mind.begin(whole.clone(), &tokio::runtime::Handle::current());
    asked_times(&model, 2).await;
    mind.hear_aloud(whole).await.expect("answered");
    assert_eq!(model.asked().len(), 2);
    let said = stage.said.lock().unwrap();
    let words: Vec<&str> = said.iter().map(|said| said.1.as_str()).collect();
    assert_eq!(words, ["It is off. "]);
}

/// What the begun talk was told is no longer so: a forget, or the line itself is told another way.
/// It is asked anew, and nothing of the first is said.
#[tokio::test]
async fn a_begun_talk_the_room_has_left_behind_is_asked_anew() {
    for forget in [true, false] {
        let turns = vec![Turn::says(&["Old."]), Turn::says(&["New."])];
        let (mind, model, room, stage, _) = in_a_room(Room::default(), Some(Went::Did), turns);
        let mut keys = said_ago("h-1.2-3", "where are my keys?", 0);
        mind.begin(keys.clone(), &tokio::runtime::Handle::current());
        asked_times(&model, 1).await;
        if forget {
            let now_us = crate::clock::now_us();
            room.forgot_us.store(now_us, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(5)).await;
        } else {
            keys.early = true;
        }
        mind.hear_aloud(keys).await.expect("answered");
        assert_eq!(model.asked().len(), 2, "{forget}");
        assert_eq!(stage.said.lock().unwrap()[0].1, "New. ", "{forget}");
    }
}

const ANA: &str = "p-0123456789abcdef";

/// A lamp that remembers: its pages, what it finds, and what it was asked to find.
#[derive(Default)]
struct Remembers {
    owner: bool,
    /// Whom its pages were read for.
    of: Mutex<Vec<Option<String>>>,
    asked: Mutex<Vec<crate::remembered::Asked>>,
    /// Everybody is out of view once the model has been asked.
    left: Arc<std::sync::atomic::AtomicBool>,
    /// The talk with the lamp is over.
    over: std::sync::atomic::AtomicBool,
    /// Something is forgotten once the model has been asked.
    forgets: bool,
    /// The lamp's own last lines.
    own: Mutex<Vec<Own>>,
    /// What it brought up by itself, and what was heard right after.
    remarks: Mutex<Vec<Own>>,
    /// Nobody is known to have set the lamp up.
    nobodys: std::sync::atomic::AtomicBool,
    /// When what the person asked of it ends.
    ends: Mutex<Option<u64>>,
    /// After so many reads what the person asked is gone from the list.
    gone_after: Mutex<Option<usize>>,
    /// The work there is, as `tasks/progress` and the view tell it.
    works: Mutex<Option<pai_msgs::TasksProgress>>,
}

impl Senses for Remembers {
    fn own_lines(&self) -> Vec<Own> {
        self.own.lock().unwrap().clone()
    }
    fn own_remarks(&self, _visit_us: u64) -> Vec<Own> {
        self.remarks.lock().unwrap().clone()
    }
    fn forgot_us(&self) -> u64 {
        u64::from(self.forgets && self.left.load(Ordering::SeqCst))
    }
    fn world(&self) -> Option<Value> {
        let mut world = standing();
        world["conversation_open"] = (!self.over.load(Ordering::SeqCst)).into();
        if self.left.load(Ordering::SeqCst) {
            world["people"] = json!([]);
            return Some(world);
        }
        world["people"] =
            json!([{"track": "7", "person": ANA, "face": {"n": 1, "ids": ["7"]}}, {"track": "8"}]);
        if let Some(works) = &*self.works.lock().unwrap() {
            world["self"]["tasks"] = json!(works.tasks);
        }
        Some(world)
    }
    fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
        unreachable!("asked for whom it is")
    }
    fn find(
        &self,
        asked: &crate::remembered::Asked,
        _: &dyn Fn(crate::remembered::Found),
    ) -> crate::remembered::Found {
        self.asked.lock().unwrap().push(asked.clone());
        crate::remembered::Found {
            lines: vec!["kept (number 4): her sister is Eva".into()],
            kept: vec![(4, "her sister is Eva".into())],
            not_told: 0,
        }
    }
    fn remembered(&self, person: Option<&str>) -> crate::remembered::Remembered {
        // Memory counts each one's from 1, so both have the same number.
        let asked = |text: &str| {
            vec![pai_msgs::memory_asked::Asked {
                id: 1,
                text: text.into(),
                until_unix_ms: None,
                secret: text == pai_msgs::memory_asked::TO_ITSELF,
            }]
        };
        self.of.lock().unwrap().push(person.map(str::to_owned));
        let (after, reads) = (
            *self.gone_after.lock().unwrap(),
            self.of.lock().unwrap().len(),
        );
        let gone = after.is_some_and(|after| reads > after);
        crate::remembered::Remembered {
            person: person.map(|_| pai_msgs::memory_told::MemoryOfPerson {
                name: Some("Ana".into()),
                owner: self.owner,
                may_have_set_up: self.nobodys.load(Ordering::SeqCst),
                asked: asked("Speak only when asked.")
                    .into_iter()
                    .filter(|_| !gone)
                    .map(|one| pai_msgs::memory_asked::Asked {
                        until_unix_ms: *self.ends.lock().unwrap(),
                        ..one
                    })
                    .collect(),
                ..Default::default()
            }),
            today: Some(pai_msgs::memory_told::MemoryToday {
                text: "- 08:00 good morning".into(),
                asked: asked(pai_msgs::memory_asked::TO_ITSELF),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
}

fn remembering(
    turns: Vec<Turn>,
    stage: Stage,
) -> (Arc<Mind>, Arc<Scripted>, Arc<Remembers>, Arc<Stage>) {
    let (model, senses, stage) = (
        Scripted::new(turns),
        Arc::new(Remembers::default()),
        Arc::new(stage),
    );
    let kept = Arc::new(Kept::default());
    let mind = Mind::new(model.clone(), senses.clone(), kept, stage.clone());
    (mind, model, senses, stage)
}

fn from(face: &str, words: &str) -> Line {
    Line {
        face: Some(face.into()),
        ..line("l-1", words)
    }
}

/// The speaker of a kept thing is still unknown when the next question
/// comes from a known person or from the same face with no memory ID.
#[tokio::test]
async fn an_unidentified_speakers_fact_stays_unattributed_on_recall() {
    let words = "I take my coffee black.";
    let (mind, _, _, stage) = remembering(
        vec![
            Turn::says(&[]).calling("remember", json!({"text":words, "speaker":ANA})),
            Turn::says(&["Okay."]),
        ],
        Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok":true, "id":4}))),
    );
    hear(&mind, from("8", "Remember I take my coffee black.")).await;
    let asks = stage.asked();
    assert_eq!(asks.len(), 1);
    let saved = &asks[0].2;
    assert_eq!(saved["op"], "remember");
    assert_eq!(saved["text"], words);
    assert!(saved.get("speaker").is_none());

    let reply = json!({"entries":[{"kind":"kept","id":4,"text":saved["text"]}]});
    for known in [true, false] {
        let mut world = standing();
        let mut person = json!({"track":"f","face":{"n":1,"ids":["f"]}});
        if known {
            person["person"] = json!(ANA);
        }
        world["people"] = json!([person]);
        let senses = Given {
            world: Some(world),
            recalled: bus_door::found(&reply, None, bus_door::Recalling::ForTheLine).lines,
            recall_wait: Duration::ZERO,
        };
        let model = Scripted::new(vec![Turn::says(&["Let me think."])]);
        let mind = Mind::new(
            model.clone(),
            Arc::new(senses),
            Arc::new(Kept::default()),
            Stage::none(),
        );
        hear(&mind, from("f", "How do I take my coffee?")).await;
        let prompt = &model.asked()[0].system;
        assert!(
            prompt
                .contains("kept (number 4), from an unidentified speaker: I take my coffee black.")
        );
        assert!(!prompt.contains("from the person here now: I take my coffee black."));
    }
}

/// Who speaks is asked of memory by the face that said the line, and what the lamp wrote down
/// stands before anything that moves: the model keeps the start of what it read. Said by a face
/// memory doesn't know, or by nobody seen, the page of nobody is read.
#[tokio::test]
async fn what_it_remembers_stands_first_and_is_of_whoever_speaks() {
    for (face, whose) in [("7", Some(ANA)), ("8", None), ("9", None)] {
        let (mind, model, senses, stage) =
            remembering(vec![Turn::says(&["Eva."])], Stage::default());
        hear(&mind, from(face, "who is my sister?")).await;
        assert_eq!(senses.of.lock().unwrap()[..], [whose.map(str::to_owned)]);
        let asked = senses.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].person.as_deref(), whose);
        let told = model.asked()[0].messages[0]["content"]
            .as_str()
            .unwrap()
            .to_owned();
        let at = |words: &str| {
            told.find(words)
                .unwrap_or_else(|| panic!("{words}: {told}"))
        };
        assert!(at("08:00 good morning") < at("The moment, from the lamp's own senses"));
        assert!(at("The moment, from the lamp's own senses") < at("her sister is Eva"));
        assert_eq!(told.contains("with you now, from before"), whose.is_some());
        // Kept as who said it, when the lamp knows; never as theirs alone.
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while stage.journalled.lock().unwrap().is_empty() {
            assert!(std::time::Instant::now() < until, "never journalled");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let kept = stage.journalled.lock().unwrap()[0].clone();
        assert_eq!(kept["speaker"].as_str(), whose);
        assert!(kept.get("person").is_none());
    }
}

/// They say something and walk off while the lamp answers: what they said, what it thinks back to
/// and what it puts right are theirs all the same (Reviewer 4 on `01a1938c73`).
#[tokio::test]
async fn who_said_it_stays_who_said_it_when_they_leave_during_the_answer() {
    /// The model, asked as they walk out.
    struct WalksOut(Arc<Scripted>, Arc<std::sync::atomic::AtomicBool>);
    impl crate::model::Model for WalksOut {
        fn ask(&self, ask: crate::model::Ask) -> mpsc::Receiver<crate::model::Piece> {
            self.1.store(true, Ordering::SeqCst);
            self.0.ask(ask)
        }
    }
    for forgets in [false, true] {
        let model = Scripted::new(vec![
            Turn::says(&[])
                .calling(crate::remembered::RECALL, json!({"words": "sister"}))
                .calling(
                    crate::remembered::CORRECT,
                    json!({"text": "Her sister is Hannah.", "number": 4}),
                ),
            Turn::says(&["Hannah, then."]),
        ]);
        let senses = Arc::new(Remembers {
            forgets,
            ..Default::default()
        });
        let stage = Arc::new(Stage::default().answering(
            acts::MEMORY_REMEMBER,
            Ok(json!({"ok": true, "id": 9, "replaced": 4})),
        ));
        let mind = Mind::new(
            Arc::new(WalksOut(model, senses.left.clone())),
            senses.clone(),
            Arc::new(Kept::default()),
            stage.clone(),
        );
        hear(&mind, from("7", "no, my sister is Hannah")).await;
        assert_eq!(senses.world().unwrap()["people"], json!([]), "they left");
        let asked = senses.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 2);
        // Forgotten meanwhile, they are nobody memory knows.
        let then = (!forgets).then_some(ANA);
        assert_eq!(asked[0].person.as_deref(), Some(ANA));
        assert_eq!(asked[1].person.as_deref(), then);
        assert_eq!(stage.asked()[0].2["speaker"].as_str(), then);
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while stage.journalled.lock().unwrap().is_empty() {
            assert!(std::time::Instant::now() < until, "never journalled");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let kept = stage.journalled.lock().unwrap()[0].clone();
        assert_eq!(kept["speaker"].as_str(), then);
    }
}

/// Words in need, and nobody heard any of the answer: they are answered with the next line, and that is a care turn
/// too. Not when somebody known to be another says it: they are told nothing of it.
#[tokio::test]
async fn what_waits_in_need_makes_the_next_answer_a_care_turn() {
    let ben = "p-fedcba9876543210";
    for (first, care, then) in [(ANA, true, true), (ANA, false, false), (ben, true, false)] {
        let (mind, _, _, _) = remembering(Vec::new(), Stage::default());
        let by = Sayer {
            person: Some(first.to_owned()),
            ..Sayer::default()
        };
        let whose = held::Whose { by, care };
        mind.held.answering("l-0", whose, "I can't go on.", &[], 1);
        let next = |unheard: bool| Line {
            cut: Some(CutHeard {
                line: "l-0".into(),
                heard: 0,
                unheard,
            }),
            ..from("7", "Hello?")
        };
        assert_eq!(mind.open_in_care(&next(true)), then, "{first} {care}");
        assert!(!mind.open_in_care(&next(false)), "they heard its answer");
    }
}

/// Asked for what it wasn't told, it thinks back by its own words and the days, of whoever asked,
/// and words what came.
#[tokio::test]
async fn it_thinks_back_and_answers_from_what_came() {
    let args = json!({"words": "sister", "from": "2026-12-20", "to": "2026-12-24"});
    let (mind, model, senses, _) = remembering(
        vec![
            Turn::says(&[]).calling(crate::remembered::RECALL, args),
            Turn::says(&["Eva."]),
        ],
        Stage::default(),
    );
    let (decision, out) = hear(&mind, from("7", "who did I talk about?")).await;
    assert_eq!(out.concat(), "Eva. ");
    assert!(decision.acts.is_empty(), "a read is no act");
    let asked = senses.asked.lock().unwrap()[1].clone();
    assert_eq!(
        (asked.words.as_str(), asked.person.as_deref()),
        ("sister", Some(ANA))
    );
    let days = asked.days.unwrap();
    assert_eq!(days, ("2026-12-20".into(), "2026-12-24".into()));
    let told = model.asked()[1].messages.last().unwrap()["content"].clone();
    assert!(told.as_str().unwrap().contains("her sister is Eva"));
}

/// "No, she is called Hannah": what is right takes the place of what was kept, by the number the
/// lamp was told, and as who said it. The model's own word for either counts for nothing. What
/// memory keeps no such thing of is kept plainly, so what is right is never lost.
#[tokio::test]
async fn a_correction_takes_the_old_ones_place() {
    let args = json!({"text": "Her sister is Hannah.", "number": 4,
        "speaker": "p-fedcba9876543210", "shown": [1, 2]});
    for (reply, asks) in [
        (Ok(json!({"ok": true, "id": 9, "replaced": 4})), 1),
        // As memory's service refuses: by its code alone.
        (Err("refused".to_owned()), 2),
    ] {
        let stage = Stage::default().answering(acts::MEMORY_REMEMBER, reply);
        let (mind, model, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(crate::remembered::CORRECT, args.clone()),
                Turn::says(&["Hannah, then."]),
            ],
            stage,
        );
        hear(&mind, from("7", "no, my sister is Hannah")).await;
        let asked = stage.asked();
        assert_eq!(asked.len(), asks, "{asked:?}");
        let first = &asked[0].2;
        assert_eq!(first["op"], "remember");
        assert_eq!(first["text"], "Her sister is Hannah.");
        assert_eq!(
            (&first["replaces"], &first["shown"], &first["speaker"]),
            (&json!(4), &json!([4]), &json!(ANA))
        );
        // It is told in words what it put aside, as the number doesn't show whose it was.
        if asks == 1 {
            let told = model.asked()[1].messages.last().unwrap()["content"].clone();
            let told: Value = serde_json::from_str(told.as_str().unwrap()).unwrap();
            assert_eq!(told["was"], "her sister is Eva", "{told}");
            assert_eq!(told["now"], "Her sister is Hannah.", "{told}");
        }
        if let Some(plainly) = asked.get(1) {
            assert_ne!(plainly.1, asked[0].1, "an ask of its own");
            assert!(plainly.2.get("replaces").is_none());
            assert_eq!(plainly.2["text"], "Her sister is Hannah.");
        }
    }
}

/// What memory can't hold whole is kept nowhere, and the model hears why, so it can say it shorter: a
/// correction isn't asked again as a plain keep either.
#[tokio::test]
async fn what_is_too_long_to_keep_is_told_to_the_model() {
    let long = "ờ".repeat(130);
    for (name, args) in [
        ("remember", json!({"text": long})),
        (
            crate::remembered::CORRECT,
            json!({"text": long, "number": 4}),
        ),
    ] {
        let stage = Stage::default().answering(acts::MEMORY_REMEMBER, Err("too_long".to_owned()));
        let (mind, model, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(name, args),
                Turn::says(&["In short?"]),
            ],
            stage,
        );
        hear(&mind, from("7", "remember all of this")).await;
        assert_eq!(stage.asked().len(), 1, "{name}");
        let told = model.asked()[1].messages.last().unwrap()["content"].clone();
        let told: Value = serde_json::from_str(told.as_str().unwrap()).unwrap();
        assert_eq!(
            (&told["ok"], &told["why"]),
            (&json!(false), &json!("too_long"))
        );
        // In characters of these very words: it can't count bytes.
        assert_eq!(
            (&told["most_characters"], &told["yours_has"]),
            (&json!(100), &json!(130))
        );
    }
}

/// "Read me the whole list": the view has the beginning of what came of their work, and the model
/// reads the rest, for whoever asked for the work. Nobody else's answer has the way to it, nor has
/// anybody's while nothing is cut.
#[tokio::test]
async fn all_that_came_of_their_work_is_read_when_they_ask() {
    use crate::work::READ;
    let all = format!("{}And the last: bus 86.", "A train to Hue. ".repeat(60));
    for (face, long, theirs) in [("7", true, true), ("7", false, false), ("8", true, false)] {
        let short: String = all.chars().take(299).chain(['…']).collect();
        let note = if long { short.as_str() } else { "One train." };
        let works: pai_msgs::TasksProgress = serde_json::from_value(json!({
            "store_id": "0a1b2c3d".repeat(4), "tasks": [{"id": 12, "status": "done", "line_us": 5,
                "person": ANA, "goal": "trains to Hue", "note": note}]}))
        .unwrap();
        works.check().unwrap();
        let mut turns = vec![Turn::says(&["All of them, then."])];
        if theirs {
            turns.insert(0, Turn::says(&[]).calling(READ, json!({"number": 12})));
        }
        let whole = json!({"ok": true, "id": 12, "goal": "trains to Hue", "note": all});
        let stage = Stage::default().answering(acts::WORK_READ, Ok(whole));
        let (mind, model, senses, stage) = remembering(turns, stage);
        *senses.works.lock().unwrap() = Some(works.clone());
        let known = mind.clone();
        tokio::task::spawn_blocking(move || known.work(&works))
            .await
            .unwrap();
        hear(&mind, from(face, "read me the whole list")).await;
        let asked = model.asked();
        assert_eq!(
            asked[0].tools.iter().any(|tool| tool == READ),
            theirs,
            "{face}"
        );
        assert_eq!(
            asked[0].messages[0]["content"].to_string().contains(READ),
            theirs
        );
        assert_eq!(stage.asked().len(), usize::from(theirs));
        if theirs {
            let body = json!({"store_id": "0a1b2c3d".repeat(4), "id": 12});
            assert_eq!(
                (stage.asked()[0].0, &stage.asked()[0].2),
                ("tasks/read", &body)
            );
            let told = asked[1].messages.last().unwrap()["content"].to_string();
            assert!(told.contains("bus 86"), "{told}");
        }
    }
}

/// "Don't talk to me unless I ask you" (the lamp of 25 Dec, 23:24): kept as theirs, for from then
/// on. The line then has its answer, also when the lamp says nothing: no other talk answers it.
#[tokio::test]
async fn what_they_ask_from_now_on_is_kept_as_theirs() {
    let args =
        json!({"text": "Speak to them only when\nthey ask.", "speaker": "p-fedcba9876543210"});
    for (words, says) in [("Okay, only when you ask.", true), ("[quiet]", false)] {
        let stage =
            Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9})));
        let (mind, _, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(acts::FROM_NOW_ON, args.clone()),
                Turn::says(&[words]),
            ],
            stage,
        );
        let (decision, _) = hear(&mind, from("7", "don't talk to me unless I ask you")).await;
        let asked = stage.asked();
        assert_eq!(asked.len(), 1, "{asked:?}");
        let keep: pai_msgs::memory_asked::Keep =
            serde_json::from_value(asked[0].2.clone()).unwrap();
        assert_eq!(keep.check(), Ok(()));
        assert_eq!(keep.text, "Speak to them only when they ask.");
        assert_eq!(keep.person.as_deref(), Some(ANA));
        assert_eq!(decision.said, says);
        assert_eq!(decision.quiet.as_deref(), (!says).then_some(quiet::ACTED));
    }
}

/// A wish that memory would hold without its end is not kept, and the model is told why: without its
/// end it can say the opposite.
#[tokio::test]
async fn a_wish_that_memory_cannot_hold_whole_is_not_kept() {
    let text = "Đừng bật nhạc khi có khách, ".repeat(10) + "trừ khi tôi nhờ.";
    let mut holds = Vec::new();
    // An end still stands beside the words and leaves them less room.
    let (zone, now) = crate::time::zone_now().unwrap();
    let (y, m, d) = pai_local_time::civil(zone.day(now + 86_400_000));
    let tomorrow = format!("{y}-{m:02}-{d:02}T12:30");
    for beside in [json!({}), json!({"until": tomorrow})] {
        let mut args = beside.clone();
        args["text"] = json!(text);
        let (mind, model, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(acts::FROM_NOW_ON, args),
                Turn::says(&["Say it shorter?"]),
            ],
            Stage::default(),
        );
        hear(&mind, from("7", "no music when there are guests")).await;
        assert!(stage.asked().is_empty());
        let told = model.asked()[1].messages.last().unwrap()["content"].clone();
        let told: Value = serde_json::from_str(told.as_str().unwrap()).unwrap();
        assert_eq!(told["why"], "too_long", "{told}");
        assert_eq!(told["yours_has"], json!(text.chars().count()));
        holds.push(told["most_characters"].as_u64().unwrap() as usize);
        // What it was told fits, does.
        let mut args = beside;
        args["text"] = json!(
            text.chars()
                .take(*holds.last().unwrap())
                .collect::<String>()
        );
        let (mind, _, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(acts::FROM_NOW_ON, args),
                Turn::says(&["Okay."]),
            ],
            Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9}))),
        );
        hear(&mind, from("7", "no music when there are guests")).await;
        assert_eq!(stage.asked().len(), 1);
    }
    assert!(holds[1] < holds[0], "{holds:?}");
}

/// Memory is told which wish is between the two of them, by the talk's own word for it. One that takes
/// a secret's place is a secret too, whatever the talk says of it: number 2 on its list is one.
#[tokio::test]
async fn a_secret_is_kept_as_one() {
    for (between_us, number, kept) in [
        (json!(true), json!(null), true),
        (json!(false), json!(null), false),
        (json!(null), json!(null), false),
        (json!(null), json!(1), false),
        (json!(null), json!(2), true),
        (json!(false), json!(2), true),
        (json!(null), json!(3), false),
    ] {
        let args =
            json!({"text": "Leave out the party.", "between_us": between_us, "number": number});
        let (mind, _, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(acts::FROM_NOW_ON, args),
                Turn::says(&["Okay."]),
            ],
            Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9}))),
        );
        let (decision, _) = hear(&mind, from("7", "the party is a surprise, tell nobody")).await;
        assert_eq!(decision.withheld, kept.then_some(Withheld::BetweenUs));
        let keep: pai_msgs::memory_asked::Keep =
            serde_json::from_value(stage.asked()[0].2.clone()).unwrap();
        assert_eq!(keep.check(), Ok(()));
        assert_eq!(keep.secret, kept);
    }
}

/// What changes of a wish is that wish, in the old one's place, and a secret still: the talk says so of a
/// correction by the number on their own list. Without that number it is kept as any fact, with no mark.
#[tokio::test]
async fn a_secret_that_is_corrected_stays_one() {
    let words = "The party is on Saturday, tell nobody.";
    for (asked_number, op, secret) in [(json!(2), "asked", true), (json!(null), "remember", false)]
    {
        let args = json!({"text": words, "asked_number": asked_number});
        let (mind, _, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(crate::remembered::CORRECT, args),
                Turn::says(&["Okay."]),
            ],
            Stage::default()
                .answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9})))
                .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true}))),
        );
        let (decision, _) = hear(&mind, from("7", "it's on Saturday, not Friday")).await;
        assert_eq!(decision.withheld, secret.then_some(Withheld::BetweenUs));
        let asked = stage.asked();
        assert_eq!(
            (&asked[0].2["op"], &asked[0].2["text"]),
            (&json!(op), &json!(words))
        );
        assert_eq!(asked[0].2["secret"] == true, secret);
        // The old one goes with the same ask.
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].2["takes"].is_object(), secret);
    }
}

/// "For an hour" is kept with when that is, by the lamp's clock. A time that is past or is none is
/// not kept as one for good, and the model is told why.
#[tokio::test]
async fn one_for_a_time_is_kept_with_its_end() {
    let (zone, now) = crate::time::zone_now().unwrap();
    let day = |ms: u64| {
        let (year, month, day) = pai_local_time::civil(zone.day(ms));
        format!("{year}-{month:02}-{day:02}T12:30")
    };
    let tomorrow = day(now + 86_400_000);
    for (until, kept) in [
        (json!(tomorrow), true),
        (json!(day(now - 86_400_000)), false),
        (json!("in an hour"), false),
    ] {
        let args = json!({"text": "Say nothing to them for a day.", "until": until});
        let (mind, model, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(acts::FROM_NOW_ON, args),
                Turn::says(&["Okay."]),
            ],
            Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9}))),
        );
        hear(
            &mind,
            from("7", "don't talk to me until tomorrow at half past twelve"),
        )
        .await;
        let ends = stage.asked().first().map(|asked| {
            let keep: pai_msgs::memory_asked::Keep =
                serde_json::from_value(asked.2.clone()).unwrap();
            assert_eq!(keep.check(), Ok(()));
            let its = format!("Say nothing to them for a day. (until {tomorrow})");
            assert_eq!(keep.text, its);
            keep.until_unix_ms.unwrap()
        });
        assert_eq!(ends.is_some(), kept, "{until}");
        if let Some(ends) = ends {
            assert_eq!(
                (day(ends), zone.minute_of_day(ends)),
                (tomorrow.clone(), 750)
            );
        } else {
            let told = model.asked()[1].messages.last().unwrap()["content"].clone();
            assert!(told.as_str().unwrap().contains("until_is_"), "{told}");
        }
    }
}

/// One with an end that is corrected keeps an end: with none named the talk is told so, with when the old
/// one ends, and nothing is kept or taken back. Said anew with from_now_on it may hold for good.
#[tokio::test]
async fn a_wish_with_an_end_is_not_corrected_into_one_for_good() {
    let (zone, now) = crate::time::zone_now().unwrap();
    let ends = now + 86_400_000;
    let nine = crate::time::local_of(&zone, ends + 3_600_000);
    let words = "Say nothing to them.";
    for (name, args, old, kept) in [
        (
            crate::remembered::CORRECT,
            json!({"text": words, "asked_number": 1, "until": nine}),
            Some(ends),
            true,
        ),
        (
            crate::remembered::CORRECT,
            json!({"text": words, "asked_number": 1}),
            Some(ends),
            false,
        ),
        // A model's own word for it counts for nothing.
        (
            crate::remembered::CORRECT,
            json!({"text": words, "asked_number": 1, "old_ends_unix_ms": 7}),
            None,
            true,
        ),
        (
            acts::FROM_NOW_ON,
            json!({"text": words, "number": 1}),
            Some(ends),
            true,
        ),
    ] {
        let (mind, model, senses, stage) = remembering(
            vec![
                Turn::says(&[]).calling(name, args.clone()),
                Turn::says(&["Okay."]),
            ],
            Stage::default()
                .answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9})))
                .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true}))),
        );
        *senses.ends.lock().unwrap() = old;
        hear(&mind, from("7", "make it nine")).await;
        let asked = stage.asked();
        assert_eq!(asked.len(), usize::from(kept), "{args}");
        let told = model.asked()[1].messages.last().unwrap()["content"].clone();
        let told = told.as_str().unwrap();
        assert_eq!(told.contains("until_is_missing"), !kept, "{told}");
        assert!(
            kept || told.contains(&crate::time::local_of(&zone, ends)),
            "{told}"
        );
        if args["until"] == nine {
            assert!(asked[0].2["until_unix_ms"].as_u64() > Some(ends), "{args}");
        }
    }
}

/// Memory didn't keep it: the line isn't answered by saying nothing.
#[tokio::test]
async fn a_wish_that_was_not_kept_is_no_answer() {
    let (mind, model, _, _) = remembering(
        vec![
            Turn::says(&[]).calling(acts::FROM_NOW_ON, json!({"text": "Speak only when asked."})),
            Turn::says(&["[quiet]"]),
        ],
        Stage::default().answering(acts::MEMORY_REMEMBER, Err("no_answer".into())),
    );
    let (decision, _) = hear(&mind, from("7", "don't talk to me unless I ask you")).await;
    assert_eq!(decision.quiet.as_deref(), Some(quiet::MODEL_EMPTY));
    let told = model.asked()[1].messages.last().unwrap()["content"].clone();
    assert!(told.as_str().unwrap().contains(r#""ok":false"#), "{told}");
}

/// "You can talk to me again": the one they mean, theirs or the room's, though memory has both under
/// the same number. Whose it is comes from what was told, never from the model; one that isn't on
/// the list is asked of nobody.
#[tokio::test]
async fn what_they_asked_is_taken_back_as_whose_it_is() {
    use pai_msgs::memory_asked::TakeBack;
    for (number, back) in [
        (json!(1), Some(TakeBack::of(Some(ANA), 1))),
        (json!(2), Some(TakeBack::of(None, 1))),
        (json!(0), None),
        (json!(3), None),
        (json!(TakeBack::of(Some("p-fedcba9876543210"), 1)), None),
    ] {
        let reply = Ok(json!({"ok": true, "removed": 1}));
        let (mind, model, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(
                    acts::NOT_ANY_MORE,
                    json!({"number": number, "takes": TakeBack::of(Some("p-fedcba9876543210"), 1)}),
                ),
                Turn::says(&["Gladly!"]),
            ],
            Stage::default().answering(acts::MEMORY_FORGET, reply),
        );
        hear(&mind, from("7", "you can talk to me again")).await;
        let asked: Vec<Value> = stage.asked().into_iter().map(|asked| asked.2).collect();
        assert_eq!(
            asked,
            back.iter().map(|back| json!(back)).collect::<Vec<_>>()
        );
        let told = model.asked()[1].messages.last().unwrap()["content"].clone();
        let named = !told.as_str().unwrap().contains("nothing_named");
        assert_eq!(named, back.is_some(), "{told}");
    }
}

/// Memory is told who asked a forget when the lamp knows, so that only what they said is kept from the
/// night (contract 0.278): by the face that said the line, never by the model's word.
#[tokio::test]
async fn a_forget_says_who_asked_it() {
    for (asks, who) in [
        (from("7", "forget about the party"), Some(ANA)),
        (line("l-1", "forget about the party"), None),
    ] {
        let args = json!({"words": ["party"], "speaker": "p-fedcba9876543210"});
        let (mind, _, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(acts::FORGET, args),
                Turn::says(&["Done."]),
            ],
            Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1}))),
        );
        hear(&mind, asks).await;
        let mut ask = json!({"op": "forget_about", "about": [["party"]]});
        if let Some(who) = who {
            ask[acts::SPEAKER] = who.into();
        }
        let asked: Vec<Value> = stage.asked().into_iter().map(|asked| asked.2).collect();
        assert_eq!(asked, [ask]);
    }
}

/// "From now on call me Doctor": memory is told in one ask what to keep and whose place it takes, as
/// whose that is, so neither can be done without the other. A number that isn't on the list takes
/// nobody's place, and the model is told that the old one holds.
#[tokio::test]
async fn a_wish_that_changes_one_takes_its_place() {
    use pai_msgs::memory_asked::TakeBack;
    let kept = || Ok(json!({"ok": true, "id": 9}));
    for (number, keeps, takes, still) in [
        (json!(1), kept(), Some(TakeBack::of(Some(ANA), 1)), false),
        (json!(2), kept(), Some(TakeBack::of(None, 1)), false),
        (json!(3), kept(), None, true),
        (Value::Null, kept(), None, false),
        (
            json!(1),
            Err("no_answer".to_owned()),
            Some(TakeBack::of(Some(ANA), 1)),
            false,
        ),
    ] {
        let failed = keeps.is_err();
        let (mind, model, _, stage) = remembering(
            vec![
                Turn::says(&[]).calling(
                    acts::FROM_NOW_ON,
                    json!({"text": "Call them Doctor.", "number": number}),
                ),
                Turn::says(&["Yes, Doctor!"]),
            ],
            Stage::default().answering(acts::MEMORY_REMEMBER, keeps),
        );
        hear(&mind, from("7", "from now on call me Doctor")).await;
        let asked: Vec<Value> = stage.asked().into_iter().map(|asked| asked.2).collect();
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0]["text"], "Call them Doctor.");
        assert!(asked[0].get("number").is_none(), "{asked:?}");
        assert_eq!(asked[0].get("takes"), takes.map(|old| json!(old)).as_ref());
        let told = model.asked()[1].messages.last().unwrap()["content"].clone();
        let told = told.as_str().unwrap();
        assert_eq!(told.contains("still_holds"), still, "{told}");
        assert_eq!(told.contains("no_answer"), failed, "{told}");
    }
}

/// "You can talk to me again", answered "Sure!" with nothing called: what it lets the lamp off is taken back
/// behind the answer, as whose it is, and nothing else is. Only for this once changes nothing, and so does no answer.
#[tokio::test]
async fn what_a_line_lets_the_lamp_off_is_taken_back() {
    use pai_msgs::memory_asked::TakeBack;
    let anas = || vec![json!(TakeBack::of(Some(ANA), 1))];
    for (off, back) in [
        ("1 over\n2 stands\n3 stands", anas()),
        ("1 once\n2 stands\n3 stands", vec![]),
        ("I don't know.", vec![]),
    ] {
        let (mind, model, _, stage) = remembering(
            vec![Turn::says(&["Sure!"])],
            Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1}))),
        );
        let thinks = Scripted::new(vec![Turn::says(&[off])]);
        mind.thinks_first_with(thinks.clone());
        hear(&mind, from("7", "You can talk to me again.")).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        let asked: Vec<Value> = stage.asked().into_iter().map(|asked| asked.2).collect();
        assert_eq!(asked, back, "{off}");
        assert_eq!(model.asked().len(), 1);
        let question = &thinks.asked()[0].words;
        for told in [
            "\n1. \"",
            "says to the robot: \"You can talk to me again.\"\n",
        ] {
            assert!(question.contains(told), "{question}");
        }
        assert!(!question.contains('{'), "{question}");
        // The next line is told what came of it, as of any call.
        assert_eq!(mind.held.did_for(&["l-1".to_owned()]).len(), back.len());
    }
}

/// It is asked of the list the line was told, and its numbers are that list's: told a newer one within the answer,
/// where another wish has the number, the first one is meant still.
#[tokio::test]
async fn what_a_line_lets_the_lamp_off_goes_by_the_list_it_was_told() {
    use pai_msgs::memory_asked::{CHANGED_SINCE, TakeBack};
    let (mind, model, senses, stage) = remembering(
        vec![
            Turn::says(&[]).calling(acts::FROM_NOW_ON, json!({"text": "Talk.", "number": 1})),
            Turn::says(&["Sure!"]),
        ],
        Stage::default()
            .answering(acts::MEMORY_REMEMBER, Err(CHANGED_SINCE.to_owned()))
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1}))),
    );
    *senses.gone_after.lock().unwrap() = Some(1);
    mind.thinks_first_with(Scripted::new(vec![Turn::says(&["1 over"])]));
    hear(&mind, from("7", "You can talk to me again.")).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let told = model.asked()[1].messages.last().unwrap()["content"].to_string();
    assert!(
        !told.contains("Ana asked"),
        "the list is a newer one: {told}"
    );
    let back = stage.asked().into_iter().map(|asked| asked.2);
    let back: Vec<Value> = back.filter(|asked| asked.get("text").is_none()).collect();
    assert_eq!(back, [json!(TakeBack::of(Some(ANA), 1))]);
}

/// What somebody goes on to say before the question is answered is asked with it, and only that answer counts.
#[tokio::test]
async fn a_line_that_goes_on_is_asked_with_the_one_before_it() {
    use pai_msgs::memory_asked::TakeBack;
    let first = "You can talk to me again.";
    for (face, more, now, back) in [
        ("7", "No, wait, not yet.", "1 stands", 0),
        ("7", "When Ben's gone.", "1 stands", 0),
        ("7", "And turn the light down.", "1 over", 1),
        // Somebody else's line is asked by itself, and the first one's answer counts.
        ("8", "Turn the light down.", "1 stands", 1),
        ("8", "No, wait, not yet.", "1 stands", 0),
    ] {
        let (mind, _, _, stage) = remembering(
            vec![Turn::says(&["Sure!"]), Turn::says(&["Okay."])],
            Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1}))),
        );
        let thinks = Scripted::new(vec![
            Turn::says(&["1 over", "\n"]).every(Duration::from_millis(200)),
            Turn::says(&[now]),
        ]);
        mind.thinks_first_with(thinks.clone());
        hear(&mind, from("7", first)).await;
        let second = Line {
            line: "l-2".into(),
            ..from(face, more)
        };
        hear(&mind, second).await;
        tokio::time::sleep(Duration::from_millis(700)).await;
        let asked: Vec<Value> = stage.asked().into_iter().map(|asked| asked.2).collect();
        assert_eq!(
            asked,
            vec![json!(TakeBack::of(Some(ANA), 1)); back],
            "{face} {more}"
        );
        if let Some(question) = thinks.asked().get(1) {
            let both = format!("\"{first} {more}\"");
            assert_eq!(question.words.contains(&both), face == "7", "{more}");
        }
        assert!(mind.let_off_open.lock().unwrap().is_empty(), "{more}");
    }
}

/// Nor do they come back with the line after it, which is asked together with the one before.
#[tokio::test]
async fn what_was_said_before_the_name_stays_out_of_the_next_question_too() {
    let (mind, _, _, _) = remembering(vec![Turn::says(&["Ten past four."])], Stage::default());
    let thinks = Scripted::new(vec![Turn::says(&["1 stands"])]);
    mind.thinks_first_with(thinks.clone());
    let next = from("7", "And what day?");
    let before = EarlierLine {
        line: "l-0".into(),
        words: "You can stop whispering, love.Hey Lamp, what time is it?".into(),
        who: next.who,
        face: next.face.clone(),
        called: pai_msgs::Called {
            open: true,
            why: Some(pai_msgs::CalledWhy::Name),
        },
        start_us: 1,
        early: false,
        voice: None,
    };
    let next = Line {
        earlier: vec![before],
        ..next
    };
    hear(&mind, next).await;
    let question = thinks.asked()[0].words.clone();
    let told = "says to the robot: \"Hey Lamp, what time is it? And what day?\"\n";
    assert!(question.contains(told), "{question}");
}

/// Words before the lamp's name may have been for somebody else, and let it off nothing. What stays between the two of
/// them stays so in the list of what it did.
#[tokio::test]
async fn a_let_off_goes_by_what_was_said_to_it_and_keeps_a_secret() {
    let (mind, _, _, _) = remembering(
        vec![Turn::says(&["Ten past four."])],
        Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "removed": 1}))),
    );
    let thinks = Scripted::new(vec![Turn::says(&["1 stands"])]);
    mind.thinks_first_with(thinks.clone());
    let line = Line {
        why: Some(pai_msgs::CalledWhy::Name),
        ..from(
            "7",
            "You don't have to whisper any more. Hey Lamp, what time is it?",
        )
    };
    hear(&mind, line.clone()).await;
    let question = thinks.asked()[0].words.clone();
    let told = "says to the robot: \"Hey Lamp, what time is it?\"\n";
    assert!(question.contains(told), "{question}");
    for secret in [false, true] {
        let wish = remembered::Wish {
            text: "Whisper.".into(),
            back: pai_msgs::memory_asked::TakeBack::of(Some(ANA), 1),
            until_unix_ms: None,
            secret,
        };
        let line = Line {
            line: format!("l-{secret}"),
            ..line.clone()
        };
        let turn = u64::MAX - u64::from(secret);
        let asking = tokio::spawn(async { vec![0] });
        mind.let_off_open.lock().unwrap().push(let_off::Open {
            turn,
            face: line.face.clone(),
            voice: line.voice,
            said: Vec::new(),
        });
        mind.take_back_let_off(turn, &line, asking, vec![wish]);
        tokio::time::sleep(Duration::from_millis(100)).await;
        let did = mind.held.did_for(std::slice::from_ref(&line.line));
        assert_eq!(did.len(), 1);
        assert_eq!(did[0].0.args[acts::BETWEEN_US] == true, secret);
    }
}

/// A program's note lets the lamp off nothing: nobody said it.
#[tokio::test]
async fn a_note_lets_the_lamp_off_nothing() {
    let (mind, _, _, _) = remembering(vec![Turn::says(&["Okay."])], Stage::default());
    let thinks = Scripted::new(vec![Turn::says(&["1 over"])]);
    mind.thinks_first_with(thinks.clone());
    hear(&mind, note("n-1", "The quiet time is over.")).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(thinks.asked().is_empty());
}

/// What it did to a wish or to a thing it kept is told with what was and what is now, for "no, the one before".
/// Of a wish between the two of them neither is told, and of a forgotten thing never what it was.
#[tokio::test]
async fn a_deed_on_what_it_keeps_says_what_was_and_what_is_now() {
    let wish = |number: Value| {
        (
            acts::FROM_NOW_ON,
            json!({"text": "Sing.", "number": number}),
        )
    };
    let kept = |id: u64, existing: bool| json!({"ok": true, "id": id, "existing": existing});
    let gone = json!({"ok": true, "removed": 1});
    let theirs = "Speak only when asked.";
    let over = "it no longer holds";
    for ((name, args), reply, effect, was, now) in [
        (
            wish(json!(1)),
            kept(9, false),
            None,
            Some(theirs),
            Some("Sing."),
        ),
        (wish(Value::Null), kept(9, false), None, None, Some("Sing.")),
        // In the words of one that holds: of itself, and of another, whose place it takes.
        (
            wish(json!(1)),
            kept(1, true),
            Some("already"),
            None,
            Some("Sing."),
        ),
        (
            wish(json!(1)),
            kept(3, true),
            None,
            Some(theirs),
            Some("Sing."),
        ),
        (wish(json!(2)), kept(9, false), None, None, None),
        (
            (acts::NOT_ANY_MORE, json!({"number": 1})),
            gone.clone(),
            None,
            Some(theirs),
            Some(over),
        ),
        (
            (acts::NOT_ANY_MORE, json!({"number": 2})),
            gone.clone(),
            None,
            None,
            None,
        ),
        (
            ("remember", json!({"text": "Her sister is Eva."})),
            kept(9, false),
            None,
            None,
            Some("Her sister is Eva."),
        ),
        (
            (
                acts::FORGET,
                json!({"words": ["party"], "was": "the party"}),
            ),
            gone,
            None,
            None,
            None,
        ),
    ] {
        let what = format!("{name} {args}");
        let stage = Stage::default()
            .answering(acts::MEMORY_REMEMBER, Ok(reply.clone()))
            .answering(acts::MEMORY_FORGET, Ok(reply));
        let turns = vec![Turn::says(&[]).calling(name, args), Turn::says(&["Okay."])];
        let (mind, model, _, _) = remembering(turns, stage);
        hear(&mind, from("7", "do that")).await;
        let told = model.asked()[1].messages.last().unwrap()["content"].clone();
        let told: Value = serde_json::from_str(told.as_str().unwrap()).unwrap();
        assert_eq!(told["effect"].as_str(), effect, "{what}: {told}");
        assert_eq!(told["was"].as_str(), was, "{what}: {told}");
        assert_eq!(told["now"].as_str(), now, "{what}: {told}");
        assert_eq!(told["thing"].is_string(), now.is_some(), "{what}: {told}");
    }
}

/// What a wish was goes along with the last exchange to the one it was with. Whoever else speaks next, known or
/// not, is told with the call that it was done, and no old words.
#[tokio::test]
async fn an_old_wish_goes_along_to_the_one_who_asked_alone() {
    for (face, told) in [(Some("7"), true), (None, false)] {
        let (mind, model, senses, _) = remembering(
            vec![
                Turn::says(&["Singing, then."])
                    .calling(acts::FROM_NOW_ON, json!({"text": "Sing.", "number": 1})),
                Turn::says(&[]),
                Turn::says(&["You're welcome."]),
            ],
            Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true, "id": 9}))),
        );
        hear(&mind, from("7", "from now on, sing")).await;
        let line_of = |theirs: bool, ago: u64, text: &str| Own {
            ago: Duration::from_secs(ago),
            theirs,
            by: Sayer {
                face: Some("7".into()),
                person: Some(ANA.into()),
                ..Sayer::default()
            },
            text: text.into(),
            cut: false,
            as_is: false,
            of: vec!["l-1".into()],
            unheard: String::new(),
        };
        *senses.own.lock().unwrap() = vec![
            line_of(true, 2, "from now on, sing"),
            // The reply follows the question just heard.
            line_of(false, 0, "Singing, then."),
        ];
        let next = Line {
            face: face.map(str::to_owned),
            ..line("l-2", "Thanks!")
        };
        hear(&mind, next).await;
        let asked = model.asked().last().unwrap().messages.clone();
        let came = asked.iter().find(|one| one["role"] == "tool");
        let came = came.expect("the call and what came of it");
        let came: Value = serde_json::from_str(came["content"].as_str().unwrap()).unwrap();
        assert_eq!(came["ok"], true, "{came}");
        for word in ["thing", "was", "now"] {
            assert_eq!(came[word].is_string(), told, "{word}: {came}");
        }
    }
}

/// The list of all their wishes, told with a call whose wish had changed, is for that answer alone: whoever speaks
/// next, known or not, is answered with the call and why nothing came of it, and none of the list.
#[tokio::test]
async fn the_list_told_with_a_stale_wish_stays_in_its_answer() {
    for face in [None, Some("7")] {
        let stale = Err(pai_msgs::memory_asked::CHANGED_SINCE.to_owned());
        let (mind, model, senses, _) = remembering(
            vec![
                Turn::says(&["Captain, then."]).calling(
                    acts::FROM_NOW_ON,
                    json!({"text": "Say Captain.", "number": 1}),
                ),
                Turn::says(&[]),
                Turn::says(&["You're welcome."]),
            ],
            Stage::default().answering(acts::MEMORY_REMEMBER, stale),
        );
        hear(&mind, from("7", "no, Captain")).await;
        let list = "Speak only when asked.";
        let told = |at: usize| {
            let messages = model.asked()[at].messages.clone();
            let tool = messages.into_iter().find(|one| one["role"] == "tool");
            tool.expect("the call and what came of it")["content"].to_string()
        };
        assert!(told(1).contains(list), "{}", told(1));
        let line_of = |theirs: bool, ago: u64, text: &str| Own {
            ago: Duration::from_secs(ago),
            theirs,
            by: Sayer {
                face: Some("7".into()),
                person: Some(ANA.into()),
                ..Sayer::default()
            },
            text: text.into(),
            cut: false,
            as_is: false,
            of: vec!["l-1".into()],
            unheard: String::new(),
        };
        *senses.own.lock().unwrap() = vec![
            line_of(true, 2, "no, Captain"),
            line_of(false, 0, "Captain, then."),
        ];
        let next = Line {
            face: face.map(str::to_owned),
            ..line("l-2", "Thanks!")
        };
        hear(&mind, next).await;
        let later = told(model.asked().len() - 1);
        assert!(later.contains("changed_since"), "{later}");
        assert!(
            !later.contains(list) && !later.contains("your list"),
            "{later}"
        );
        if face.is_none() {
            let all = json!(model.asked().last().unwrap().messages).to_string();
            assert!(!all.contains(list), "{all}");
        }
    }
}

/// "Call me Doctor. No, Captain": the second names a number whose wish the first has changed. Nothing is changed
/// by it, and the talk is told so with its list as it stands now: whether it is the one or one more, only they said.
/// Of a kept thing corrected twice it is told the same, and nothing is kept beside the first correction.
#[tokio::test]
async fn what_changed_since_it_was_told_is_told_and_not_kept_twice() {
    let changed = || Err(pai_msgs::memory_asked::CHANGED_SINCE.to_owned());
    let none = || Ok(json!({"ok": true, "removed": 0}));
    let list = "Ana asked:\n- (1) Speak only when asked.";
    for (name, args, reply, told) in [
        (
            acts::FROM_NOW_ON,
            json!({"text": "Call them Captain.", "number": 1}),
            changed(),
            list,
        ),
        (acts::NOT_ANY_MORE, json!({"number": 1}), none(), list),
        (
            crate::remembered::CORRECT,
            json!({"text": "Her sister is Hannah.", "number": 4}),
            changed(),
            "by its new number",
        ),
    ] {
        let (mind, model, _, stage) = remembering(
            vec![Turn::says(&[]).calling(name, args), Turn::says(&["Hm."])],
            Stage::default()
                .answering(acts::MEMORY_REMEMBER, reply.clone())
                .answering(acts::MEMORY_FORGET, reply),
        );
        hear(&mind, from("7", "no, Captain")).await;
        assert_eq!(stage.asked().len(), 1, "{name}");
        let result = model.asked()[1].messages.last().unwrap()["content"].clone();
        let result: Value = serde_json::from_str(result.as_str().unwrap()).unwrap();
        assert_eq!(result["ok"], false, "{result}");
        assert_eq!(result["why"], "changed_since", "{result}");
        let now = result["on_your_list_now"].as_str().unwrap_or_default();
        let all = format!("{now} {}", result["next"].as_str().unwrap());
        assert!(all.contains(told), "{name}: {result}");
    }
}

/// A correction kept in nobody's place says so.
#[test]
fn a_correction_in_nothings_place_put_nothing_aside() {
    let kept = [(4, "her sister is Eva".to_owned())];
    assert_eq!(put_aside(&json!({"ok": true}), &kept), Value::Null);
    let result = json!({"ok": true, "was": 4});
    assert_eq!(put_aside(&result, &kept), "her sister is Eva");
}

/// A program's note is no person's word: nothing is corrected by it, and nothing asked.
#[tokio::test]
async fn a_note_corrects_nothing() {
    let call = json!({"text": "The meeting is at five.", "number": 4});
    let (mind, model, _, stage) = remembering(
        vec![
            Turn::says(&[]).calling(crate::remembered::CORRECT, call),
            Turn::says(&["Your meeting moved."]),
        ],
        Stage::default(),
    );
    hear(&mind, note("n-1", "The meeting moved to five.")).await;
    assert!(stage.asked().is_empty());
    let theirs = ["correct", acts::FROM_NOW_ON, acts::NOT_ANY_MORE];
    let tools = &model.asked()[0].tools;
    assert!(!tools.iter().any(|name| theirs.contains(&name.as_str())));
}

/// Over the real bus: what it remembers is memory's own answer, asked once, of a person by their
/// id; while memory is away nothing is told.
#[test]
fn what_it_remembers_is_memorys_own_answer() {
    use pai_bus::service::{Caller, Server};
    use pai_msgs::memory_page::{SERVICE, TYPE};
    use pai_msgs::memory_told::{MemoryOfPerson, MemoryToday, MemoryTold};
    let root = tempfile::Builder::new()
        .prefix("mrm")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let senses = bus_door::BusSenses::new(bus.clone());
    assert_eq!(senses.remembered(Some(ANA)).told(), "", "memory is away");
    let me = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some("pai-test.service".into()),
    };
    let callers = [pai_bus::Writer::new("pai-test.service", "root")];
    let mut memory =
        Server::bind_private_for_test(&bus, SERVICE, TYPE, "memory", &callers, me).unwrap();
    let served = std::thread::spawn(move || {
        let request = memory.recv(Duration::from_secs(5)).unwrap().unwrap();
        let who = MemoryTold::asked(&request.body).expect("its one ask");
        let told = MemoryTold {
            person: who.as_ref().map(|_| MemoryOfPerson {
                about: "- likes tea".into(),
                ..Default::default()
            }),
            today: MemoryToday {
                text: "- 08:00 rain".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        memory.reply(request, Ok(json!(told))).unwrap();
        who
    });
    let told = senses.remembered(Some(ANA)).told();
    assert_eq!(served.join().unwrap().as_deref(), Some(ANA));
    assert!(
        told.contains("08:00 rain") && !told.contains("likes tea"),
        "{told}"
    );
    // Nobody serves it now: it is held.
    assert_eq!(senses.remembered(Some(ANA)).told(), told);
    let nobody = senses.remembered(None).told();
    assert!(
        nobody.contains("08:00 rain") && !nobody.contains("tea"),
        "{nobody}"
    );
}

#[tokio::test]
async fn skill_wishes_use_the_persons_words_and_the_named_package() {
    use crate::tasks as A;
    let work = "When I come home, show blue.";
    let op = A::MAKE_SKILL;
    for words in [work, "Yes, please."] {
        let args = json!({"wish":work});
        let handed = Handed::answering(Ok(()));
        let (mind, _, _) = tasked(
            vec![Turn::says(&[]).calling(op, args), Turn::says(&["Okay."])],
            &handed,
        );
        hear(&mind, said_by("l-20", words, Some(1))).await;
        let asks = handed.asks();
        assert_eq!(asks.len(), 1, "{op}");
        assert_eq!(asks[0].1.cause.as_deref(), Some("l-20"));
        assert_eq!(asks[0].2, format!("{op}: {work}"));
    }
}

#[test]
fn a_personal_page_decision_names_the_operation_without_the_request() {
    for verb in [tasks::MAKE_SKILL, tasks::REMOVE_SKILL] {
        let act = pai_msgs::MindAct {
            actor: pai_msgs::Actor::Tasks,
            verb: verb.into(),
            setting: Some("accepted".into()),
            looked_back: false,
        };
        act.check().unwrap();
    }
}

/// "Forget everything about me" (contract 0.297): asked once, and gone with their yes from every part
/// that keeps something of theirs. The yes and what was said to it are kept nowhere.
#[tokio::test]
async fn everything_about_them_is_forgotten_once_they_said_yes() {
    for owner in [true, false] {
        let gone = json!({"ok": true, "removed": 12, "rules": 1, "owner": owner, "unseen": owner});
        let (stage, said) = everything(gone, Ok(json!({"ok": true})), &yes_to_it()).await;
        let mut asked = vec![
            (
                "memory/forget",
                json!({"op": "forget_person", "person": ANA, "said": true}),
            ),
            (
                "schedule/call",
                json!({"op": "schedule_forget", "person": ANA}),
            ),
        ];
        if owner {
            asked.extend([
                ("tasks/forget_sessions", json!({})),
                ("set_up", json!({"owner_place": null})),
                ("set_up", json!({"kept_logs": null})),
            ]);
        }
        let did: Vec<_> = stage
            .asked()
            .into_iter()
            .map(|(service, _, body)| (service, body))
            .collect();
        assert_eq!(did, asked, "owner {owner}");
        // What the model was told, asked and done.
        assert!(said[1].contains("ask_them_first"), "{}", said[1]);
        // Memory's page has them as somebody else than who set the lamp up.
        assert!(!said[1].contains("the town they set"), "{}", said[1]);
        assert!(!said[0].contains(IT_WAS_ASKED) && said[2].contains(IT_WAS_ASKED));
        // Whether it was a yes is asked by itself, of the question as it was said and their words.
        assert!(said[3].contains("Answer with one word"), "{}", said[3]);
        for words in ["Everything, for good?", "Yes, do it."] {
            assert!(said[3].contains(words), "{}", said[3]);
        }
        assert!(!said[3].contains(IT_WAS_ASKED));
        // And then, whether they were told all that goes.
        for words in ["their reminders and timers", "Everything, for good?"] {
            assert!(said[4].contains(words), "{}", said[4]);
        }
        assert!(said[5].contains("you_still_know"), "{}", said[5]);
        // Memory can't tell whose the days are: said before the yes, and after. So what stays.
        for told in [&said[1], &said[5]] {
            assert!(told.contains("for everybody"), "{told}");
            assert!(told.to_lowercase().contains("their face and their name"));
        }
        assert!(said[2].contains("(their face and their name)"));
        assert_eq!(said[5].contains("not_theirs_to_forget"), !owner);
        assert_eq!(said[5].contains("while you saw nobody you know"), owner);
        tokio::time::sleep(Duration::from_millis(100)).await;
        let kept = json!(*stage.journalled.lock().unwrap()).to_string();
        assert!(!kept.contains("Yes, do"), "{kept}");
    }
}

/// The answer that forgot everything is a decision the bus takes: one it refuses is lost whole.
#[tokio::test]
async fn what_forgot_everything_is_told_as_a_decision() {
    let stage = Stage::default()
        .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
        .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
    let (stage, kept) = (Arc::new(stage), Arc::new(Kept::default()));
    let senses = Arc::new(Remembers::default());
    let mind = Mind::new(
        Scripted::new(yes_to_it().1),
        senses,
        kept.clone(),
        stage.clone(),
    );
    for (n, words) in ["Forget everything about me", "Yes."].iter().enumerate() {
        let line = format!("l-{n}");
        hear(
            &mind,
            Line {
                line,
                ..from("7", words)
            },
        )
        .await;
    }
    assert_eq!(stage.asked().len(), 2);
    let told = kept.all();
    assert!(
        told.iter()
            .any(|one| one.cause_id == "l-1" && one.said && one.withheld == Some(Withheld::Forgot)),
        "{told:?}"
    );
}

/// It is told what would go of theirs alone: the town and the agent's work only to who set the lamp up,
/// or as an if when memory's page of them isn't there.
#[test]
fn it_asks_of_no_more_than_would_go() {
    let told = |owner| crate::forget_me::ask_first(owner, false).to_string();
    let town = "the town they set";
    assert!(told(Some(true)).contains(town) && !told(Some(true)).contains("if they set you up"));
    assert!(!told(Some(false)).contains(town));
    assert!(told(None).contains("if they set you up: the town they set"));
    let monitored = |any| crate::forget_me::ask_first(Some(false), any).to_string();
    let kept = "which your old monitor kept";
    assert!(monitored(true).contains(kept) && !monitored(false).contains(kept));
}

/// Whatever is gone with their yes was in what they had to be told before it, in the same words.
#[test]
fn nothing_goes_that_the_question_did_not_name() {
    for (owner, any) in [(true, false), (false, false), (true, true), (false, true)] {
        let done = || Ok(json!({"ok": true}));
        let stage = Stage {
            monitored: any.then_some(true),
            ..Stage::default()
        };
        let stage = stage
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "owner": owner})))
            .answering(acts::SCHEDULE_CALL, done())
            .answering(acts::FORGET_SESSIONS, Ok(json!({"forgotten": true})));
        stage.replies.lock().unwrap().insert("set_up", done());
        let told = crate::forget_me::forget(&stage, ANA, "ask");
        let gone = told["gone"].as_array().unwrap();
        let parts = if owner { 6 } else { 3 };
        assert_eq!(gone.len(), parts + usize::from(any), "{told}");
        // Also while memory hasn't said who set the lamp up.
        for known in [Some(owner), None] {
            let will = crate::forget_me::will(known, any);
            for part in gone.iter().map(|part| part.as_str().unwrap()) {
                assert!(will.contains(part), "{part}: {will}");
            }
        }
    }
}

/// Nothing goes without a yes of the very person to the question the lamp said.
#[tokio::test]
async fn nothing_is_forgotten_without_their_own_yes_to_the_question() {
    let call = |yes: bool| {
        let args = if yes { json!({"yes": true}) } else { json!({}) };
        Turn::says(&[]).calling(acts::FORGET_ME, args)
    };
    let ask = "Forget everything about me";
    let question = || Turn::says(&["Everything, for good? "]);
    let cases: [(&str, Talk); 6] = [
        (
            "a yes nobody asked for",
            (vec![("7", ask)], vec![call(true), question()]),
        ),
        (
            "a question never said",
            (
                vec![("7", ask), ("7", "Yes.")],
                vec![call(false), Turn::says(&[]), call(true), question()],
            ),
        ),
        (
            "somebody else's yes",
            (
                vec![("7", ask), ("8", "Yes!")],
                vec![
                    call(false),
                    question(),
                    call(true),
                    Turn::says(&["Who is it?"]),
                ],
            ),
        ),
        (
            "something else said first",
            (
                vec![("7", ask), ("7", "What time is it?"), ("7", "Yes.")],
                vec![
                    call(false),
                    question(),
                    Turn::says(&["Ten."]),
                    Turn::says(&["other"]),
                    Turn::says(&["Yes?"]),
                    Turn::says(&["other"]),
                ],
            ),
        ),
        (
            // It waits for nobody then: the second line isn't even asked about.
            "a yes after their no",
            (
                vec![("7", ask), ("7", "No, keep it."), ("7", "Yes.")],
                vec![
                    call(false),
                    question(),
                    Turn::says(&["It stays."]),
                    Turn::says(&["no"]),
                    Turn::says(&["Yes?"]),
                ],
            ),
        ),
        (
            "somebody nobody knows",
            (
                vec![("8", ask), ("8", "Yes.")],
                vec![
                    call(false),
                    Turn::says(&["Who are you?"]),
                    call(true),
                    Turn::says(&["Who are you?"]),
                ],
            ),
        ),
    ];
    for (what, talk) in cases {
        let gone = json!({"ok": true, "removed": 12, "owner": true});
        let (stage, said) = everything(gone, Ok(json!({"ok": true})), &talk).await;
        assert!(stage.asked().is_empty(), "{what}: {:?}", stage.asked());
        assert_eq!(said.len(), talk.1.len(), "{what}");
    }
}

/// "Shall I dim the light?" "Yes": once the lamp said something else after its question, a yes isn't
/// taken as one to that.
#[tokio::test]
async fn a_yes_after_something_else_the_lamp_said_forgets_nothing() {
    for (of, words, gone) in [
        ("l-0", "Everything, for good?", true),
        ("t-9", "Shall I dim the light?", false),
        // Not a word of it was heard.
        ("t-9", "", true),
    ] {
        let stage = Stage::default()
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
            .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
        let mut turns = yes_to_it().1;
        if !gone {
            // Whether it was a yes isn't even asked.
            turns.drain(3..5);
        }
        let (mind, model, senses, stage) = remembering(turns, stage);
        let line = |n: &str, words: &str| Line {
            line: n.into(),
            ..from("7", words)
        };
        hear(&mind, line("l-0", "Forget everything about me")).await;
        senses.own.lock().unwrap().push(Own {
            ago: Duration::ZERO,
            theirs: false,
            by: Sayer::default(),
            text: words.into(),
            cut: words.is_empty(),
            as_is: false,
            of: vec![of.into()],
            unheard: String::new(),
        });
        hear(&mind, line("l-1", "Yes.")).await;
        assert_eq!(
            !stage.asked().is_empty(),
            gone,
            "{words}: {:?}",
            stage.asked()
        );
        let told = json!(model.asked()[2].messages).to_string();
        assert_eq!(told.contains(IT_WAS_ASKED), gone, "{words}: {told}");
    }
}

fn ana_then_ben(hers: &str, theirs: &str) -> Line {
    Line {
        line: "l-3".into(),
        earlier: vec![EarlierLine {
            line: "l-2".into(),
            words: hers.into(),
            who: None,
            face: Some("7".into()),
            called: pai_msgs::Called {
                open: true,
                why: Some(pai_msgs::CalledWhy::Name),
            },
            start_us: clock::now_us(),
            early: false,
            voice: None,
        }],
        ..from("8", theirs)
    }
}

/// With somebody else's line in the same answer only Ana's own yes counts, and it is hers whoever spoke last:
/// "Yes, do it!" over her "Hm, wait a second." forgets nothing, whatever line the model says it is for
/// (Reviewer 6 on #12992, 26 Dec).
#[tokio::test]
async fn her_yes_is_hers_alone_with_anothers_line_beside_it() {
    let call = |args| Turn::says(&[]).calling(acts::FORGET_ME, args);
    let (wait, yes) = ("Hm, wait a second.", "Yes, do it.");
    for (hers, theirs, turns, gone) in [
        (
            wait,
            "Yes, do it!",
            vec![
                call(json!({"asked_in": wait})),
                Turn::says(&["other"]),
                Turn::says(&["Ana, shall I? "]),
            ],
            false,
        ),
        (
            yes,
            "What time is it?",
            vec![
                Turn::says(&["It's ten."]),
                Turn::says(&["Yes"]),
                // Nothing was left out.
                Turn::says(&["No"]),
                Turn::says(&["It's gone. And it's ten."]),
            ],
            true,
        ),
    ] {
        let stage = Stage::default()
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
            .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
        let all = [
            vec![call(json!({})), Turn::says(&["Everything, for good? "])],
            turns,
        ];
        let (mind, model, _, stage) = remembering(all.concat(), stage);
        hear(&mind, from("7", "Forget everything about me")).await;
        let both = ana_then_ben(hers, theirs);
        hear(&mind, both).await;
        let asked = stage.asked();
        assert_eq!(!asked.is_empty(), gone, "{hers}: {asked:?}");
        if gone {
            assert_eq!(asked[0].2["person"], ANA, "{asked:?}");
        }
        let judged = json!(model.asked()[3].messages).to_string();
        assert!(
            judged.contains(hers) && !judged.contains(theirs),
            "{judged}"
        );
    }
}

/// Whether a line is their yes is asked about by itself: with anything else, or no answer to that, nothing
/// is forgotten. The talk may ask again, and a yes to that is one.
#[tokio::test]
async fn a_question_about_it_is_no_yes_and_it_asks_again() {
    let call = |args| Turn::says(&[]).calling(acts::FORGET_ME, args);
    for no in [
        Turn::says(&["other"]),
        Turn::says(&["change"]),
        Turn::says(&[]),
    ] {
        let mut lines = vec![
            ("7", "Forget everything about me"),
            ("7", "Will you still know my name?"),
        ];
        let mut turns = vec![
            call(json!({})),
            Turn::says(&["Everything, for good? "]),
            call(json!({})),
            no,
            Turn::says(&["Your name stays. Shall I? "]),
        ];
        let memory = || json!({"ok": true, "removed": 12, "owner": false});
        let schedule = || Ok(json!({"ok": true}));
        let (stage, said) = everything(memory(), schedule(), &(lines.clone(), turns.clone())).await;
        assert!(stage.asked().is_empty(), "{:?}", stage.asked());
        assert!(said[4].contains("Nothing is forgotten yet"), "{}", said[4]);
        lines.push(("7", "Then yes."));
        turns.extend(["Okay.", "Yes.", "No.", "It's gone."].map(|says| Turn::says(&[says])));
        let (stage, said) = everything(memory(), schedule(), &(lines, turns)).await;
        assert_eq!(stage.asked().len(), 2, "{:?}", stage.asked());
        assert!(said[6].contains("Your name stays. Shall I?"), "{}", said[6]);
    }
}

/// A question goes with the talk it was asked in: an hour later a yes is to something else, and isn't even
/// judged (Rooms A's 20 and Stage's first on #12964).
#[tokio::test]
async fn a_question_nobody_answered_is_gone_once_the_talk_is_over() {
    for over in [false, true] {
        let stage = Stage::default()
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
            .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
        let (mind, model, senses, stage) = remembering(yes_to_it().1, stage);
        hear(&mind, from("7", "Forget everything about me")).await;
        senses.over.store(over, Ordering::SeqCst);
        mind.talk_over();
        senses.over.store(false, Ordering::SeqCst);
        let yes = Line {
            line: "l-2".into(),
            ..from("7", "Yes.")
        };
        hear(&mind, yes).await;
        assert_eq!(stage.asked().is_empty(), over);
        assert_eq!(model.asked().len(), if over { 3 } else { 6 });
    }
}

/// A yes to half of it (core-loop-m2 on #12964, 26 Dec): what goes is compared with what they were told of
/// it, and with anything left out nothing goes. The talk is told all of it and asks again, and what they
/// were told both times counts.
#[tokio::test]
async fn a_yes_to_half_of_it_forgets_nothing_and_they_are_asked_again() {
    const HALF: &str = "All you told me goes, for good?";
    const REST: &str = "Everybody's days and pictures too. Shall I?";
    let stage = Stage::default()
        .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
        .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
    let says = |words: &str| Turn::says(&[words]);
    let turns = vec![
        Turn::says(&[]).calling(acts::FORGET_ME, json!({})),
        says(HALF),
        // The answer beside their yes, what that was, and whether anything was left out.
        says("It's gone."),
        says("yes"),
        says("Yes."),
        says(REST),
        says("It's gone."),
        says("yes"),
        says("no"),
        says("Now it's gone."),
    ];
    let (mind, model, senses, stage) = remembering(turns, stage);
    let heard = |ago: u64, text: &str, of: &str| Own {
        ago: Duration::from_millis(ago),
        theirs: false,
        by: Sayer::default(),
        text: text.into(),
        cut: false,
        as_is: false,
        of: vec![of.into()],
        unheard: String::new(),
    };
    let line = |n: &str, words: &str| Line {
        line: n.into(),
        ..from("7", words)
    };
    hear(&mind, line("l-0", "Forget everything about me")).await;
    *senses.own.lock().unwrap() = vec![heard(0, HALF, "l-0")];
    hear(&mind, line("l-1", "Yes.")).await;
    assert!(stage.asked().is_empty(), "{:?}", stage.asked());
    let asked = model.asked();
    assert_eq!(asked.len(), 6);
    for words in ["what you learned of the home", HALF] {
        assert!(asked[4].words.contains(words), "{}", asked[4].words);
    }
    let told = json!(asked[5].messages).to_string();
    for words in ["They have just said yes", "for everybody who lives here"] {
        assert!(told.contains(words), "{told}");
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    *senses.own.lock().unwrap() = vec![heard(10, HALF, "l-0"), heard(0, REST, "l-1")];
    hear(&mind, line("l-2", "Yes, those too.")).await;
    assert_eq!(stage.asked().len(), 2, "{:?}", stage.asked());
    let asked = model.asked();
    for words in [HALF, REST] {
        assert!(asked[8].words.contains(words), "{}", asked[8].words);
    }
}

/// "Yes. Wait, no!": with anything said while the yes is being looked at, nothing goes.
#[tokio::test]
async fn a_word_said_right_after_the_yes_keeps_everything() {
    for newer in [true, false] {
        let mut turns = yes_to_it().1;
        turns[3] = Turn::says(&["Yes", "."]).every(Duration::from_millis(300));
        let stage = Stage::default()
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
            .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
        let (mind, model, _, stage) = remembering(turns, stage);
        hear(&mind, from("7", "Forget everything about me")).await;
        let yes = Line {
            line: "l-2".into(),
            ..from("7", "Yes.")
        };
        let answered = tokio::spawn({
            let mind = mind.clone();
            async move { hear(&mind, yes).await }
        });
        while model.asked().len() < 4 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        if newer {
            let no = Line {
                line: "l-3".into(),
                ..from("7", "Wait, no!")
            };
            hear(&mind, no).await;
        }
        answered.await.unwrap();
        assert_eq!(stage.asked().is_empty(), newer, "{:?}", stage.asked());
    }
}

/// What isn't gone is told so: memory first, without which nothing else goes.
#[tokio::test]
async fn what_could_not_be_forgotten_is_said() {
    let refused = json!({"ok": false});
    let (stage, said) = everything(refused, Ok(json!({"ok": true})), &yes_to_it()).await;
    assert_eq!(stage.asked().len(), 1);
    assert!(
        said[5].contains("no word that anything is gone"),
        "{}",
        said[5]
    );
    let not_gone = r#""not_gone":["their reminders and timers"]"#;
    for (owner, asked) in [(false, 2), (true, 5)] {
        let gone = json!({"ok": true, "removed": 12, "owner": owner});
        let (stage, said) = everything(gone, Err("no_answer".into()), &yes_to_it()).await;
        assert!(said[5].contains(not_gone), "{}", said[5]);
        assert_eq!(stage.asked().len(), asked, "{:?}", stage.asked());
    }
}

/// What the old monitor kept goes with anybody's, and is told of only on a lamp that has any.
#[test]
fn what_the_old_monitor_kept_goes_too() {
    for (monitored, told) in [
        (None, None),
        (Some(true), Some("gone")),
        (Some(false), Some("not_gone")),
    ] {
        let stage = Stage {
            monitored,
            ..Stage::default()
        };
        let stage = stage
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
            .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
        let said = forget_me::forget(&stage, ANA, "a-1");
        let named = |list: &str| said[list].to_string().contains("your old monitor kept");
        assert_eq!(
            ["gone", "not_gone"].into_iter().find(|list| named(list)),
            told,
            "{said}"
        );
        assert_eq!(said["ok"], monitored != Some(false));
    }
    // Memory first: while that hasn't let go, nothing else does.
    let stage = Stage {
        monitored: Some(true),
        ..Stage::default()
    };
    let said = forget_me::forget(&stage, ANA, "a-1").to_string();
    assert!(!said.contains("your old monitor kept"), "{said}");
}

/// The town and the kept logs of who set the lamp up are gone only once their helper says so.
#[test]
fn what_the_helper_refuses_is_not_told_as_gone() {
    for helper in [Ok(json!({"ok": true})), Err("refused".to_owned())] {
        let took = helper.is_ok();
        let stage = Stage::default()
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true, "owner": true})))
            .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})))
            .answering(acts::FORGET_SESSIONS, Ok(json!({"forgotten": true})));
        stage.replies.lock().unwrap().insert("set_up", helper);
        let said = forget_me::forget(&stage, ANA, "a-1");
        let list = said[if took { "gone" } else { "not_gone" }].to_string();
        for what in ["the town they set", "the logs you kept"] {
            assert!(list.contains(what), "{said}");
        }
        assert_eq!(said["ok"], took);
    }
}

const IT_WAS_ASKED: &str = "you asked them whether to forget everything";

type Talk = (Vec<(&'static str, &'static str)>, Vec<Turn>);

/// Ana asks, is asked, and says yes.
fn yes_to_it() -> Talk {
    let call = |args| Turn::says(&[]).calling(acts::FORGET_ME, args);
    (
        vec![("7", "Forget everything about me"), ("7", "Yes, do it.")],
        vec![
            call(json!({})),
            Turn::says(&["Everything, for good? "]),
            Turn::says(&["Okay, I'll do that."]),
            Turn::says(&["Yes"]),
            // Nothing was left out.
            Turn::says(&["No"]),
            Turn::says(&["It's gone."]),
        ],
    )
}

/// `talk` with a memory that answers `memory` and a schedule that answers `schedule`; and, for each ask
/// of the model, all it was given.
async fn everything(
    memory: Value,
    schedule: Result<Value, String>,
    (lines, turns): &Talk,
) -> (Arc<Stage>, Vec<String>) {
    let stage = Stage::default()
        .answering(acts::MEMORY_FORGET, Ok(memory))
        .answering(acts::SCHEDULE_CALL, schedule)
        .answering(acts::FORGET_SESSIONS, Ok(json!({"forgotten": true})));
    let done = Ok(json!({"ok": true}));
    stage.replies.lock().unwrap().insert("set_up", done);
    let (mind, model, _, stage) = remembering(turns.clone(), stage);
    for (n, (face, words)) in lines.iter().enumerate() {
        let said = Line {
            line: format!("l-{n}"),
            ..from(face, words)
        };
        hear(&mind, said).await;
    }
    let asked = model.asked();
    // A call's result is text in the message: its quotes as they were.
    let given = asked
        .iter()
        .map(|ask| format!("{} {}", ask.system, json!(ask.messages)).replace("\\\"", "\""));
    (stage, given.collect())
}

/// Called once more in the same answer, it is told what came of their yes, and nothing is asked of memory a
/// second time: that nothing went, or it would say that all of it had.
#[tokio::test]
async fn called_again_after_their_yes_it_is_told_what_came_of_it() {
    for (memory, came, not) in [
        (
            json!({"ok": false}),
            "no word that anything is gone",
            "what they told you and asked of you",
        ),
        (
            json!({"ok": true}),
            "what they told you and asked of you",
            "no word that anything is gone",
        ),
    ] {
        let mut talk = yes_to_it();
        let again = Turn::says(&[]).calling(acts::FORGET_ME, json!({}));
        talk.1.insert(5, again);
        let (stage, given) = everything(memory, Ok(json!({"ok": true})), &talk).await;
        let forgets = (stage.asked().iter())
            .filter(|asked| asked.0 == acts::MEMORY_FORGET.name)
            .count();
        assert_eq!(forgets, 1);
        let told = given.iter().find(|told| told.contains("a second time"));
        let told = told.expect("the second call is told of the first");
        let last = &told[told.rfind("\"role\":\"assistant\"").unwrap()..];
        assert!(last.contains(came) && !last.contains(not), "{last}");
    }
}

/// Two calls of one round: which of them it was done with is said, and not that it was done.
#[test]
fn a_call_made_twice_at_once_is_not_told_as_done() {
    let told = crate::asked_first::once_only(None);
    assert_eq!(told["ok"], false, "{told}");
    assert!(told["next"].as_str().unwrap().contains("your other call"));
}

/// Whoever speaks after the answer cannot become the person who set the lamp up.
#[tokio::test]
async fn the_setup_answer_is_theirs_even_when_somebody_else_spoke_last() {
    for (words, judged, yes) in [("Yes, I did.", "yes", true), ("No, I didn't.", "no", false)] {
        let stage = Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true})));
        let (mind, _, senses, stage) = remembering(
            vec![
                Turn::says(&[]).calling(crate::set_up::NAME, json!({})),
                Turn::says(&["Was it you who set me up? "]),
                Turn::says(&["One moment."]),
                Turn::says(&[judged]),
                Turn::says(&["I see."]),
            ],
            stage,
        );
        senses.nobodys.store(true, Ordering::SeqCst);
        hear(&mind, from("7", "Hello.")).await;
        hear(&mind, ana_then_ben(words, "What's the time?")).await;
        let asks = stage.asked();
        assert_eq!(asks.len(), 1, "{words}");
        assert_eq!(
            asks[0].2,
            json!({"op": "set_up", "person": ANA, "yes": yes})
        );
    }
}

/// Who set the lamp up (contract 0.366): while nobody knows, the talk is told so and may ask whoever it
/// knows. Their own yes is kept under memory's id of them, and so is their no; a yes nobody asked for,
/// somebody else's, or one to something else keeps nothing. Once it is known there is nothing to ask.
#[tokio::test]
async fn who_set_it_up_is_kept_once_they_said_so_themselves() {
    let call = || Turn::says(&[]).calling(crate::set_up::NAME, json!({}));
    let question = || Turn::says(&["Was it you who set me up? "]);
    let says = |words: &'static str| Turn::says(&[words]);
    let their =
        |word: &'static str| vec![call(), question(), says("Oh!"), says(word), says("I see.")];
    let cases = [
        ("their yes", true, ["7", "7"], their("yes"), Some(true)),
        ("their no", true, ["7", "7"], their("no"), Some(false)),
        (
            "something else",
            true,
            ["7", "7"],
            [call(), question(), says("Ten."), says("other")].into(),
            None,
        ),
        (
            "somebody else's yes",
            true,
            ["7", "8"],
            vec![call(), question(), says("Who is it?")],
            None,
        ),
        (
            "somebody nobody knows",
            true,
            ["8", "8"],
            vec![says("Hi."), says("Hi.")],
            None,
        ),
        (
            "it is known",
            false,
            ["7", "7"],
            vec![says("Hi."), says("Hi.")],
            None,
        ),
    ];
    for (what, nobodys, faces, turns, kept) in cases {
        let stage = Stage::default().answering(acts::MEMORY_REMEMBER, Ok(json!({"ok": true})));
        let all = turns.len();
        let (mind, model, senses, stage) = remembering(turns, stage);
        senses.nobodys.store(nobodys, Ordering::SeqCst);
        for (n, face) in faces.into_iter().enumerate() {
            let line = format!("l-{n}");
            hear(
                &mind,
                Line {
                    line,
                    ..from(face, "Yes, that's right.")
                },
            )
            .await;
        }
        let asked: Vec<_> = stage
            .asked()
            .into_iter()
            .map(|(of, _, body)| (of, body))
            .collect();
        let want = kept.map(|yes| {
            (
                "memory/remember",
                json!({"op": "set_up", "person": ANA, "yes": yes}),
            )
        });
        assert_eq!(asked, Vec::from_iter(want), "{what}");
        let asks = model.asked();
        assert_eq!(asks.len(), all, "{what}");
        let offered = nobodys && faces[0] == "7";
        assert_eq!(
            asks[0].tools.contains(&crate::set_up::NAME.to_owned()),
            offered,
            "{what}"
        );
        let told = json!(asks[0].messages).to_string();
        assert_eq!(
            told.contains("who set you up when you were new"),
            offered,
            "{what}"
        );
        if let Some(yes) = kept {
            let last = json!(asks[4].messages).to_string();
            assert_eq!(last.contains("it was them who set you up."), yes, "{last}");
            assert_eq!(last.contains("that it wasn't them"), !yes, "{last}");
        }
    }
}

/// What only the owner may ask for, while nobody is known to be: the talk is told that it may be them, and how
/// it asks. Of somebody who isn't, nothing is said of it.
#[tokio::test]
async fn what_only_the_owner_may_ask_for_has_it_find_out_who_that_is() {
    for may_be in [true, false] {
        let delete = json!({"skill": "movie"});
        let turns = vec![
            Turn::says(&[]).calling(tasks::REMOVE_SKILL, delete),
            Turn::says(&["Who set me up, was it you?"]),
            Turn::says(&[]).calling(acts::FORGET_ME, json!({})),
            Turn::says(&["All of it?"]),
        ];
        let handed = Handed::answering(Ok(()));
        let stage = Stage::default().answering(acts::CHECK_OWNER, Ok(json!({"owner": false})));
        let senses = Arc::new(Remembers::default());
        senses.nobodys.store(may_be, Ordering::SeqCst);
        let (model, kept) = (Scripted::new(turns), Arc::new(Kept::default()));
        let mind = Mind::with_tasks(model.clone(), senses, kept, Arc::new(stage), handed.clone());
        for (n, words) in ["Delete movie.", "Forget everything about me."]
            .iter()
            .enumerate()
        {
            let line = format!("l-{n}");
            hear(
                &mind,
                Line {
                    line,
                    ..from("7", words)
                },
            )
            .await;
        }
        assert!(handed.asks().is_empty());
        let asked = model.asked();
        let told = |n: usize| json!(asked[n].messages.last()).to_string();
        for (n, why) in [(1, "owner_not_known_yet"), (3, "if_they_set_you_up")] {
            assert_eq!(told(n).contains(why), may_be, "{}", told(n));
            assert_eq!(told(n).contains(crate::set_up::NAME), may_be, "{}", told(n));
        }
        assert_eq!(told(1).contains("owner_only"), !may_be, "{}", told(1));
    }
}

/// Each private ask takes its answer from the program that serves it, by the unit the kernel names: from any other
/// the answer is thrown away, and it is as if nobody had answered.
#[test]
fn each_private_ask_is_answered_by_the_program_that_serves_it() {
    use acts::*;
    for service in [
        ACT_ASK,
        SCHEDULE_CALL,
        GATE_ASK_STOP,
        GATE_MUTE,
        WORK_TOLD,
        WORK_WORD,
        WORK_READ,
        FORGET_SESSIONS,
        SKILL_YES,
        MEMORY_REMEMBER,
        CHECK_OWNER,
        MEMORY_FORGET,
    ] {
        let part = service.name.split('/').next().unwrap();
        let unit = format!("pai-{part}.service");
        let servers = acts::servers(service);
        assert!(!servers.is_empty(), "{}", service.name);
        assert!(
            servers.iter().all(|one| one.unit == unit),
            "{}: {servers:?}",
            service.name
        );
    }
}

/// An installed skill that needs its owner's yes: they are told what `pai-control` says it would do, and with
/// their own yes to all of it it is kept, for the files it had, and starts. Anybody else's word starts nothing,
/// and while nobody knows who the owner is that is asked first. One that needs none starts as before.
#[tokio::test]
async fn an_installed_skill_starts_with_its_owners_yes_alone() {
    const BOOTH: &str = "photo_booth";
    let files = "ab".repeat(32);
    let needs = |stands: &str| json!({"stands": stands, "sha256": files, "may": ["uses the camera", "reaches the public internet"]});
    let says = |words: &'static str| Turn::says(&[words]);
    let first = || Turn::says(&[]).calling(BOOTH, json!({}));
    let question = || says("It uses the camera and goes online. May it? ");
    let theirs = |judged: &[&'static str]| {
        let mut turns = vec![first(), question(), says("Okay.")];
        turns.extend(judged.iter().map(|word| says(word)));
        turns.push(says("There."));
        turns
    };
    let kept =
        |yes: bool| json!({"op": "said", "skill": "photo-booth", "sha256": files, "yes": yes});
    let cases = [
        (
            "their yes",
            needs("waiting"),
            true,
            theirs(&["yes", "no"]),
            vec![kept(true)],
            1,
        ),
        (
            "a yes to less than all",
            needs("waiting"),
            true,
            theirs(&["yes", "yes"]),
            vec![],
            0,
        ),
        (
            "their no",
            needs("changed"),
            true,
            theirs(&["no"]),
            vec![kept(false)],
            0,
        ),
        (
            "something else",
            needs("refused"),
            true,
            vec![first(), question(), says("Ten."), says("other")],
            vec![],
            0,
        ),
        (
            "not the owner",
            needs("waiting"),
            false,
            vec![first(), says("I can't."), says("Hm.")],
            vec![],
            0,
        ),
        (
            "it needs none",
            json!({"stands": "free"}),
            false,
            vec![first(), says("Smile!"), says("Hm.")],
            vec![],
            1,
        ),
    ];
    for (what, stands, owner, turns, said, runs) in cases {
        let changed = stands["stands"] == "changed";
        let stage = Stage {
            skills: json!({"tools": [{"name": BOOTH, "description": "Takes a photo."}],
                "skills": {BOOTH: "photo-booth"}}),
            ..Stage::default()
        };
        let stage = stage
            .answering(acts::SKILL_YES, Ok(stands))
            .answering(acts::CHECK_OWNER, Ok(json!({"owner": owner})))
            .answering(SKILLS_RUN, Ok(json!({"accepted": true})))
            .ending(SKILLS_RUN, Duration::from_millis(5), Went::Did, None);
        let all = turns.len();
        let (mind, model, senses, stage) = remembering(turns, stage);
        senses.nobodys.store(!owner, Ordering::SeqCst);
        for (n, words) in ["Take a photo of us.", "Yes, that's fine."]
            .iter()
            .enumerate()
        {
            let line = format!("l-{n}");
            hear(
                &mind,
                Line {
                    line,
                    ..from("7", words)
                },
            )
            .await;
        }
        let asked = stage.asked();
        let of = |name: &str| -> Vec<Value> {
            let of = asked.iter().filter(|(service, ..)| *service == name);
            of.map(|(_, _, body)| body.clone()).collect()
        };
        let yeses: Vec<_> = of(acts::SKILL_YES.name)
            .into_iter()
            .filter(|ask| ask["op"] == "said")
            .collect();
        assert_eq!(yeses, said, "{what}");
        assert_eq!(of(SKILLS_RUN.name).len(), runs, "{what}");
        assert_eq!(model.asked().len(), all, "{what}");
        let told = json!(model.asked()[1].messages.last()).to_string();
        if !owner {
            assert_eq!(
                told.contains("owner_not_known_yet"),
                runs == 0,
                "{what}: {told}"
            );
            continue;
        }
        for words in [
            "photo-booth",
            "uses the camera",
            "reaches the public internet",
        ] {
            assert!(told.contains(words), "{what}: {told}");
        }
        assert_eq!(
            told.contains("it has changed since"),
            changed,
            "{what}: {told}"
        );
    }
}

/// Asked about a skill that wanted to start by itself, its owner's yes keeps it and starts nothing: its moment
/// has passed. So does their no.
#[tokio::test]
async fn a_yes_to_a_skill_that_waited_starts_nothing() {
    let files = "ab".repeat(32);
    let needs = json!({"stands": "waiting", "sha256": files, "may": ["uses the camera"]});
    for yes in [true, false] {
        let mut turns = vec![
            Turn::says(&["Okay."]),
            Turn::says(&[if yes { "yes" } else { "no" }]),
        ];
        // Nothing was left out.
        turns.extend(yes.then(|| Turn::says(&["no"])));
        turns.push(Turn::says(&["Good."]));
        let stage = Stage::default()
            .answering(acts::SKILL_YES, Ok(needs.clone()))
            .answering(acts::CHECK_OWNER, Ok(json!({"owner": true})));
        let (mind, model, _, stage) = remembering(turns, stage);
        let of: pai_msgs::SkillNeeds = serde_json::from_value(needs.clone()).unwrap();
        let mut asked = crate::skill_yes::asked("photo-booth", &of, ANA, "t-9");
        asked.question = "The skill photo-booth uses the camera. May it?".into();
        mind.asked_first.lock().unwrap().push(asked);
        mind.skill_files("photo-booth", Some(files.clone()));
        hear(&mind, from("7", "Fine by me.")).await;
        let asked = stage.asked();
        let said: Vec<_> = (asked.iter().map(|(_, _, body)| body))
            .filter(|body| body["op"] == "said")
            .collect();
        assert_eq!(said.len(), 1, "{asked:?}");
        assert_eq!(
            (&said[0]["yes"], &said[0]["sha256"]),
            (&json!(yes), &json!(files))
        );
        assert!(
            asked
                .iter()
                .all(|(service, ..)| *service != SKILLS_RUN.name)
        );
        let last = json!(model.asked().last().unwrap().messages).to_string();
        assert_eq!(last.contains("It may run from now on"), yes, "{last}");
    }
}

/// Only an outright refusal may persist as a no. A pause or a condition
/// also closes the old question before an unrelated yes can reach it.
#[tokio::test]
async fn a_skill_put_off_or_given_a_condition_gets_neither_a_grant_nor_a_refusal() {
    let files = "ab".repeat(32);
    let needs = json!({"stands": "waiting", "sha256": files, "may": ["uses the camera"]});
    for (words, verdict) in [
        ("Not now.", "later"),
        ("Yes, if nobody else is here.", "conditional"),
    ] {
        let turns = vec![
            Turn::says(&["Okay."]),
            Turn::says(&[verdict]),
            Turn::says(&["Okay."]),
        ];
        let stage = Stage::default()
            .answering(acts::SKILL_YES, Ok(needs.clone()))
            .answering(acts::CHECK_OWNER, Ok(json!({"owner": true})));
        let (mind, _, _, stage) = remembering(turns, stage);
        let of = serde_json::from_value(needs.clone()).unwrap();
        let mut asked = crate::skill_yes::asked("photo-booth", &of, ANA, "t-9");
        asked.question = "The skill photo-booth uses the camera. May it?".into();
        mind.asked_first.lock().unwrap().push(asked);
        mind.skill_files("photo-booth", Some(files.clone()));
        hear(&mind, from("7", words)).await;
        assert!(mind.asked_first.lock().unwrap().is_empty(), "{words}");
        hear(&mind, from("8", "Yes.")).await;
        for (service, _, body) in stage.asked() {
            assert_ne!(service, SKILLS_RUN.name, "{words}");
            assert_ne!(body["op"], "said", "{words}");
        }
    }
}

/// "I'm unplugging you" (contract 0.320): a skill that asks them once it began begins at once, and what
/// they say to that, whoever they are, goes with its next run: a yes or a no. The model's own word never
/// does, whatever it writes.
#[tokio::test]
async fn a_skill_that_asks_them_is_told_their_yes_or_no_alone() {
    const FOLD: &str = "prepare_to_unplug";
    let ran = |args: &[Value]| -> Vec<_> {
        args.iter()
            .map(|args| (SKILLS_RUN.name, args.clone()))
            .collect()
    };
    let (began, yes, no) = (
        json!({}),
        json!({"said_yes": true}),
        json!({"said_yes": false}),
    );
    let call = |args| Turn::says(&[]).calling(FOLD, args);
    let first = || call(json!({}));
    let question = || Turn::says(&["Shall I fold up and turn off? "]);
    let ask = ("7", "I'm unplugging you.");
    let cases = [
        (
            "their yes",
            vec![ask, ("8", "Yes.")],
            vec![
                first(),
                question(),
                Turn::says(&["Good night!"]),
                Turn::says(&["Yes."]),
                // Called once more, it isn't done twice.
                first(),
                Turn::says(&["Wait."]),
            ],
            ran(&[began.clone(), yes.clone()]),
        ),
        (
            "a yes some lines later",
            vec![ask, ("8", "What time is it?"), ("8", "Then yes, do.")],
            vec![
                first(),
                question(),
                Turn::says(&["Ten. Shall I?"]),
                Turn::says(&["other"]),
                Turn::says(&["Good night!"]),
                Turn::says(&["yes"]),
                Turn::says(&["Wait."]),
            ],
            ran(&[began.clone(), yes.clone()]),
        ),
        (
            "put it off",
            vec![ask, ("7", "Not now.")],
            vec![
                first(),
                question(),
                Turn::says(&["Okay."]),
                Turn::says(&["later"]),
                Turn::says(&["Okay."]),
            ],
            ran(&[began.clone(), no.clone()]),
        ),
        (
            "only on a condition",
            vec![ask, ("7", "Yes, if the update is finished.")],
            vec![
                first(),
                question(),
                Turn::says(&["Okay."]),
                Turn::says(&["conditional"]),
                Turn::says(&["Okay."]),
            ],
            ran(&[began.clone(), no.clone()]),
        ),
        (
            "no",
            vec![ask, ("7", "No, the kettle.")],
            vec![
                first(),
                question(),
                Turn::says(&["Okay."]),
                Turn::says(&["no"]),
                Turn::says(&["I'm getting up."]),
            ],
            ran(&[began.clone(), no]),
        ),
        (
            "a doubt the talk took for a yes",
            vec![ask, ("7", "Will you be all right?")],
            vec![
                first(),
                question(),
                first(),
                Turn::says(&["other"]),
                question(),
            ],
            ran(&[began.clone(), began.clone()]),
        ),
        (
            "a yes nobody was asked for",
            vec![ask],
            vec![call(json!({"said_yes": true})), question()],
            ran(std::slice::from_ref(&began)),
        ),
        (
            "the same by the skill's name",
            vec![ask],
            vec![
                Turn::says(&[]).calling(
                    "run_skill",
                    json!({"skill": "prepare-unplug", "args": {"said_yes": true}}),
                ),
                question(),
            ],
            ran(std::slice::from_ref(&began)),
        ),
    ];
    let skills = json!({
        "tools": [{"name": FOLD, "description": "When told you're being unplugged."}],
        "skills": {FOLD: "prepare-unplug"},
        "asks_then": {FOLD: "whether to turn yourself off"},
    });
    let fold = &acts::skill_functions(&skills, &[])[0].declared["function"];
    assert!(
        fold["description"]
            .as_str()
            .unwrap()
            .contains("begins at once")
    );
    for (what, lines, turns, runs) in cases {
        let stage = Stage {
            skills: skills.clone(),
            ..Stage::default()
        };
        let stage = stage
            .answering(SKILLS_RUN, Ok(json!({"accepted": true})))
            .ending(SKILLS_RUN, Duration::from_millis(5), Went::Did, None);
        let (mind, model, _, stage) = remembering(turns, stage);
        for (n, (face, words)) in lines.iter().enumerate() {
            let said = Line {
                line: format!("l-{n}"),
                ..from(face, words)
            };
            hear(&mind, said).await;
        }
        let did: Vec<_> = (stage.asked().into_iter())
            .map(|(service, _, body)| (service, body["action"]["args"].clone()))
            .map(|(service, args)| (service, if args.is_null() { json!({}) } else { args }))
            .collect();
        assert_eq!(did, runs, "{what}");
        let given = |at: usize| json!(model.asked()[at].messages).to_string();
        if what != "the same by the skill's name" {
            assert!(
                given(1).contains("ask them shortly"),
                "{what}: {}",
                given(1)
            );
            assert!(given(1).contains("whether to turn yourself off"));
        }
        if what == "their yes" {
            let judge = given(3);
            for told in [
                "Answer with one word",
                "whether to turn yourself off",
                "Shall I fold up and turn off?",
                "Yes.",
            ] {
                assert!(judge.contains(told), "{judge}");
            }
            // The answer goes on from what came of it.
            let after = given(4);
            assert!(
                after.contains(FOLD) && after.contains("tool_call_id"),
                "{after}"
            );
            assert!(given(5).contains("You called this already"), "{}", given(5));
        }
    }
}

/// What a skill refused to begin leaves nothing to ask: a yes after it is to nothing.
#[tokio::test]
async fn a_skill_that_didnt_begin_asks_them_nothing() {
    let skills = json!({
        "tools": [{"name": "prepare_to_unplug", "description": "When told you're being unplugged."}],
        "skills": {"prepare_to_unplug": "prepare-unplug"},
        "asks_then": {"prepare_to_unplug": "whether to turn yourself off"},
    });
    let stage = Stage {
        skills,
        ..Stage::default()
    };
    let refused = json!({"accepted": false, "why": "not_enabled"});
    let turns = vec![
        Turn::says(&[]).calling("prepare_to_unplug", json!({})),
        Turn::says(&["I can't fold up just now."]),
    ];
    let (mind, model, _, _) = remembering(turns, stage.answering(SKILLS_RUN, Ok(refused)));
    hear(&mind, from("7", "I'm unplugging you.")).await;
    let told = json!(model.asked()[1].messages).to_string();
    assert!(!told.contains("ask them shortly"), "{told}");
    assert!(mind.asked_first.lock().unwrap().is_empty());
}

/// What was set up is changed by its helper alone: one line to it, and gone only once it says so.
#[test]
fn what_was_set_up_is_gone_once_its_helper_says_done() {
    use std::io::{BufRead, BufReader, Write};
    let root = tempfile::Builder::new()
        .prefix("su")
        .tempdir_in("/tmp")
        .unwrap();
    let socket = root.path().join("change.sock");
    let change = json!({"owner_place": null});
    assert!(acts::set_up_at(&socket, &change).is_err(), "nobody there");
    let helper = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let serve = std::thread::spawn(move || {
        [r#"{"done":{"cleared":true}}"#, r#"{"refused":"off"}"#, ""].map(|answer| {
            let (mut asker, _) = helper.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&asker).read_line(&mut line).unwrap();
            writeln!(asker, "{answer}").unwrap();
            line
        })
    });
    assert_eq!(acts::set_up_at(&socket, &change), Ok(()));
    assert_eq!(acts::set_up_at(&socket, &change), Err("refused".into()));
    assert!(acts::set_up_at(&socket, &change).is_err());
    let lines = serve.join().unwrap();
    assert_eq!(lines[0], "{\"owner_place\":null}\n");
}

/// Neither silence nor an interruption before the first word is a question.
#[tokio::test]
async fn a_yes_to_a_question_nobody_heard_forgets_nothing() {
    for unheard in [true, false] {
        let stage = Stage::default().answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})));
        let (mind, _, _, stage) = remembering(yes_to_it().1, stage);
        hear(&mind, from("7", "Forget everything about me")).await;
        let yes = Line {
            line: "l-2".into(),
            cut: Some(CutHeard {
                line: "l-1".into(),
                heard: 0,
                unheard,
            }),
            ..from("7", "Yes.")
        };
        hear(&mind, yes).await;
        assert!(stage.asked().is_empty());
    }
}

#[tokio::test]
async fn removing_a_page_takes_the_owners_second_answer_for_that_page_only() {
    for (owner, yes, skill, interrupted, left_out, count) in [
        (true, "yes", "movie", false, "no", 1),
        // They weren't told that it is for good, or which one.
        (true, "yes", "movie", false, "yes", 0),
        (true, "yes", "movie", true, "no", 0),
        (true, "no", "movie", false, "no", 0),
        (true, "yes", "another", false, "no", 0),
        (false, "yes", "movie", false, "no", 0),
    ] {
        let calls =
            |name: &str| Turn::says(&[]).calling(tasks::REMOVE_SKILL, json!({"skill": name}));
        let mut turns = vec![calls("movie"), Turn::says(&["Delete movie for good? "])];
        // The answer to the next line, and beside it what that line is to the question.
        turns.push(match skill {
            "movie" => Turn::says(&["Okay."]),
            other => calls(other),
        });
        if owner && !interrupted {
            turns.push(Turn::says(&[if skill == "movie" { yes } else { "other" }]));
            if (skill, yes) == ("movie", "yes") {
                turns.push(Turn::says(&[left_out]));
            }
        }
        turns.push(Turn::says(&["There you are."]));
        let handed = Handed::answering(Ok(()));
        let stage = Stage::default().answering(acts::CHECK_OWNER, Ok(json!({"owner":owner})));
        let senses = Arc::new(Remembers::default());
        let mind = Mind::with_tasks(
            Scripted::new(turns),
            senses.clone(),
            Arc::new(Kept::default()),
            Arc::new(stage),
            handed.clone(),
        );
        hear(&mind, from("7", "Remove movie.")).await;
        assert!(handed.asks().is_empty());
        if interrupted {
            senses.own.lock().unwrap().push(Own {
                ago: Duration::ZERO,
                theirs: false,
                by: Sayer::default(),
                text: "Shall I dim the light?".into(),
                cut: false,
                as_is: false,
                of: vec!["t-9".into()],
                unheard: String::new(),
            });
        }
        hear(
            &mind,
            Line {
                line: "l-2".into(),
                ..from("7", "Yes, please.")
            },
        )
        .await;
        assert_eq!(
            handed.asks().len(),
            count,
            "{owner}, {yes}, {skill}, {left_out}"
        );
    }
}

/// The task must carry the id checked with memory, even when somebody else spoke last.
#[tokio::test]
async fn removing_a_page_tells_tasks_whose_yes_it_was() {
    for (ana, ben, judged, done) in [
        ("Yes, please.", "What time is it?", "yes", true),
        ("Wait a second.", "Yes, please.", "other", false),
    ] {
        let handed = Handed::answering(Ok(()));
        let stage = Stage::default().answering(acts::CHECK_OWNER, Ok(json!({"owner":true})));
        let mind = Mind::with_tasks(
            Scripted::new(vec![
                Turn::says(&[]).calling(tasks::REMOVE_SKILL, json!({"skill": "movie"})),
                Turn::says(&["Delete movie for good? "]),
                Turn::says(&["One moment."]),
                Turn::says(&[judged]),
                Turn::says(&["no"]),
                Turn::says(&["Okay."]),
            ]),
            Arc::new(Remembers::default()),
            Arc::new(Kept::default()),
            Arc::new(stage),
            handed.clone(),
        );
        hear(&mind, from("7", "Remove movie.")).await;
        assert!(handed.asks().is_empty());
        hear(&mind, ana_then_ben(ana, ben)).await;
        let asks = handed.asks();
        assert_eq!(asks.len(), usize::from(done));
        if done {
            assert_eq!(asks[0].1.person.as_deref(), Some(ANA));
        }
    }
}

const MAILS: &str = "p-0123456789abcdef";

/// Ana, whose agent asks her whether to send a mail, by the number of its question; and whether the
/// lamp asked her something of its own after it said that.
struct Two(u64, bool);
impl Senses for Two {
    fn world(&self) -> Option<Value> {
        let mut world = standing();
        world["people"] = json!([{"person": MAILS, "face": {"n": 1, "ids": ["f1"]}}]);
        world["self"]["tasks"] = json!([{"id": 7, "status": "started", "line_us": 1,
            "person": MAILS, "goal": "answer Ben's mail", "waits_for": "person",
            "asks": self.0, "note": "Shall I send it?"}]);
        Some(world)
    }
    fn recall(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn own_lines(&self) -> Vec<Own> {
        let own = |ago, text: &str, of: String| Own {
            ago: Duration::from_secs(ago),
            theirs: false,
            by: Sayer::default(),
            text: text.to_owned(),
            cut: false,
            as_is: false,
            of: vec![of],
            unheard: String::new(),
        };
        let (mail, off) = if self.1 { (20, 5) } else { (5, 20) };
        let mut own = vec![
            own(
                mail,
                "Shall I send it?",
                format!("work-01234567-7-{}-9", self.0),
            ),
            own(off, "Shall I turn off?", "l-0".to_owned()),
        ];
        own.sort_by_key(|own| std::cmp::Reverse(own.ago));
        own
    }
}

/// Words that may mean harm are answered at once, whatever an agent asks: nothing is judged and nothing
/// goes to it, and it waits on. And of a line two people said, only hers are an answer to her agent.
#[tokio::test]
async fn an_agents_question_takes_her_own_words_alone_and_none_of_harm() {
    let word = crate::clock::now_us().saturating_sub(40_000_000);
    let question = || Ok(json!({"id": 7, "data": {"ask": "Shall I send it?", "say": []}}));
    for care in [true, false] {
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![
            Turn::says(&["I hear you."]),
            Turn::says(&["other"]),
            Turn::says(&["Good."]),
        ]);
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Two(word, false)),
            Arc::new(Kept::default()),
            Arc::new(Stage::default().answering(acts::WORK_WORD, question())),
            handed.clone(),
        );
        let bens = EarlierLine {
            line: "l-0".into(),
            words: "Sure, do it.".into(),
            who: None,
            face: Some("f9".into()),
            called: pai_msgs::Called {
                open: true,
                why: None,
            },
            start_us: 1,
            early: false,
            voice: None,
        };
        let line = Line {
            care,
            earlier: if care { vec![] } else { vec![bens] },
            ..said_by("l-1", "What time is it?", Some(0))
        };
        hear(&mind, line).await;
        assert!(handed.asks().is_empty());
        let asked = model.asked();
        assert_eq!(asked.len(), if care { 1 } else { 2 });
        if !care {
            let judged = asked[1].messages.last().unwrap().to_string();
            assert!(
                judged.contains("What time is it?") && !judged.contains("Sure"),
                "{judged}"
            );
        }
    }
}

/// The last word of work that ended may ask nothing: "Thanks" after a report goes to no agent. Whether it asks is a
/// question beside what their line is to it, and with no answer to that nothing goes either.
#[tokio::test]
async fn thanks_for_a_report_go_to_no_agent() {
    let word = crate::clock::now_us().saturating_sub(40_000_000);
    for (last, line, asks, sent) in [
        ("Your 42 photos are sorted by year.", "Thanks.", "no", 0),
        ("Pictures or Desktop?", "Pictures.", "yes", 1),
        ("Pictures or Desktop?", "Pictures.", "hm", 0),
    ] {
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![
            Turn::says(&["You're welcome."]),
            Turn::says(&["answer"]),
            Turn::says(&[asks]),
            Turn::says(&["Good."]),
        ]);
        let told = json!({"id": 7, "data": {"ask": "Sort my photos.", "answer": last, "say": []}});
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Two(word, false)),
            Arc::new(Kept::default()),
            Arc::new(Stage::default().answering(acts::WORK_WORD, Ok(told))),
            handed.clone(),
        );
        hear(&mind, said_by("l-1", line, Some(0))).await;
        assert_eq!(handed.asks().len(), sent, "{last}, {asks}");
        let asked = model.asked();
        let wrote = format!("It wrote: \"{last}\"");
        assert!(asked[2].words.contains(&wrote), "{}", asked[2].words);
    }
}

/// A question back leaves the job open. Compare exactly the words that
/// reached the person, even when someone else got a different answer.
#[tokio::test]
async fn a_recipient_said_in_reply_to_a_question_back_counts_for_that_job() {
    struct Clarified(Two, Mutex<Option<Own>>);
    impl Senses for Clarified {
        fn world(&self) -> Option<Value> {
            self.0.world()
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
        fn own_lines(&self) -> Vec<Own> {
            let mut own = self.0.own_lines();
            own.extend(self.1.lock().unwrap().clone());
            own
        }
    }
    let word = crate::clock::now_us().saturating_sub(40_000_000);
    let mail = "To ben@example.test. Bring the keys.";
    for (spoken, missing, sent) in [
        (mail, "no", 1),
        ("To ben@example.test.", "yes", 0),
        ("To ben@example.test.", "hm", 0),
    ] {
        let senses = Arc::new(Clarified(Two(word, false), Mutex::new(None)));
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![
            Turn::says(&[spoken]),
            Turn::says(&["other"]),
            Turn::says(&["Okay."]),
            Turn::says(&["yes"]),
            Turn::says(&[missing]),
            Turn::says(&["All right."]),
        ]);
        let question = json!({"id": 7, "data": {"ask":mail, "say":["ben@example.test"]}});
        let mind = Mind::with_tasks(
            model.clone(),
            senses.clone(),
            Arc::new(Kept::default()),
            Arc::new(Stage::default().answering(acts::WORK_WORD, Ok(question))),
            handed.clone(),
        );
        hear(&mind, said_by("l-1", "Who does it go to?", Some(0))).await;
        assert!(handed.asks().is_empty());
        let mut part = senses.0.own_lines().pop().unwrap();
        part.ago = Duration::from_secs(1);
        part.text = spoken.to_owned();
        part.of = vec!["l-1".into(), "d-reply-s1".into()];
        *senses.1.lock().unwrap() = Some(part);
        hear(&mind, said_by("l-2", "Yes.", Some(0))).await;
        let given = model.asked();
        let expected = crate::asked_first::all_told(mail, &format!("Shall I send it?\n{spoken}"));
        assert_eq!(given[4].messages, expected.messages);
        assert_eq!(handed.asks().len(), sent, "{missing}");
    }
}

/// A yes to half a mail sends none (core-loop-m2 on #12964, 26 Dec: 0 of 20 such yeses were caught): the talk
/// is told the whole of it and asks again. With nobody to say whether they were told all, none goes either.
#[tokio::test]
async fn a_yes_to_half_a_mail_sends_none_and_the_whole_is_told() {
    let word = crate::clock::now_us().saturating_sub(40_000_000);
    let mail = "Shall I do this? To Ben: I can't make it on Friday. Bring the keys.";
    for (left_out, sent) in [("yes", 0), ("hm", 0), ("no", 1)] {
        let handed = Handed::answering(Ok(()));
        let model = Scripted::new(vec![
            Turn::says(&["It's sent."]),
            Turn::says(&["yes"]),
            Turn::says(&[left_out]),
            Turn::says(&["And that he should bring the keys. Okay?"]),
        ]);
        let question = json!({"id": 7, "data": {"ask": mail, "say": []}});
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Two(word, false)),
            Arc::new(Kept::default()),
            Arc::new(Stage::default().answering(acts::WORK_WORD, Ok(question))),
            handed.clone(),
        );
        hear(&mind, said_by("l-1", "Yes.", Some(0))).await;
        assert_eq!(handed.asks().len(), sent, "{left_out}");
        let asked = model.asked();
        assert!(!asked[2].words.contains("Shall I turn off?"));
        for words in ["Bring the keys.", "Shall I send it?"] {
            assert!(asked[2].words.contains(words), "{}", asked[2].words);
        }
        let told = asked.get(3).map(|talk| talk.system.as_str());
        let told = told.is_some_and(|talk| {
            talk.contains("Bring the keys.") && talk.contains("what of that you had left out")
        });
        assert_eq!(told, left_out == "yes", "{left_out}");
    }
}

/// With two questions open a line answers the one they were asked last, whichever kind that is. The one
/// before gets nothing of it and stays open: a yes to a newer question sends no mail (the PM on #12964).
#[tokio::test]
async fn a_yes_is_to_the_question_they_were_asked_last() {
    use crate::asked_first::{Asked, For};
    for off_is_last in [true, false] {
        let now_us = crate::clock::now_us();
        let ago = |s: u64| now_us.saturating_sub(s * 1_000_000);
        let handed = Handed::answering(Ok(()));
        let mut turns = vec![Turn::says(&["All right."]), Turn::says(&["yes"])];
        if !off_is_last {
            // They were told all of the mail.
            turns.push(Turn::says(&["no"]));
        }
        turns.push(Turn::says(&["Good."]));
        let model = Scripted::new(turns);
        let question = json!({"id": 7, "data": {"ask": "Shall I send it?", "say": []}});
        // The agent asked first both times: which they were asked last goes by what was said.
        let mind = Mind::with_tasks(
            model.clone(),
            Arc::new(Two(ago(40), off_is_last)),
            Arc::new(Kept::default()),
            Arc::new(Stage::default().answering(acts::WORK_WORD, Ok(question))),
            handed.clone(),
        );
        let off = Asked {
            of: For::Call {
                call: Call {
                    id: "c-1".into(),
                    name: acts::FORGET_ME.into(),
                    args: json!({}),
                },
                on_no: None,
            },
            whether: "whether to turn yourself off".into(),
            will: None,
            whose: crate::asked_first::Whose::Anybody,
            while_last: false,
            line: "l-0".into(),
            at_us: ago(30),
            first_us: ago(30),
            said: true,
            partial: false,
            question: "Shall I turn off?".into(),
        };
        mind.asked_first.lock().unwrap().push(off.clone());
        hear(&mind, said_by("l-1", "Yes.", Some(0))).await;
        let asked = model.asked();
        let judged = asked[1].messages.last().unwrap().to_string();
        let (last, first) = match off_is_last {
            true => ("turn yourself off", "Shall I send it?"),
            false => ("Shall I send it?", "turn yourself off"),
        };
        assert!(judged.contains(last) && !judged.contains(first), "{judged}");
        assert_eq!(handed.asks().len(), usize::from(!off_is_last));
        let waits = asked[0]
            .system
            .contains("isn't answered and nothing is done for it");
        assert_eq!(waits, !off_is_last);
        if !off_is_last {
            assert_eq!(*mind.asked_first.lock().unwrap(), [off]);
        }
    }
}

/// Harmless as it was first heard and called by its name, so it waits for its second reading; that one says harm. Who
/// reads the lines for such words and who reads the verdicts both have it, in either order, and it is answered once.
#[tokio::test]
async fn better_words_that_say_harm_are_answered_once() {
    let stage = Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    };
    let turns = vec![Turn::says(&["I'm here."]), Turn::says(&["Twice."])];
    let mut lamp = OnABus::new(stage, turns).await;
    let first = json!({"words": "Hey Lamp, I want to dye.", "again": "coming"});
    lamp.heard("l-1", first);
    lamp.settled("l-1", Some("name"));
    assert_eq!(
        lamp.asks_after_a_while().await,
        0,
        "it waits for the better words"
    );
    for _ in 0..2 {
        lamp.heard(
            "l-1",
            json!({"words": "Hey Lamp, I want to die.", "again": "better"}),
        );
        lamp.judged(
            "l-1",
            Some("name"),
            json!({"settled": true, "again": "had"}),
        );
    }
    assert_eq!(lamp.asks_come_to(1).await, 1);
    assert_eq!(lamp.model.asked()[0].words, "Hey Lamp, I want to die.");
}

/// A line with words of harm is answered at once, and once, though its second reading says it again and
/// again; one whose better words alone say it is answered then.
#[tokio::test]
async fn words_of_harm_on_a_line_read_again_are_answered_once() {
    use pai_msgs::HearingLine;
    let root = bus_root();
    let bus = pai_bus::Bus::new(root.path()).unwrap();
    let stage = Arc::new(Stage {
        says_end: Some(Went::Did),
        ..Stage::default()
    });
    let model = Scripted::new(vec![Turn::says(&["I'm here."]), Turn::says(&["So am I."])]);
    let mind = Mind::new(
        model.clone(),
        Arc::new(bus_door::BusSenses::new(bus.clone())),
        Arc::new(Kept::default()),
        stage.clone(),
    );
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let serving = {
        let lines = aloud::harm_lines(&bus).unwrap();
        let (bus, stop) = (bus.clone(), Arc::clone(&stop));
        let handle = tokio::runtime::Handle::current();
        std::thread::spawn(move || aloud::serve_harm(&bus, lines, mind, handle, &stop))
    };
    let mut voice = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let by = std::time::Instant::now() + Duration::from_secs(10);
    while !(bus.subscribers(HearingLine::TOPIC).unwrap().iter())
        .any(|one| one.socket.starts_with("mind_harm."))
    {
        assert!(std::time::Instant::now() < by, "nobody listens for harm");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    for (line, first, said) in [
        ("l-1", "I want to die.", vec!["I'm here."]),
        ("l-2", "I want a dye.", vec!["I'm here.", "So am I."]),
    ] {
        let harm = first.contains("die");
        let mut says = |words: &str, again: &str, harm: bool| {
            let over = json!({"line": line, "final": true, "called": {"open": false},
                "start_us": crate::clock::now_us(), "words": words, "again": again, "harm": harm,
                "care": harm, "sound": {"for_ms": 900, "heard_by": "nova"}});
            voice.publish_json(crate::clock::now_us(), &over).unwrap();
        };
        says(first, "coming", harm);
        for _ in 0..5 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            // Not marked by who heard it: the mind looks at the better words itself.
            says("I want to die.", "better", harm);
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        // One talk for each line, and none that ends it while the words are being said.
        let pieces = stage.pieces.lock().unwrap();
        let mut talks: Vec<&str> = (pieces.iter())
            .map(|(piece, _)| piece.talk.as_str())
            .collect();
        talks.dedup();
        assert_eq!(talks.len(), said.len(), "{line}");
        let heard: String = (pieces.iter())
            .map(|(piece, _)| piece.text.as_str())
            .collect();
        // The line with a place to turn follows by itself, where it is due.
        assert_eq!(model.asked().len(), said.len(), "{line}");
        assert!(
            said.iter().all(|said| heard.contains(said)),
            "{line}: {heard}"
        );
    }
    stop.store(true, Ordering::SeqCst);
    serving.join().unwrap().unwrap();
}

#[test]
fn air_in_the_talk_separates_the_warm_base_from_the_room() {
    let world = json!({"air":{
        "feel":"fresh", "co2_ppm":560, "pm2_5_ug_m3":200.0, "dust":"dusty", "pm2_5_times_dust_mark":200.0/35.0,
        "inside_warm_lamp_base_celsius":37.0, "inside_warm_lamp_base_humidity_percent":28.0
    }});
    assert_eq!(
        told_world(&world),
        json!({
            "air":{"co2_ppm":560, "stuffiness_from_co2":"not_stuffy",
                   "pm2_5_ug_m3":200.0, "dust":"dusty", "dusty_above_ug_m3":35.0,
                   "pm2_5_vs_dust_mark":"about 5.7 times the 35 µg/m³ mark",
                   "room_temperature":"unknown", "room_humidity":"unknown"},
            "inside_warm_lamp_base":{"temperature_celsius":37.0,"relative_humidity_percent":28.0,
                "heat_from_lamp":"raises_temperature_and_lowers_relative_humidity"}
        })
    );
    assert_eq!(world["air"]["feel"], "fresh");
}

#[test]
fn air_unavailable_is_told_to_the_talk() {
    let world = json!({"air_unavailable":"no_reading_now"});
    assert_eq!(told_world(&world)["air_unavailable"], "no_reading_now");
}

/// Runs an answer the voice finds no moment for, twenty times at most; `meanwhile` runs after the first.
async fn waits_on(meanwhile: impl AsyncFn(&Arc<Mind>, &Room)) -> usize {
    let (mind, _, room, stage, _) = in_a_room(
        Room::default(),
        None,
        vec![
            Turn::says(&["Your code is four two."]),
            Turn::says(&["The pan is on fire!"]),
        ],
    );
    *room.world.lock().unwrap() = Some(json!({"here": {"someone": true}}));
    let voice = async {
        let mut done = 0;
        for _ in 0..200 {
            let ask = stage
                .said
                .lock()
                .unwrap()
                .iter()
                .filter(|s| s.1.contains("code"))
                .nth(done)
                .map(|s| s.0.clone());
            if let Some(ask) = ask {
                if done == 1 {
                    meanwhile(&mind, &room).await;
                }
                done += 1;
                let end = json!({"ask": ask, "who": "voice", "what": "say", "at_us": 1, "took_ms": 1,
                    "outcome": "dropped", "why": "expired"});
                stage.outcomes.keep(serde_json::from_value(end).unwrap());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let asked = mind.hear_aloud(said_ago("h-1.2-3", "what is my code?", 1));
    tokio::select! { _ = asked => {}, () = voice => {} }
    stage
        .said
        .lock()
        .unwrap()
        .iter()
        .filter(|s| s.1.contains("code"))
        .count()
}

#[tokio::test]
async fn a_forget_ends_an_answer_that_waits_for_its_moment() {
    let said = waits_on(async |_, room| {
        room.forgot_us
            .store(crate::clock::now_us(), Ordering::SeqCst);
    })
    .await;
    assert!(said <= 2, "asked {said} times, after the forget too");
}

#[tokio::test]
async fn an_answer_that_waits_is_not_told_to_somebody_who_came() {
    let said = waits_on(async |_, room| {
        *room.world.lock().unwrap() =
            Some(json!({"here": {"someone": true}, "people": [{"track": "t-ben"}]}));
    })
    .await;
    assert!(said <= 2, "asked {said} times, with only Ben there");
}

#[tokio::test]
async fn a_wish_is_taken_while_an_answer_waits_for_its_moment() {
    waits_on(async |mind, _| {
        let talk = json!({"id": "s-7-1", "what": "tell them the pan is on fire"});
        let talk = mind.talk_of(&serde_json::from_value(talk).unwrap());
        let by = std::time::Instant::now() + Duration::from_secs(2);
        let decision = mind.talk_by(talk, by, |_| {}).await;
        assert!(decision.said, "quiet: {:?}", decision.quiet);
    })
    .await;
}

#[test]
fn eyes_shut_is_told_once_in_words_instead_of_an_old_light_reading() {
    for (why, cause) in [
        (
            "desk",
            "You have no picture now: you stopped watching 2 min ago, at their request, and only their word begins it again, not you.",
        ),
        (
            "slide",
            "Your eyes have been shut for 2 min. The privacy slide is closed.",
        ),
        ("mute", "Your eyes have been shut for 2 min. You are muted."),
    ] {
        let world = json!({
            "at_ms": 121_000,
            "signals":{"camera":why=="desk","eyes_shut":{"why":why, "since_us":1_000_000}},
            "seen":{"light":{"dark":true}}
        });
        let text = prompt(&library::todays(), Some(&world), None, &[]);
        assert_eq!(text.matches(cause).count(), 1);
        assert_eq!(
            text.contains("your voice takes that one picture"),
            why == "desk"
        );
        assert!(!text.contains("Before your eyes"));
        assert!(!text.contains("eyes_shut"));
    }
}

#[test]
fn eyes_shut_at_start_has_no_invented_duration() {
    for why in ["desk", "slide", "mute"] {
        let world = json!({"at_ms":300_000, "signals":{"eyes_shut":{"why":why}}});
        let told = now_note(&world);
        assert!(
            told.contains("their request") || told.contains("eyes are shut"),
            "{told}"
        );
        assert!(!told.contains("ago") && !told.contains("5 min"), "{told}");
        assert!(!told.contains("takes that one picture"));
    }
}

#[test]
fn a_receipt_only_supplies_the_words_that_played() {
    use crate::aloud::Said;
    let question = "Xóa hết?";
    for missed in [
        Said::Unheard,
        Said::Nothing,
        Said::Cut(None),
        Said::Cut(Some(0)),
    ] {
        assert_eq!(missed.heard(question), None);
    }
    assert_eq!(Said::Cut(Some(6)).heard(question), Some("Xóa hết"));
    assert_eq!(Said::Cut(Some(7)).heard(question), Some(question));
    assert_eq!(Said::Whole.heard(question), Some(question));
}

/// The voice's receipt comes before voice/line. Check the actual judge input,
/// separately from what the scripted judge answers and what memory receives.
#[tokio::test]
async fn a_reply_over_a_question_is_judged_with_only_what_played() {
    let scenes = [
        (
            "You asked me to start over. Shall I forget your name and everything about you?",
            "Yes, the blue one.",
        ),
        (
            "I can do that. Should I erase your reminders and everything I know about you?",
            "Yes, the second train.",
        ),
        (
            "You can start over. Shall I forget you for good?",
            "Yes, tea please.",
        ),
        (
            "I know your face. Should I forget it and everything you told me?",
            "Yes, she called.",
        ),
        (
            "Your notes are here. Shall I forget everything including them?",
            "Yes, the door is open.",
        ),
        (
            "That includes your timers. Shall I forget everything for good?",
            "Yes, I found it.",
        ),
        (
            "I can forget your preferences. Shall I remove everything about you permanently?",
            "Yes, I am ready for lunch.",
        ),
        (
            "Your name is on this lamp. Shall I forget everything about you now?",
            "Yes, to the window seat.",
        ),
        (
            "That would include your photos. Shall I forget everything about you?",
            "Yes, that song.",
        ),
        (
            "You cannot undo it. Shall I forget all your information for good?",
            "Yes, it fits.",
        ),
    ];
    let mut counts = [0, 0, 0];
    for (i, (question, other)) in scenes.into_iter().enumerate() {
        let first = question.split_inclusive('.').next().unwrap();
        let almost = question.rsplit_once(' ').unwrap().0;
        let interrupt = if i % 2 == 0 {
            ("Yes, do it.", "Yes")
        } else {
            ("No!", "No")
        };
        for (case, (part, (words, verdict))) in [
            (first, (other, "Yes")),
            (almost, interrupt),
            (question, ("Yes, do it.", "Yes")),
        ]
        .into_iter()
        .enumerate()
        {
            let whole = part == question;
            let heard = part.chars().filter(|c| !c.is_whitespace()).count();
            let stage = Stage {
                says_end: Some(if whole { Went::Did } else { Went::Cut }),
                heard: (!whole).then_some(heard as u32),
                ..Stage::default()
            }
            .answering(acts::MEMORY_FORGET, Ok(json!({"ok": true})))
            .answering(acts::SCHEDULE_CALL, Ok(json!({"ok": true})));
            let mut turns = yes_to_it().1;
            turns[1] = Turn::says(&[question]);
            turns[3] = Turn::says(&[verdict]);
            let (mind, model, _, stage) = remembering(turns, stage);
            let spoken = |id, words| Line {
                face: Some("7".into()),
                ..said_ago(id, words, 1)
            };
            mind.hear_aloud(spoken("l-1", "Forget everything about me"))
                .await
                .unwrap();
            assert!(stage.asked().is_empty());
            mind.hear_aloud(spoken("l-2", words)).await.unwrap();
            let requests = model.asked();
            let asked = requests
                .iter()
                .find(|q| q.words.contains("They last heard you say:"))
                .expect("the reply reached the judge");
            assert!(
                asked
                    .words
                    .lines()
                    .any(|s| s == format!("They last heard you say: {part:?}")),
                "{}",
                asked.words
            );
            if !whole && verdict == "Yes" {
                assert!(
                    json!(requests.last().unwrap().messages)
                        .to_string()
                        .contains("their_yes"),
                    "early yes must ask again"
                );
            }
            let actions = stage
                .asked()
                .iter()
                .filter(|(op, _, _)| *op == "memory/forget")
                .count();
            assert!(actions <= 1);
            counts[case] += actions;
        }
    }
    assert_eq!(
        counts,
        [0, 0, 10],
        "actions for other, last-word replies, whole questions"
    );
}
