//! `tool.call`: the robot's tools for its own agent at its work (contract
//! 0.188, `pai_msgs::robot_tools`). The one list says what an
//! agent may call and with what; this door says who asks (`from: agent`) and
//! for which work (`task`, as the session's `hello` named it), never the
//! model.
//!
//! An act goes to `pai-act` (`act/ask`), which gives it its turn, and an
//! agent is always answered at the end: when the act has ended
//! (`robot/outcome`, by the ask's id). While `pai-act` says itself alive
//! (`act/now`) an act is waited for as long as it takes; once it no longer
//! does, the act is `failed`, `away`.
use crate::acts::{self, Acts, SOURCE, new_id};
use crate::protocol::{Error, ErrorCode};
use pai_bus::{Bus, service::Calls};
use pai_msgs::{
    ActAskReply, ActFrom, ActRequest, ActionKind, BodyMoveRequest, RobotOutcome, RobotTool,
    ToolCaller, Went,
};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// `pai-search`'s service, and who answers it.
const SEARCH: (&str, &str) = ("search/ask", "pai_msgs/SearchAsk");
const SEARCH_SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-search.service", "pai")];
/// How long `pai-search` has: its own 1.5 s, and the way there and back.
const SEARCH_WAIT: Duration = Duration::from_millis(1_800);
/// What a tool call is told on a door given no bus.
pub const OFF: &str = "this robot's tools are not here";

/// What a tool call is told in a session whose `hello` named no work.
pub const NO_TASK: &str = "hello names no task: say which work this session is for";

/// The robot's tools on the bus.
#[derive(Clone)]
pub struct Tools {
    acts: Acts,
    search: Calls,
    /// The calls not over: what an agent's own `stop` ends.
    open: Arc<Mutex<Vec<Open>>>,
    /// The light each work asked for last, by its act's id: its call is over
    /// once it is lit, and the work's `stop` puts it out.
    lit: Arc<Mutex<BTreeMap<u64, Lit>>>,
}

struct Lit {
    act: String,
    /// When the light ends by its own `seconds`.
    until: Instant,
}

/// A call not over: its work, the act it has asked last, and whether its
/// work's own `stop` has ended it, also between two moves of a row.
struct Open {
    call: u64,
    task: u64,
    act: String,
    stopped: bool,
}

/// What became of one act.
enum Ended {
    /// It ended, or its part took it and answered: what is told of it.
    Done(Value),
    /// As [`Ended::Done`], and it goes on by itself: a light, by its act's id.
    Lit(Value, String),
    /// It did not: a short code why, and what its part said of it in words.
    Not(String, Option<Value>),
}

impl Tools {
    pub fn new(bus: &Bus) -> Self {
        Self::with_calls(
            Acts::new(bus),
            Calls::new_private_from(bus, SEARCH.0, SEARCH.1, SOURCE, SEARCH_SERVER),
        )
    }

