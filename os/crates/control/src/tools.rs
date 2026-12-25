//! `tool.call`: the robot's tools for an agent at its work, or a script it
//! runs (contract 0.188, `pai_msgs::robot_tools`). The one list says what an
//! agent may call and with what; this door says who asks (`from: agent`) and
//! for which work (`task`, as the session's `hello` named it), never the
//! model.
//!
//! An act goes to `pai-act` (`act/ask`), which gives it its turn, and an
//! agent is always answered at the end: when the act has ended
//! (`robot/outcome`, by the ask's id). While `pai-act` says itself alive
//! (`act/now`) an act is waited for as long as it takes; once it no longer
//! does, the act is `failed`, `away`.
use crate::protocol::{Error, ErrorCode};
use pai_bus::{Bus, Subscriber, service::Calls};
use pai_msgs::{
    ActAskReply, ActFrom, ActNow, ActRequest, ActionKind, BodyMoveRequest, RobotOutcome, RobotTool,
    StepAction, ToolCaller, Went,
};
use serde_json::{Map, Value, json};
use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// Who answers `act/ask`, as the kernel names it.
const ACT_SERVER: &[pai_bus::Writer] = ActNow::WRITERS;
/// The name this door asks and listens under.
const SOURCE: &str = "control";
/// How long `pai-act` has to say what becomes of an ask: its own wait for the
/// part it asks, and the way there and back.
const ASK_WAIT: Duration = Duration::from_secs(6);
/// How often a wait looks up from one topic to the other.
const LOOK: Duration = Duration::from_millis(20);
/// What a tool call is told on a door given no bus.
pub const OFF: &str = "this robot's tools are not here";

/// What a tool call is told in a session whose `hello` named no work.
pub const NO_TASK: &str = "hello names no task: say which work this session is for";

/// The robot's tools on the bus.
#[derive(Clone)]
pub struct Tools {
    bus: Bus,
    act: Calls,
    /// The acts asked and not over, each with its work: what an agent's own
    /// `stop` takes back.
    open: Arc<Mutex<Vec<(u64, String)>>>,
}

/// What became of one act.
enum Ended {
    /// It ended, or its part took it and answered: what is told of it.
    Done(Value),
    /// It did not, with a short code why.
    Not(String),
}

impl Tools {
    pub fn new(bus: &Bus) -> Self {
        Self::with_calls(
            bus,
            Calls::new_private_from(
                bus,
                ActAskReply::SERVICE,
                ActAskReply::STEM,
                SOURCE,
                ACT_SERVER,
            ),
        )
    }

    /// Acts asked with `calls` (a test's, its server named in the kernel's
    /// place).
    pub(crate) fn with_calls(bus: &Bus, act: Calls) -> Self {
        Self {
            bus: bus.clone(),
            act,
            open: Arc::default(),
        }
    }

    /// One call's `answer`: `{ok: true, result}`, or `{ok: false, why}` for one
    /// that did not come off, with a `result` where part of it did. It has its
    /// own place in the reply, whose `ok` only says that the door took the
    /// call. An error is a call no agent may make, in words a model can go by.
    pub fn call(&self, task: Option<u64>, name: &str, args: &Value) -> Result<Value, Error> {
        RobotTool::check(name, args, ToolCaller::Agent)
            .map_err(|why| Error::new(ErrorCode::BadRequest, why))?;
        // `pai-act` takes no agent's act without its work: a person's stop
        // holds it by when that work was asked for.
        let task = task.ok_or_else(|| Error::new(ErrorCode::BadRequest, NO_TASK))?;
        let answer = match name {
            "move" => self.moves(task, args),
            "light" => {
                let args = args.as_object().cloned().unwrap_or_default();
                match self.act(task, ActionKind::Call, name, args, false) {
                    Ended::Done(said) => said,
                    Ended::Not(why) => failed(&why),
                }
            }
            "stop" => self.stop(task),
            // In the list for an agent, and not carried by this door yet.
            _ => failed("away"),
        };
        Ok(json!({"answer": answer}))
    }

    /// The moves in the order given, each once the one before it has ended. A
    /// move that did not come off ends the row there, told with those done.
    fn moves(&self, task: u64, args: &Value) -> Value {
        let mut done = Vec::new();
        for asked in args["moves"].as_array().into_iter().flatten() {
            let name = asked["name"].as_str().unwrap_or_default();
            // The body's own word for the lowest stand.
            let body = if name == "sit" {
                BodyMoveRequest::FOLD
            } else {
                name
            };
            let level = asked.get("level").cloned();
            let args = level.map(|level| ("level".to_owned(), level));
            match self.act(
                task,
                ActionKind::Body,
                body,
                args.into_iter().collect(),
                true,
            ) {
                Ended::Done(_) => done.push(name),
                Ended::Not(why) => {
                    let mut said = failed(&why);
                    said["result"] = json!({"done": done, "at": name});
                    return said;
                }
            }
        }
        json!({"ok": true, "result": {"done": done}})
    }

    /// Takes back what this work asked for itself and nothing else: its work
    /// goes on, and may ask again.
    fn stop(&self, task: u64) -> Value {
        let mine: Vec<String> = {
            let open = self.open.lock().expect("open acts");
            let mine = open.iter().filter(|(of, _)| *of == task);
            mine.map(|(_, id)| id.clone()).collect()
        };
        let mut ended = 0;
        for id in mine {
            match self.ask(&new_id(), task, ActionKind::Withdraw, &id, Map::new()) {
                Ok(reply) if reply.turn != "refused" => ended += 1,
                // It ended by itself meanwhile.
                Ok(reply) if reply.why.as_deref() == Some("over") => {}
                Ok(reply) => return failed(reply.why.as_deref().unwrap_or("refused")),
                Err(why) => return failed(&why),
            }
        }
        json!({"ok": true, "result": {"ended": ended}})
    }

    /// One act asked of `pai-act`; with `to_the_end`, waited for until its
    /// part says how it went.
    fn act(
        &self,
        task: u64,
        kind: ActionKind,
        what: &str,
        args: Map<String, Value>,
        to_the_end: bool,
    ) -> Ended {
        let id = new_id();
        // Before the ask, so that a quick end is never missed.
        let mut ends = match self.ends() {
            Ok(ends) => ends,
            Err(error) => {
                eprintln!("pai-control: robot/outcome not read: {error}");
                return Ended::Not("away".into());
            }
        };
        let _open = Open::new(&self.open, task, &id);
        let reply = match self.ask(&id, task, kind, what, args) {
            Ok(reply) => reply,
            Err(why) => return Ended::Not(why),
        };
        if reply.turn == "refused" {
            return Ended::Not(reply.why.unwrap_or_else(|| "refused".into()));
        }
        if to_the_end || reply.turn == "waits" {
            return ends.wait(&id);
        }
        Ended::Done(json!({"ok": true, "result": reply.result.unwrap_or_else(|| json!({}))}))
    }

    fn ask(
        &self,
        id: &str,
        task: u64,
        kind: ActionKind,
        what: &str,
        args: Map<String, Value>,
    ) -> Result<ActAskReply, String> {
        let request = json!(ActRequest {
            id: id.to_owned(),
            at_us: pai_bus::monotonic_us().max(1),
            cause: None,
            asked_by: None,
            from: ActFrom::Agent,
            action: StepAction {
                kind,
                what: what.to_owned(),
                answers: None,
                args: args.into_iter().collect(),
            },
            when: None,
            drawn: None,
            work: None,
            piece: None,
            said_us: None,
            task: Some(task),
        });
        let answer = self.act.call_attached(id, &request, None, 0, ASK_WAIT);
        let (answer, _) = answer.map_err(|_| "away".to_owned())?;
        serde_json::from_value::<ActAskReply>(answer)
            .ok()
            .filter(|reply| reply.check().is_ok())
            .ok_or_else(|| "unreadable".to_owned())
    }

    fn ends(&self) -> io::Result<Ends> {
        Ok(Ends {
            outcomes: self
                .bus
                .subscribe_typed(RobotOutcome::TOPIC, SOURCE, RobotOutcome::TYPE)?,
            alive: self
                .bus
                .subscribe_typed(ActNow::TOPIC, SOURCE, ActNow::TYPE)?,
        })
    }
}

/// The ends of acts, and the word that `pai-act` is there to bring them on.
struct Ends {
    outcomes: Subscriber,
    alive: Subscriber,
}