    /// Asked with these calls (a test's, their servers named in the kernel's
    /// place).
    pub(crate) fn with_calls(acts: Acts, search: Calls) -> Self {
        Self {
            acts,
            search,
            open: Arc::default(),
            lit: Arc::default(),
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
        let call = Going::new(&self.open, task);
        let answer = match name {
            "move" => self.moves(&call, args),
            "light" => {
                let args = args.as_object().cloned().unwrap_or_default();
                let lasts = Duration::from_secs(args["seconds"].as_u64().unwrap_or_default());
                match self.act(&call, ActionKind::Call, name, args, false) {
                    Ended::Done(said) => said,
                    Ended::Lit(said, act) => {
                        let now = Instant::now();
                        let mut lit = self.lit.lock().expect("lit");
                        lit.retain(|_, light| light.until > now);
                        let until = now + lasts;
                        lit.insert(task, Lit { act, until });
                        said
                    }
                    Ended::Not(why, words) => {
                        let mut said = failed(&why);
                        if let Some(words) = words {
                            said["result"] = words;
                        }
                        said
                    }
                }
            }
            "stop" => self.stop(&call),
            "web_search" => self.web_search(args),
            // In the list for an agent, and not carried by this door yet.
            _ => failed("away"),
        };
        Ok(json!({"answer": answer}))
    }

    /// The moves in the order given, each once the one before it has ended. A
    /// move that did not come off ends the row there, told with those done.
    fn moves(&self, call: &Going, args: &Value) -> Value {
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
                call,
                ActionKind::Body,
                body,
                args.into_iter().collect(),
                true,
            ) {
                Ended::Done(_) | Ended::Lit(..) => done.push(name),
                Ended::Not(why, _) => {
                    let mut said = failed(&why);
                    said["result"] = json!({"done": done, "at": name});
                    return said;
                }
            }
        }
        json!({"ok": true, "result": {"done": done}})
    }

    /// A search of the web. A read, no act: it takes no turn, and gives way to
    /// a talk's (`busy`).
    fn web_search(&self, args: &Value) -> Value {
        let query = args["query"].as_str().unwrap_or_default();
        let asked = json!({"query": query});
        let said = self
            .search
            .call_attached(&new_id(), &asked, None, 0, SEARCH_WAIT);
        let Ok((said, _)) = said else {
            return failed("away");
        };
        match said["results"].as_array() {
            Some(found) if !found.is_empty() => {
                json!({"ok": true, "result": {"results": found}})
            }
            Some(_) => failed("nothing_found"),
            None => failed(said["why"].as_str().unwrap_or("failed")),
        }
    }

    /// Takes back what this work asked for itself and nothing else: its work
    /// goes on, and may ask again. A call is ended whole, whichever of its
    /// acts is under way, and a light it lit goes out.
    fn stop(&self, own: &Going) -> Value {
        let mut acts = Vec::new();
        let mut ended = 0;
        for open in self.open.lock().expect("open calls").iter_mut() {
            if open.task == own.task && open.call != own.call && !open.stopped {
                open.stopped = true;
                ended += 1;
                acts.push(open.act.clone());
            }
        }
        for act in acts.iter().filter(|act| !act.is_empty()) {
            if let Err(why) = self.withdraw(own.task, act) {
                return failed(&why);
            }
        }
        let lit = self.lit.lock().expect("lit").remove(&own.task);
        if let Some(light) = lit {
            match self.withdraw(own.task, &light.act) {
                Ok(was_on) => ended += usize::from(was_on),
                Err(why) => {
                    // Still lit as far as is known: a later stop asks again.
                    let mut lit = self.lit.lock().expect("lit");
                    lit.entry(own.task).or_insert(light);
                    return failed(&why);
                }
            }
        }
        json!({"ok": true, "result": {"ended": ended}})
    }

    /// One act of this door's taken back; one that is over already is no
    /// failure, and `false`.
    fn withdraw(&self, task: u64, act: &str) -> Result<bool, String> {
        let reply = self.ask(&new_id(), task, ActionKind::Withdraw, act, Map::new())?;
        match reply.why.as_deref() {
            _ if reply.turn != "refused" => Ok(true),
            Some("over") => Ok(false),
            why => Err(why.unwrap_or("refused").to_owned()),
        }
    }

    /// One act asked of `pai-act`; with `to_the_end`, waited for until its
    /// part says how it went.
    fn act(
        &self,
        call: &Going,
        kind: ActionKind,
        what: &str,
        args: Map<String, Value>,
        to_the_end: bool,
    ) -> Ended {
        let not = |why: &str| Ended::Not(why.to_owned(), None);
        let id = new_id();
        // Before the ask, so that a quick end is never missed.
        let mut ends = match self.acts.ends() {
            Ok(ends) => ends,
            Err(error) => {
                eprintln!("pai-control: robot/outcome not read: {error}");
                return not("away");
            }
        };
        if !call.asks(&id) {
            return not("withdrawn");
        }
        let reply = match self.ask(&id, call.task, kind, what, args) {
            Ok(reply) => reply,
            Err(why) => {
                // Told as not done, so it must not come later: taken back,
                // and nobody waits for that.
                let (tools, task) = (self.clone(), call.task);
                std::thread::spawn(move || tools.withdraw(task, &id));
                return not(&why);
            }
        };
        if reply.turn == "refused" {
            return Ended::Not(reply.why.unwrap_or_else(|| "refused".into()), reply.result);
        }
        // Its stop may have come to `pai-act` before the act itself did.
        if call.stopped()
            && let Err(why) = self.withdraw(call.task, &id)
        {
            return not(&why);
        }
        if to_the_end || reply.turn == "waits" {
            return match ends.wait(&id) {
                Ok(end) => went(end),
                Err(why) => not(why),
            };
        }
        let result = reply.result.unwrap_or_else(|| json!({}));
        Ended::Lit(json!({"ok": true, "result": result}), id)
    }

    fn ask(
        &self,
        id: &str,
        task: u64,
        kind: ActionKind,
        what: &str,
        args: Map<String, Value>,
    ) -> Result<ActAskReply, String> {
        let args = args.into_iter().collect();
        self.acts.ask(&ActRequest {
            task: Some(task),
            ..acts::request(id, ActFrom::Agent, kind, what, args)
        })
    }
}