impl Ends {
    /// How the act `id` went. No time is set for an act: `pai-act` ends every
    /// one, so it is waited for as long as `act/now` is fresh by its own word.
    fn wait(&mut self, id: &str) -> Ended {
        let mut heard = Instant::now();
        loop {
            match self.outcomes.recv(LOOK) {
                Ok(Some(message)) => {
                    if let Ok(end) = message.parse::<RobotOutcome>()
                        && end.ask == id
                    {
                        return went(end);
                    }
                    continue;
                }
                Ok(None) => {}
                Err(_) => return Ended::Not("away".into()),
            }
            while let Ok(Some(_)) = self.alive.recv(Duration::ZERO) {
                heard = Instant::now();
            }
            if heard.elapsed() > ActNow::LASTS {
                return Ended::Not("away".into());
            }
        }
    }
}

/// An act's own word of its end, as an agent is told it.
fn went(end: RobotOutcome) -> Ended {
    match (end.outcome, end.why) {
        (Went::Did, _) => Ended::Done(json!({"ok": true, "result": {}})),
        (_, Some(why)) => Ended::Not(why),
        (Went::Cut, None) => Ended::Not("cut".into()),
        (Went::Dropped, None) => Ended::Not("dropped".into()),
        (Went::Failed, None) => Ended::Not("failed".into()),
    }
}

fn failed(why: &str) -> Value {
    json!({"ok": false, "why": why})
}

/// An act's id: this door's boot and process, and its place, so none is asked
/// twice.
fn new_id() -> String {
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static BEGAN: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let began = BEGAN.get_or_init(pai_bus::monotonic_us);
    let n = ASKED.fetch_add(1, Ordering::Relaxed);
    format!("tool-{}-{began}-{n}", std::process::id())
}

/// An act in the list of those not over, for as long as it is waited for.
struct Open<'a> {
    list: &'a Mutex<Vec<(u64, String)>>,
    id: String,
}