/// An act's own word of its end, as an agent is told it.
fn went(end: RobotOutcome) -> Ended {
    match (end.outcome, end.why) {
        (Went::Did, _) => Ended::Done(json!({"ok": true, "result": {}})),
        (_, Some(why)) => Ended::Not(why, None),
        (Went::Cut, None) => Ended::Not("cut".into(), None),
        (Went::Dropped, None) => Ended::Not("dropped".into(), None),
        (Went::Failed, None) => Ended::Not("failed".into(), None),
    }
}

fn failed(why: &str) -> Value {
    json!({"ok": false, "why": why})
}

/// A call in the list of those not over, for as long as it is answered.
struct Going<'a> {
    list: &'a Mutex<Vec<Open>>,
    call: u64,
    task: u64,
}

impl<'a> Going<'a> {
    fn new(list: &'a Mutex<Vec<Open>>, task: u64) -> Self {
        static CALLS: AtomicU64 = AtomicU64::new(0);
        let call = CALLS.fetch_add(1, Ordering::Relaxed);
        list.lock().expect("open calls").push(Open {
            call,
            task,
            act: String::new(),
            stopped: false,
        });
        Self { list, call, task }
    }

    /// The call asks for `act` next; false when its work has stopped it.
    fn asks(&self, act: &str) -> bool {
        let mut open = self.list.lock().expect("open calls");
        open.iter_mut()
            .find(|open| open.call == self.call)
            .is_some_and(|open| {
                open.act = act.to_owned();
                !open.stopped
            })
    }

    fn stopped(&self) -> bool {
        let open = self.list.lock().expect("open calls");
        open.iter()
            .any(|open| open.call == self.call && open.stopped)
    }
}

impl Drop for Going<'_> {
    fn drop(&mut self) {
        let mut open = self.list.lock().expect("open calls");
        open.retain(|open| open.call != self.call);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pai_bus::service::{Caller, Server, Writer};
    use pai_msgs::ActNow;

    /// In tests both are root's units, as the kernel would name them on a
    /// lamp (`pai` has no uid on a Mac).
    const ACT: &[Writer] = &[Writer::new("pai-act.service", "root")];
    const CONTROL: &[Writer] = &[Writer::new("pai-control.service", "root")];

    /// A pretend `pai-act` on a bus of its own: it answers each ask with
    /// `turn`'s word, ends a move `takes` later as `ends` says, and ends the
    /// acts taken back at once. Alive until dropped.
    pub(crate) struct Act {
        pub(crate) acts: Acts,
        tools: Tools,
        asked: Arc<Mutex<Vec<ActRequest>>>,
        stop: Arc<std::sync::atomic::AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
        dir: crate::npu::tests::Dir,
    }

    fn named(unit: &'static str) -> Caller {
        Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        }
    }

    fn search_calls(bus: &Bus) -> Calls {
        const SEARCH_AS_ROOT: &[Writer] = &[Writer::new("pai-search.service", "root")];
        Calls::new_private_from_naming(
            bus,
            SEARCH.0,
            SEARCH.1,
            SOURCE,
            SEARCH_AS_ROOT,
            Arc::new(|| Box::new(|_| Some(named("pai-search.service")))),
        )
    }

    impl Act {
        pub(crate) fn new(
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
            let acts = Acts::with_calls(&bus, calls);
            let tools = Tools::with_calls(acts.clone(), search_calls(&bus));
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
                    if how.0 == "lost" {
                        return;
                    }
                    let end: RobotOutcome = serde_json::from_value(json!({"ask": of.id,
                        "who": "body", "what": "move", "outcome": how.0, "why": how.1,
                        "at_us": pai_bus::monotonic_us(), "took_ms": 1}))
                    .unwrap();
                    outcomes
                        .publish_json(pai_bus::monotonic_us(), &end)
                        .unwrap();
                };
                // Acts that left `act/now`, whose part tells their end later.
                let mut late: Vec<(Instant, ActRequest, Option<&str>)> = Vec::new();
                let mut said = None::<Instant>;
                let mut changes = 0;
                while !over.load(Ordering::Relaxed) {
                    if changes > 0 || said.is_none_or(|at| at.elapsed() >= ActNow::EVERY) {
                        changes = usize::saturating_sub(changes, 1);
                        said = Some(Instant::now());
                        let held = |(_, of): &(Instant, ActRequest)| json!({"id": of.id, "from": "agent", "since_us": 1});
                        let waiting: Vec<_> = going.iter().map(held).collect();
                        let has: ActNow = serde_json::from_value(json!({
                            "head": {"now": null, "waiting": waiting},
                            "voice": {"now": null, "waiting": []},
                            "skills": {"now": null, "waiting": []}}))
                        .unwrap();
                        now.publish_json(pai_bus::monotonic_us(), &has).unwrap();
                    }
                    if let Some(call) = server.recv(Duration::from_millis(5)).unwrap() {
                        let request: ActRequest =
                            serde_json::from_value(call.body.clone()).unwrap();
                        request.check().unwrap();
                        seen.lock().unwrap().push(request.clone());
                        let reply = turn(&request);
                        let taken = reply["turn"] != "refused";
                        if reply.is_null() {
                            continue;
                        }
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
                            match ends(of) {
                                ("late", why) => {
                                    changes = 2;
                                    let at = Instant::now() + Duration::from_millis(100);
                                    late.push((at, of.clone(), why));
                                }
                                how => end(of, how),
                            }
                        }
                        !its
                    });
                    late.retain(|(at, of, why)| {
                        let its = Instant::now() >= *at;
                        if its {
                            end(of, ("cut", *why));
                        }
                        !its
                    });
                }
            });
            Self {
                acts,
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

        pub(crate) fn asked(&self) -> Vec<ActRequest> {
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

    pub(crate) fn given(_: &ActRequest) -> Value {
        json!({"turn": "given"})
    }

    pub(crate) fn did(_: &ActRequest) -> (&'static str, Option<&'static str>) {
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
        assert!(back.unwrap().action.what.starts_with("door-"));
        assert_eq!(act.call(Some(7), "move", &nod)["ok"], true);
        let said = act.call(Some(7), "stop", &json!({}));
        assert_eq!(
            said["result"]["ended"], 0,
            "nothing of its own is under way"
        );
    }

    /// A light's call is over once it is lit, and the work's own stop still
    /// puts it out: once, and never another work's.
    #[test]
    fn an_agents_stop_puts_out_the_light_its_work_lit() {
        let act = Act::new(Duration::from_secs(30), given, did);
        let blue = json!({"to": "blue", "seconds": 60});
        for task in [7, 8, 7] {
            assert_eq!(act.call(Some(task), "light", &blue)["ok"], true);
        }
        let lit = act.asked();
        for ended in [1, 0] {
            let said = act.call(Some(7), "stop", &json!({}));
            assert_eq!(said, json!({"ok": true, "result": {"ended": ended}}));
        }
        let asked = act.asked();
        assert_eq!(asked.len(), 4, "the second stop had nothing to take back");
        assert_eq!(asked[3].action.kind, ActionKind::Withdraw);
        assert_eq!(asked[3].action.what, lit[2].id, "its last light");
    }

    /// A light that went out by itself was no longer there to end.
    #[test]
    fn a_light_that_is_out_already_is_not_told_as_ended() {
        let over = |ask: &ActRequest| match ask.action.kind {
            ActionKind::Withdraw => json!({"turn": "refused", "why": "over"}),
            _ => given(ask),
        };
        let act = Act::new(Duration::from_secs(30), over, did);
        act.call(Some(7), "light", &json!({"to": "blue", "seconds": 60}));
        let said = act.call(Some(7), "stop", &json!({}));
        assert_eq!(said, json!({"ok": true, "result": {"ended": 0}}));
    }

    /// A stop that comes between two moves of a row, with no act under way,
    /// ends the row all the same.
    #[test]
    fn an_agents_stop_ends_a_row_between_two_of_its_moves() {
        let act = Act::new(Duration::from_millis(1), given, did);
        let row = Going::new(&act.tools.open, 7);
        let one = |row: &Going| {
            act.tools
                .act(row, ActionKind::Body, "nod", Map::new(), true)
        };
        assert!(matches!(one(&row), Ended::Done(_)));
        let said = act.call(Some(7), "stop", &json!({}));
        assert_eq!(said["result"]["ended"], 1);
        assert!(matches!(one(&row), Ended::Not(why, _) if why == "withdrawn"));
        let moves = |asked: &[ActRequest]| {
            let mut kinds = asked.iter().map(|ask| ask.action.kind);
            kinds
                .by_ref()
                .filter(|kind| *kind == ActionKind::Body)
                .count()
        };
        assert_eq!(moves(&act.asked()), 1, "the second was never asked");
    }

    #[test]
    fn a_refused_light_says_why_in_its_parts_words() {
        let act = Act::new(
            Duration::ZERO,
            |_| json!({"turn": "refused", "why": "refused", "result": {"error": "No light."}}),
            did,
        );
        let said = act.call(Some(7), "light", &json!({"to": "warm", "seconds": 5}));
        let told = json!({"ok": false, "why": "refused", "result": {"error": "No light."}});
        assert_eq!(said, told);
    }

    /// An end that never comes, though `pai-act` lives, isn't waited for.
    #[test]
    fn an_act_that_pai_act_no_longer_has_is_over_though_its_end_was_lost() {
        let act = Act::new(Duration::from_millis(1_500), given, |_| ("lost", None));
        let began = Instant::now();
        let said = act.call(Some(7), "move", &json!({"moves": [{"name": "nod"}]}));
        assert_eq!(said["why"], "uncertain");
        assert!(began.elapsed() >= Duration::from_millis(1_500), "no sooner");
    }

    /// `pai-act` lets an act that is cut go at once, and may say twice over
    /// that it has it no more before the body tells why it ended.
    #[test]
    fn an_act_cut_by_a_person_is_told_why_though_its_end_comes_later() {
        let act = Act::new(Duration::from_millis(200), given, |_| {
            ("late", Some("person"))
        });
        let said = act.call(Some(7), "move", &json!({"moves": [{"name": "nod"}]}));
        assert_eq!(said["why"], "person");
    }

    /// An ask nobody answered is told as not done, so it is taken back.
    #[test]
    fn an_act_with_no_answer_is_taken_back() {
        let silent = |ask: &ActRequest| match ask.action.kind {
            ActionKind::Withdraw => given(ask),
            _ => Value::Null,
        };
        let act = Act::new(Duration::ZERO, silent, did);
        let said = act.call(Some(7), "move", &json!({"moves": [{"name": "nod"}]}));
        assert_eq!(said["why"], "away");
        let began = Instant::now();
        while act.asked().len() < 2 && began.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let asked = act.asked();
        assert_eq!(asked[1].action.kind, ActionKind::Withdraw);
        assert_eq!(asked[1].action.what, asked[0].id);
    }

    #[test]
    fn a_search_is_answered_by_its_program_and_takes_no_turn() {
        let act = Act::new(Duration::ZERO, given, did);
        let ask = || act.call(Some(7), "web_search", &json!({"query": "rain in Hue"}));
        assert_eq!(ask(), failed("away"), "with no program there");
        let bus = Bus::new(&act.dir.0).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            SEARCH.0,
            SEARCH.1,
            "search",
            CONTROL,
            named("pai-control.service"),
        )
        .unwrap();
        let page = json!({"title": "Rain", "url": "https://example.com", "text": "Until six."});
        let says = [
            json!({"results": [page]}),
            json!({"results": []}),
            json!({"why": "busy"}),
        ];
        let answers = says.clone();
        let search = std::thread::spawn(move || {
            for answer in answers {
                let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                assert_eq!(call.body, json!({"query": "rain in Hue"}));
                server.reply(call, Ok(answer)).unwrap();
            }
        });
        assert_eq!(ask(), json!({"ok": true, "result": says[0]}));
        assert_eq!(ask(), failed("nothing_found"));
        assert_eq!(ask(), failed("busy"));
        search.join().unwrap();
        assert!(act.asked().is_empty());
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