impl<'a> Open<'a> {
    fn new(list: &'a Mutex<Vec<(u64, String)>>, task: u64, id: &str) -> Self {
        let mut open = list.lock().expect("open acts");
        open.push((task, id.to_owned()));
        Self {
            list,
            id: id.to_owned(),
        }
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        let mut open = self.list.lock().expect("open acts");
        open.retain(|(_, id)| *id != self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::{Caller, Server, Writer};

    /// In tests both are root's units, as the kernel would name them on a
    /// lamp (`pai` has no uid on a Mac).
    const ACT: &[Writer] = &[Writer::new("pai-act.service", "root")];
    const CONTROL: &[Writer] = &[Writer::new("pai-control.service", "root")];

    /// A pretend `pai-act` on a bus of its own: it answers each ask with
    /// `turn`'s word, ends a move `takes` later as `ends` says, and ends the
    /// acts taken back at once. Alive until dropped.
    struct Act {
        tools: Tools,
        asked: Arc<Mutex<Vec<ActRequest>>>,
        stop: Arc<std::sync::atomic::AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
        dir: crate::npu::tests::Dir,
    }

    impl Act {
        fn new(
            takes: Duration,
            turn: fn(&ActRequest) -> Value,
            ends: fn(&ActRequest) -> (&'static str, Option<&'static str>),
        ) -> Self {
            let dir = crate::npu::tests::Dir::new();
            let bus = Bus::new(&dir.0).unwrap();
            let calls = Calls::new_private_from_naming(
                &bus,
                ActAskReply::SERVICE,
                ActAskReply::STEM,
                SOURCE,
                ACT,
                Arc::new(|| {
                    Box::new(|_| {
                        Some(Caller {
                            pid: 1,
                            uid: 0,
                            unit: Some("pai-act.service".into()),
                        })
                    })
                }),
            );
            let tools = Tools::with_calls(&bus, calls);
            let mut server = Server::bind_private_for_test(
                &bus,
                ActAskReply::SERVICE,
                ActAskReply::STEM,
                "act",
                CONTROL,
                Caller {
                    pid: 1,
                    uid: 0,
                    unit: Some("pai-control.service".into()),
                },
            )
            .unwrap();
            let mut outcomes = bus
                .publisher_declared(RobotOutcome::TOPIC, &RobotOutcome::declaration(), "act")
                .unwrap();
            let mut now = bus
                .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
                .unwrap();
            let asked = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (seen, over) = (asked.clone(), stop.clone());
            let thread = std::thread::spawn(move || {
                let mut going: Vec<(Instant, ActRequest)> = Vec::new();
                let mut end = |of: &ActRequest, how: (&str, Option<&str>)| {
                    let end: RobotOutcome = serde_json::from_value(json!({"ask": of.id,
                        "who": "body", "what": "move", "outcome": how.0, "why": how.1,
                        "at_us": pai_bus::monotonic_us(), "took_ms": 1}))
                    .unwrap();
                    outcomes
                        .publish_json(pai_bus::monotonic_us(), &end)
                        .unwrap();
                };
                let mut said = None::<Instant>;
                while !over.load(Ordering::Relaxed) {
                    if said.is_none_or(|at| at.elapsed() >= ActNow::EVERY) {
                        said = Some(Instant::now());
                        now.publish_json(pai_bus::monotonic_us(), &ActNow::default())
                            .unwrap();
                    }
                    if let Some(call) = server.recv(Duration::from_millis(5)).unwrap() {
                        let request: ActRequest =
                            serde_json::from_value(call.body.clone()).unwrap();
                        request.check().unwrap();
                        seen.lock().unwrap().push(request.clone());
                        let reply = turn(&request);
                        let taken = reply["turn"] != "refused";
                        server.reply(call, Ok(reply)).unwrap();
                        if request.action.kind == ActionKind::Withdraw {
                            going.retain(|(_, of)| {
                                let its = of.id == request.action.what;
                                if its {
                                    end(of, ("cut", Some("withdrawn")));
                                }
                                !its
                            });
                        } else if taken {
                            going.push((Instant::now() + takes, request));
                        }
                    }
                    going.retain(|(until, of)| {
                        let its = Instant::now() >= *until;
                        if its {
                            end(of, ends(of));
                        }
                        !its
                    });
                }
            });
            Self {
                tools,
                asked,
                stop,
                thread: Some(thread),
                dir,
            }
        }

        fn call(&self, task: Option<u64>, name: &str, args: &Value) -> Value {
            answer(&self.tools, task, name, args)
        }

        fn asked(&self) -> Vec<ActRequest> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl Drop for Act {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
            let _ = &self.dir;
        }
    }

    fn answer(tools: &Tools, task: Option<u64>, name: &str, args: &Value) -> Value {
        tools.call(task, name, args).unwrap()["answer"].take()
    }

    fn given(_: &ActRequest) -> Value {
        json!({"turn": "given"})
    }

    fn did(_: &ActRequest) -> (&'static str, Option<&'static str>) {
        ("did", None)
    }

    #[test]
    fn a_row_of_moves_is_answered_once_the_last_has_ended() {
        let act = Act::new(Duration::from_millis(80), given, did);
        let began = Instant::now();
        let moves = json!({"moves": [{"name": "nod"}, {"name": "sit", "level": 2}]});
        let said = act.call(Some(7), "move", &moves);
        assert_eq!(
            said,
            json!({"ok": true, "result": {"done": ["nod", "sit"]}})
        );
        assert!(began.elapsed() >= Duration::from_millis(160));
        let asked = act.asked();
        let whats: Vec<_> = asked.iter().map(|a| a.action.what.as_str()).collect();
        assert_eq!(whats, ["nod", BodyMoveRequest::FOLD]);
        assert_eq!(asked[1].action.args["level"], json!(2));
        // Who asks and for what work is the door's word.
        assert!(
            asked
                .iter()
                .all(|a| a.from == ActFrom::Agent && a.task == Some(7) && a.asked_by.is_none())
        );
        assert!(act.tools.open.lock().unwrap().is_empty());
    }

    #[test]
    fn a_row_ends_at_the_move_that_did_not_come_off_and_says_which() {
        let act = Act::new(
            Duration::from_millis(5),
            |ask| match ask.action.what.as_str() {
                "headshake" => json!({"turn": "refused", "why": "stopped"}),
                _ => given(ask),
            },
            |ask| match ask.action.what.as_str() {
                "happy_wiggle" => ("cut", Some("stop")),
                _ => did(ask),
            },
        );
        let row = |second: &str| {
            let moves = json!({"moves": [{"name": "nod"}, {"name": second}, {"name": "nod"}]});
            act.call(Some(7), "move", &moves)
        };
        let not = |why: &str, at: &str| json!({"ok": false, "why": why, "result": {"at": at, "done": ["nod"]}});
        assert_eq!(row("headshake"), not("stopped", "headshake"));
        assert_eq!(row("happy_wiggle"), not("stop", "happy_wiggle"));
        assert_eq!(act.asked().len(), 4);
    }

    #[test]
    fn a_light_is_answered_as_its_part_takes_it_with_the_light_now() {
        let act = Act::new(
            Duration::from_secs(30),
            |_| json!({"turn": "given", "result": {"on": true}}),
            did,
        );
        let args = json!({"to": "warm", "seconds": 5});
        let said = act.call(Some(7), "light", &args);
        assert_eq!(said, json!({"ok": true, "result": {"on": true}}));
        let asked = act.asked();
        assert_eq!(asked[0].action.kind, ActionKind::Call);
        assert_eq!(json!(asked[0].action.args), args);
        assert_eq!(asked[0].task, Some(7));
    }

    /// An agent's own stop ends what its own work asked and leaves another's:
    /// and it may ask again.
    #[test]
    fn an_agents_stop_takes_back_its_own_acts_alone() {
        let act = Act::new(Duration::from_millis(600), given, did);
        let nod = json!({"moves": [{"name": "nod"}]});
        let run = |task| {
            let (tools, nod) = (act.tools.clone(), nod.clone());
            std::thread::spawn(move || answer(&tools, Some(task), "move", &nod))
        };
        let (mine, other) = (run(7), run(8));
        while act.asked().len() < 2 {
            std::thread::sleep(Duration::from_millis(2));
        }
        let said = act.call(Some(7), "stop", &json!({}));
        assert_eq!(said, json!({"ok": true, "result": {"ended": 1}}));
        assert_eq!(mine.join().unwrap()["why"], "withdrawn");
        assert_eq!(other.join().unwrap()["ok"], true);
        // The act's own id, never the work's: that would end the work.
        let back = act
            .asked()
            .into_iter()
            .find(|a| a.action.kind == ActionKind::Withdraw);
        assert!(back.unwrap().action.what.starts_with("tool-"));
        assert_eq!(act.call(Some(7), "move", &nod)["ok"], true);
        let said = act.call(Some(7), "stop", &json!({}));
        assert_eq!(
            said["result"]["ended"], 0,
            "nothing of its own is under way"
        );
    }

    #[test]
    fn an_act_is_told_failed_once_pai_act_is_gone_and_no_sooner() {
        let act = Act::new(Duration::from_secs(60), given, did);
        let tools = act.tools.clone();
        let asker = std::thread::spawn(move || {
            answer(
                &tools,
                Some(7),
                "move",
                &json!({"moves": [{"name": "nod"}]}),
            )
        });
        // Longer than its word lasts: said each second, it is waited for.
        std::thread::sleep(ActNow::LASTS + Duration::from_millis(500));
        assert!(!asker.is_finished());
        // The bus's folder stays for the asker.
        act.stop.store(true, Ordering::Relaxed);
        assert_eq!(asker.join().unwrap()["why"], "away");
        let gone = act.call(Some(7), "light", &json!({"to": "on", "seconds": 1}));
        assert_eq!(gone, failed("away"));
    }

    #[test]
    fn what_no_agent_may_call_is_refused_before_anything_is_asked() {
        let act = Act::new(Duration::ZERO, given, did);
        for (name, args) in [
            ("recall", json!({"about": "the party"})),
            ("set_setting", json!({"name": "volume", "value": 3})),
            ("forget", json!({"words": ["party"]})),
            ("start_task", json!({"task": "write"})),
            // The person's own light has no end.
            ("light", json!({"to": "warm"})),
            ("move", json!({"moves": [{"name": "backflip"}]})),
            ("move", json!({"moves": [{"name": "nod", "task": 9}]})),
            ("fly", json!({})),
        ] {
            let refused = act.tools.call(Some(7), name, &args).unwrap_err();
            assert_eq!(refused.code, ErrorCode::BadRequest, "{name}: {refused:?}");
        }
        let unnamed = act.tools.call(None, "stop", &json!({})).unwrap_err();
        assert_eq!(unnamed.why, NO_TASK);
        assert!(act.asked().is_empty());
        // In its list, and not carried yet.
        assert_eq!(act.call(Some(7), "see", &json!({})), failed("away"));
    }
}
