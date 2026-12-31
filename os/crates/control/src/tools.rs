//! `tool.call`: the robot's tools for its own agent at its work (contract
//! 0.188, `pai_msgs::robot_tools`). The one list says what an
//! agent may call and with what; this door says who asks (`from: agent`) and
//! for which work (`task`, as the session's `hello` named it), never the
//! model.
//!
//! An act goes to `pai-act` (`act/ask`), which gives it its turn, and an
//! agent is always answered at the end: when the act has ended
//! (`act/progress`, by the ask's id). While `pai-act` says itself alive
//! (`act/now`) an act is waited for as long as it takes; once it no longer
//! does, the act is `failed`, `away`.
use crate::acts::{self, Acts, LOOK, SOURCE, new_id};
use crate::protocol::{Error, ErrorCode};
use crate::session::Given;
use crate::task_yes::{self, NOT_IN_SKILL};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use pai_body::bus_out::JOINTS;
use pai_bus::{Bus, service::Calls};
use pai_ipc::world_parts::Me;
use pai_msgs::{
    ActAskReply, ActFrom, ActRequest, ActionKind, ConsentState, GateSenses, JointState,
    ReportsState, RobotOutcome, RobotTool, ScheduleAsker, ScheduleCaller, ServicesChangeReply,
    ServicesChangeRequest, ServicesLinkedReply, ServicesLinkedRequest, ServicesReadReply,
    ServicesReadRequest, SetupLanguage, SetupVoice, SpeakerVolume, TasksProgress, ToolCaller, Went,
    WorldState, WorldView, WouldDo,
    camera_glimpse::{self, Glimpse},
    status, timer_tool,
};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// `pai-search`'s service, and who answers it.
const SEARCH: (&str, &str) = ("search/ask", "pai_msgs/SearchAsk");
const SEARCH_SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-search.service", "pai")];
/// Longer than `pai-cloud`'s proxy ever takes, which ends each search by itself, as the mind's own
/// (`pai_mind::search::WITHIN`).
const SEARCH_WAIT: Duration = Duration::from_secs(15);
/// `pai-schedule`'s service, which the list is read of: a change goes by
/// `act/ask`. And who answers it.
const SCHEDULE: (&str, &str) = ("schedule/call", "pai_msgs/ScheduleCall");
const SCHEDULE_SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-schedule.service", "pai")];
/// How long `pai-schedule` has for one page: its own 1.2 s, and the way there
/// and back (`pai_schedule::door::WITHIN`).
const SCHEDULE_WAIT: Duration = Duration::from_millis(1_500);
/// The longest side of an agent's picture: at this size a model could still
/// say where a thing is, as the stream's newest picture (`pai-thought`).
const SEEN_SIDE: u32 = 800;
/// How long the eyes have to make that picture: one that took longer is no
/// picture of now.
const SEE_WAIT: Duration = camera_glimpse::FRESH;
/// `pai-tasks`' own for a question to the person, and for what became of it (contract 0.312).
const ASK: (&str, &str) = ("tasks/ask_person", "pai_msgs/TasksAskPerson");
const ASKED: (&str, &str) = ("tasks/asked", "pai_msgs/TasksAsked");
/// Who says which work there is, and what is over (`tasks/progress`).
const TASKS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-tasks.service", "pai")];
/// One wait for the next word of the work, and how long a topic that can't be
/// read is left before it is tried again.
const LISTEN: Duration = Duration::from_secs(1);
/// How long `pai-tasks` and `pai-services` have to say what is set up, each
/// from what it holds.
const STATUS_WAIT: Duration = Duration::from_millis(1_500);
/// How long `pai-services` has for a change: twice what it gives a link to be renewed (15 s) and an
/// account to answer (30 s), as it looks at an event before it changes it.
const CHANGE_WAIT: Duration = Duration::from_secs(90);
/// What a tool call is told on a door given no bus.
pub const OFF: &str = "this robot's tools are not here";

/// What a tool call that names no work is told.
pub const NO_TASK: &str = "the call names no task: say which work it is for";

/// The robot's tools on the bus.
#[derive(Clone)]
pub struct Tools {
    acts: Acts,
    search: Calls,
    eyes: Calls,
    computers: Calls,
    accounts: Calls,
    /// A read in one of them, for the skill that names it.
    account: Calls,
    /// A change in one, for the skill that may write there.
    change: Calls,
    schedule: Calls,
    /// A question for whoever gave the work, and what became of it.
    ask: Calls,
    asked: Calls,
    /// Where the skills are, whose own files say which accounts they read.
    skills: PathBuf,
    /// Where the owner's yeses to skills are kept ([`task_yes`]).
    state: PathBuf,
    /// The calls not over: what an agent's own `stop` ends.
    open: Arc<Mutex<Vec<Open>>>,
    /// The light each work asked for last, by its act's id: its call is over
    /// once it is lit, and the work's `stop` puts it out.
    lit: Arc<Mutex<BTreeMap<u64, Lit>>>,
    /// The work there is, as `pai-tasks` last said it.
    work: Arc<Mutex<BTreeMap<u64, Work>>>,
    /// Changes made on a yes whose reply hasn't reached the agent yet, by the work and what the agent
    /// asked for, with what was replied (`None` while under way): the same change asked again gets that
    /// reply, and the person isn't asked for a second yes.
    made: Arc<Mutex<Vec<Made>>>,
    /// Who the lamp is, by the world.
    me: Option<Arc<Me>>,
}

/// A kept change: its work, what the agent asked for, and what came of it (`None`: under way).
type Made = (u64, Value, Option<Value>);

#[derive(Clone)]
struct Work {
    /// An agent that goes on after it has no more of the robot, its eyes
    /// included.
    over: bool,
    /// It waits for the person to answer.
    waits: bool,
    /// The line it was asked for in.
    line: Option<String>,
    /// The skill it does, whose file says what it may read.
    skill: Option<String>,
    /// Who asked for it, by memory's id: whose timers and reminders it hears,
    /// and who one it sets is kept as.
    person: Option<String>,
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
    /// Its part did it and it came up short, by a code: it is over, and the next may come.
    Short(String),
    /// It did not: a short code why, and what its part said of it in words.
    Not(String, Option<Value>),
}

/// pai-tasks names both the work and the particular question within that work.
pub(crate) struct Question {
    task: u64,
    word: u64,
    run: Option<String>,
    until_us: Option<u64>,
}

fn ask_tasks(calls: &Calls, request: Value) -> Result<Value, String> {
    calls
        .call_attached(&new_id(), &request, None, 0, STATUS_WAIT)
        .map(|(said, _)| said)
        .map_err(|error| error.to_string())
}

impl Tools {
    pub fn new(bus: &Bus, state: &std::path::Path, me: Option<Arc<Me>>) -> std::io::Result<Self> {
        let mut tools = Self::with_calls(
            Acts::new(bus),
            Calls::new_private_from(bus, SEARCH.0, SEARCH.1, SOURCE, SEARCH_SERVER),
            Calls::new_private_from(
                bus,
                camera_glimpse::SERVICE,
                camera_glimpse::TYPE,
                SOURCE,
                camera_glimpse::SERVER,
            ),
            Calls::new_private_from(
                bus,
                status::COMPUTERS,
                status::COMPUTERS_TYPE,
                SOURCE,
                TASKS,
            ),
            [
                Calls::new_private_from(
                    bus,
                    ServicesLinkedRequest::SERVICE,
                    ServicesLinkedRequest::STEM,
                    SOURCE,
                    ServicesLinkedReply::WRITERS,
                ),
                Calls::new_private_from(
                    bus,
                    ServicesReadRequest::SERVICE,
                    ServicesReadRequest::STEM,
                    SOURCE,
                    ServicesReadReply::WRITERS,
                ),
                Calls::new_private_from(
                    bus,
                    ServicesChangeRequest::SERVICE,
                    ServicesChangeRequest::STEM,
                    SOURCE,
                    ServicesChangeReply::WRITERS,
                ),
            ],
            Calls::new_private_from(bus, SCHEDULE.0, SCHEDULE.1, SOURCE, SCHEDULE_SERVER),
            [ASK, ASKED]
                .map(|(name, kind)| Calls::new_private_from(bus, name, kind, SOURCE, TASKS)),
        );
        tools.state = state.to_owned();
        tools.me = me;
        let mut work =
            bus.subscribe_from(TasksProgress::TOPIC, SOURCE, TasksProgress::TYPE, TASKS)?;
        let told = tools.clone();
        std::thread::spawn(move || {
            loop {
                match work.recv(LISTEN) {
                    Ok(Some(message)) => {
                        if let Ok(work) = message.parse::<TasksProgress>() {
                            told.work(&work);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-control: tasks/progress can't be read: {error}");
                        std::thread::sleep(LISTEN);
                    }
                }
            }
        });
        Ok(tools)
    }

    /// All the work there is, each time any of it changes. Work that goes on
    /// again, as when the person writes to its agent, is not over.
    fn work(&self, said: &TasksProgress) {
        if said.check().is_ok() {
            let work = said.tasks.iter().map(|work| {
                let over = !work.may_act();
                let waits = work.waits_for.is_some();
                let line = work.cause.clone();
                let person = work.person.clone();
                let skill = work.skill.clone();
                (
                    work.id,
                    Work {
                        over,
                        waits,
                        line,
                        skill,
                        person,
                    },
                )
            });
            let work: BTreeMap<u64, Work> = work.collect();
            // A change kept for an agent whose reply was lost goes once its work is over or gone.
            let goes_on = |id: &u64| work.get(id).is_some_and(|work| !work.over);
            (self.made.lock().expect("made")).retain(|(id, ..)| goes_on(id));
            *self.work.lock().expect("work") = work;
        }
    }

    fn is_over(&self, task: u64) -> bool {
        let work = self.work.lock().expect("work");
        work.get(&task).is_some_and(|work| work.over)
    }

    /// Asked with these calls (a test's, their servers named in the kernel's
    /// place).
    pub(crate) fn with_calls(
        acts: Acts,
        search: Calls,
        eyes: Calls,
        computers: Calls,
        [accounts, account, change]: [Calls; 3],
        schedule: Calls,
        [ask, asked]: [Calls; 2],
    ) -> Self {
        Self {
            ask,
            asked,
            acts,
            search,
            eyes,
            computers,
            accounts,
            account,
            change,
            schedule,
            skills: task_yes::SKILLS.into(),
            state: PathBuf::new(),
            open: Arc::default(),
            lit: Arc::default(),
            work: Arc::default(),
            made: Arc::default(),
            me: None,
        }
    }

    /// One call's `answer`: `{ok: true, result}`, or `{ok: false, why}` for one
    /// that did not come off, with a `result` where part of it did. It has its
    /// own place in the reply, whose `ok` only says that the door took the
    /// call. An error is a call no agent may make, in words a model can go by. `given`: what is said once the
    /// answer is with the agent.
    pub fn call(
        &self,
        task: Option<u64>,
        name: &str,
        args: &Value,
        given: &Given,
    ) -> Result<Value, Error> {
        RobotTool::check(name, args, ToolCaller::Agent)
            .map_err(|why| Error::new(ErrorCode::BadRequest, why))?;
        // `pai-act` takes no agent's act without its work: a person's stop
        // holds it by when that work was asked for.
        let task = task.ok_or_else(|| Error::new(ErrorCode::BadRequest, NO_TASK))?;
        // `pai-act`'s own word for it.
        let over = || Ok(json!({"answer": failed("stopped")}));
        if self.is_over(task) {
            return over();
        }
        let timer = (name == "timer").then(|| timer_tool::of(args));
        let timer = timer
            .transpose()
            .map_err(|why| Error::new(ErrorCode::BadRequest, why))?;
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
                    Ended::Short(why) => failed(&why),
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
            "see" => self.see(0),
            "look" => self.look(&call, args),
            "status" => self.status(task, args["of"].as_str().unwrap_or_default()),
            "account" => self.account(task, args),
            "account_change" => self.change_account(task, args, given),
            "ask_person" => self.ask_person(task, args, given),
            "timer" => match timer {
                Some((name, args)) => self.timer(task, name, args),
                None => failed("away"),
            },
            // In the list for an agent, and not carried by this door.
            _ => failed("away"),
        };
        // No picture for work that ended while it was taken.
        if answer.get("pictures").is_some() && self.is_over(task) {
            return over();
        }
        Ok(json!({"answer": answer}))
    }

    /// The moves in the order given, each once the one before it has ended: its
    /// height, or an act of the library's. With a name that is neither nothing
    /// moves, and the answer has the names there are. The
    /// row goes on past one that came up short, and tells it. One refused, cut
    /// or dropped ends the row there, told with those done.
    fn moves(&self, call: &Going, args: &Value) -> Value {
        let (mut done, mut short) = (Vec::new(), Vec::new());
        let told = |done: &[&str], short: &[Value]| {
            let mut told = json!({"done": done});
            if !short.is_empty() {
                told["short"] = json!(short);
            }
            told
        };
        let row = args["moves"].as_array().into_iter().flatten();
        let row: Vec<&str> = row.filter_map(|asked| asked["name"].as_str()).collect();
        let Some(library) = self.acts.library() else {
            return failed("away");
        };
        let there = |name: &str| pai_msgs::stand_move(name).is_some() || library.has_move(name);
        if let Some(name) = row.iter().find(|name| !there(name)) {
            let mut said = failed("unknown_act");
            said["result"] =
                json!({"done": [], "at": name, "moves": status::moves(&library)["moves"]});
            return said;
        }
        for name in row {
            let ended = match pai_msgs::stand_move(name) {
                Some((height, share)) => {
                    let share = share.map(|share| (ActRequest::SHARE.to_owned(), json!(share)));
                    self.act(
                        call,
                        ActionKind::Body,
                        height,
                        share.into_iter().collect(),
                        true,
                    )
                }
                None => self.act(call, ActionKind::Act, name, Map::new(), true),
            };
            match ended {
                Ended::Done(_) | Ended::Lit(..) => done.push(name),
                Ended::Short(why) => short.push(json!({"name": name, "why": why})),
                Ended::Not(why, _) => {
                    let mut said = failed(&why);
                    said["result"] = told(&done, &short);
                    said["result"]["at"] = json!(name);
                    return said;
                }
            }
        }
        let why = short.last().filter(|_| done.is_empty());
        let mut said = why.map_or(json!({"ok": true}), |last| {
            failed(last["why"].as_str().unwrap_or("failed"))
        });
        said["result"] = told(&done, &short);
        said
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

    /// What is set up on the robot, as the talk tells a person of it.
    fn status(&self, task: u64, of: &str) -> Value {
        let asked = |calls: &Calls, ask: Value| {
            let said = calls.call_attached(&new_id(), &ask, None, 0, STATUS_WAIT);
            said.map(|(said, _)| said)
        };
        // What the world hasn't said since it began comes from the setting's own topic.
        let me = self.me.as_ref().and_then(|me| me.now());
        let me = me.unwrap_or_default();
        let mut told = match of {
            status::REPORTS => {
                let now = SystemTime::now().duration_since(UNIX_EPOCH);
                let state = self.kept::<ReportsState>(ReportsState::TOPIC);
                status::reports(state.as_ref(), now.map_or(0, |since| since.as_secs()))
            }
            status::SETTINGS => status::settings(
                self.volume().as_ref(),
                (me.language)
                    .or_else(|| self.kept(SetupLanguage::TOPIC))
                    .as_ref(),
                (me.voice).or_else(|| self.kept(SetupVoice::TOPIC)).as_ref(),
                self.kept::<GateSenses>(GateSenses::TOPIC)
                    .is_some_and(|gate| gate.open),
                self.kept(ConsentState::TOPIC).as_ref(),
            ),
            status::MOVES => match self.acts.library() {
                Some(library) => status::moves(&library),
                None => return failed("away"),
            },
            status::COMPUTER => match asked(&self.computers, json!({})) {
                Ok(answer) => status::computer(&answer),
                Err(_) => return failed("away"),
            },
            status::ACCOUNTS => {
                // For their owner alone, which `pai-services` judges by the
                // line the work was asked for in. Work nobody asked for has none.
                let work = self.work.lock().expect("work");
                let line = work.get(&task).and_then(|work| work.line.clone());
                drop(work);
                let Some(line) = line else {
                    return failed(ServicesLinkedReply::NOT_THE_OWNER);
                };
                match asked(&self.accounts, json!({"line": line})) {
                    Ok(answer) => status::accounts(answer),
                    Err(error) if error.to_string() == ServicesLinkedReply::NOT_THE_OWNER => {
                        return failed(ServicesLinkedReply::NOT_THE_OWNER);
                    }
                    Err(_) => return failed("away"),
                }
            }
            _ => return failed("away"),
        };
        if told["ok"] != true {
            return told;
        }
        if let Some(told) = told.as_object_mut() {
            told.remove("ok");
        }
        json!({"ok": true, "result": told})
    }

    /// The line work `task` was asked for in, once the skill it does names the account `service` in its
    /// own file ([`task_yes::reaches_account`]), and for a change that it may write there. And whether that
    /// skill is the lamp's own.
    fn may_reach(
        &self,
        task: u64,
        service: &str,
        change: bool,
    ) -> Result<(String, bool), &'static str> {
        // Work is told before it is handed over: not heard of yet.
        let work = self.work.lock().expect("work").get(&task).cloned();
        let work = work.ok_or("away")?;
        let skill = work.skill.ok_or(NOT_IN_SKILL)?;
        let line = work.line.ok_or(ServicesLinkedReply::NOT_THE_OWNER)?;
        let own = task_yes::reaches_account(&self.state, &self.skills, &skill, service, change)?;
        Ok((line, own))
    }

    /// One read in an account the person linked, for a skill whose own file names it. What comes is the
    /// account's data.
    fn account(&self, task: u64, args: &Value) -> Value {
        let service = args["service"].as_str().unwrap_or_default();
        let (line, lamps_own) = match self.may_reach(task, service, false) {
            Ok(may) => may,
            Err(why) => return failed(why),
        };
        let mut read = args["with"].as_object().cloned().unwrap_or_default();
        read.insert("service".to_owned(), json!(service));
        read.insert("what".to_owned(), args["what"].clone());
        let ask = ServicesReadRequest {
            line,
            args: json!(read),
            lamps_own,
        };
        let said =
            self.account
                .call_attached(&new_id(), &json!(ask), None, 0, crate::services::WAIT);
        let read = said
            .ok()
            .and_then(|(said, _)| serde_json::from_value::<ServicesReadReply>(said).ok())
            .filter(|read| read.check().is_ok());
        match read {
            Some(ServicesReadReply {
                result: Some(result),
                ..
            }) => json!({"ok": true, "result": result}),
            Some(ServicesReadReply { why: Some(why), .. }) => failed(&why),
            _ => failed("away"),
        }
    }

    /// One change in such an account, a mail or an event, for a skill that may write there. It is made
    /// ready, all of it is put to the person as the agent's question, and it is done once they said yes
    /// to it, as it still is then (contract 0.328). The agent is told their words and what came of it.
    fn change_account(&self, task: u64, args: &Value, given: &Given) -> Value {
        let service = args["service"].as_str().unwrap_or_default();
        let line = match self.may_reach(task, service, true) {
            Ok((line, _)) => line,
            Err(why) => return failed(why),
        };
        let mut change = args["with"].as_object().cloned().unwrap_or_default();
        change.insert("service".to_owned(), json!(service));
        change.insert("action".to_owned(), args["what"].clone());
        let ask = |agreed: Option<WouldDo>| {
            let ask = ServicesChangeRequest {
                line: line.clone(),
                args: json!(change),
                agreed,
            };
            let said = self
                .change
                .call_attached(&new_id(), &json!(ask), None, 0, CHANGE_WAIT);
            said.map(|(said, _)| {
                let reply = serde_json::from_value::<ServicesChangeReply>(said).ok();
                (reply.filter(|reply| reply.check().is_ok())).unwrap_or_default()
            })
        };
        // Made already on their yes, or under way, and the agent's tools ended before the reply came: it
        // gets that reply, or `unsure` while under way, and nobody is asked. Found by what the agent asked
        // for, as what it would do is read from the account as it is now, and an event moved reads anew.
        let key = json!(change);
        let kept = || {
            let reply = self.kept_change(task, &key)?;
            self.once_reached(task, key.clone(), reply.clone(), given);
            Some(reply)
        };
        if let Some(reply) = kept() {
            return reply;
        }
        let would = match ask(None) {
            Ok(ServicesChangeReply {
                would: Some(would), ..
            }) => would,
            Ok(ServicesChangeReply { why: Some(why), .. }) => return failed(&why),
            _ => return failed("away"),
        };
        // Making it ready takes a while, and the call that lost its reply may have had its yes meanwhile.
        if let Some(reply) = kept() {
            return reply;
        }
        let (question, answer) = match self
            .ask_change(json!({"id": task}), &would.read_back, &would.goes_to)
            .and_then(|question| Ok((self.answer_to(&question)?, question)))
        {
            Ok((answer, question)) => (question, answer),
            Err(code) => return failed(&code),
        };
        let mut said = json!({"they_said": answer["words"], "yes": answer["yes"]});
        if answer["yes"] != true {
            self.once_given(question, given);
            return json!({"ok": true, "result": said});
        }
        // A stop said since is the newer word.
        if self.is_over(task) {
            return failed("stopped");
        }
        // Theirs is a yes to one change. Used up before it is made, it can't make a second one, whatever
        // becomes of this call; not used up, nothing is changed, and asked again it is still there. A call
        // whose agent's tools ended waits on beside the one that asked again: one of the two makes the change.
        match self.has_it(&question) {
            Ok(()) => {}
            Err(why) if why == "answered_already" => {
                // The other call has made it, or is making it: what came of it, or maybe.
                let reply = self.kept_change(task, &key).unwrap_or_else(maybe);
                self.once_reached(task, key, reply.clone(), given);
                return reply;
            }
            Err(_) => return failed("away"),
        }
        // Asked anew, theirs may be a second yes to what the other call is making or has made: one change.
        if let Some(reply) = self.claim(task, &key) {
            self.once_reached(task, key, reply.clone(), given);
            return reply;
        }
        let (mut not, unsure) = match ask(Some(would)) {
            Ok(ServicesChangeReply {
                done: Some(done), ..
            }) => {
                said["done"] = done;
                let reply = json!({"ok": true, "result": said});
                self.keep(task, &key, reply.clone());
                self.once_reached(task, key, reply.clone(), given);
                return reply;
            }
            Ok(ServicesChangeReply {
                why: Some(why),
                unsure,
                ..
            }) => (failed(&why), unsure),
            Err(error) if error.kind() != io::ErrorKind::TimedOut => (failed("away"), false),
            _ => (failed("uncertain"), true),
        };
        not["result"] = said;
        // The service may have made the change even though no confirmation came.
        if unsure {
            not["unsure"] = true.into();
            self.keep(task, &key, not.clone());
            self.once_reached(task, key, not.clone(), given);
        } else {
            // Surely not made: asked again, it is a new question.
            let made = &mut self.made.lock().expect("made");
            made.retain(|(id, it, _)| !(*id == task && *it == key));
        }
        not
    }

    /// The reply kept for work `task`'s change `key`, `unsure` while it is under way.
    fn kept_change(&self, task: u64, key: &Value) -> Option<Value> {
        let made = self.made.lock().expect("made");
        let mut made = made.iter().filter(|(id, it, _)| *id == task && it == key);
        made.next()
            .map(|(.., reply)| reply.clone().unwrap_or_else(maybe))
    }

    /// Work `task`'s change `key` is under way from now, unless another call has it: what came of that.
    fn claim(&self, task: u64, key: &Value) -> Option<Value> {
        let mut made = self.made.lock().expect("made");
        if let Some((.., reply)) = made.iter().find(|(id, it, _)| *id == task && it == key) {
            return Some(reply.clone().unwrap_or_else(maybe));
        }
        made.push((task, key.clone(), None));
        None
    }

    /// This came of work `task`'s change `key`.
    fn keep(&self, task: u64, key: &Value, reply: Value) {
        let mut made = self.made.lock().expect("made");
        made.retain(|(id, it, _)| !(*id == task && it == key));
        made.push((task, key.clone(), Some(reply)));
    }

    /// Once `reply` is with the agent, the change it tells of is let go. One under way stays, and so does
    /// one whose reply has changed since.
    fn once_reached(&self, task: u64, key: Value, reply: Value, given: &Given) {
        let made = self.made.clone();
        given.then(move || {
            let gone =
                |(id, it, said): &Made| *id == task && *it == key && said.as_ref() == Some(&reply);
            made.lock().expect("made").retain(|made| !gone(made));
        });
    }

    /// A question for whoever gave the work, and their answer: waited for as an act's end is, for as
    /// long as the question stands and the work goes on. `pai-tasks` has it asked, by `tasks/progress`.
    fn ask_person(&self, task: u64, args: &Value, given: &Given) -> Value {
        let question = args["question"].as_str().unwrap_or_default();
        let question = self.begin_question(json!({"id": task, "question": question, "say": []}));
        match question.and_then(|question| Ok((self.answer_to(&question)?, question))) {
            Ok((answer, question)) => {
                self.once_given(question, given);
                json!({"ok": true, "result": {"they_said": answer["words"], "yes": answer["yes"]}})
            }
            Err(code) => failed(&code),
        }
    }

    /// `pai-tasks` is told that the agent has the answer to `question` once it is there: until then the same
    /// asked again gets it. An agent whose tools ended meanwhile is told to ask again word for word, and the
    /// person had to say it twice.
    fn once_given(&self, question: Question, given: &Given) {
        let tools = self.clone();
        given.then(move || {
            if let Err(why) = tools.has_it(&question) {
                eprintln!("pai-control: that the agent has its answer wasn't taken: {why}");
            }
        });
    }

    fn has_it(&self, question: &Question) -> Result<(), String> {
        let it = json!({"id": question.task, "word": question.word, "finish": true});
        ask_tasks(&self.asked, it).map(|_| ())
    }

    /// A script and an agent owe the same question, including every address.
    pub(crate) fn ask_change(
        &self,
        mut work: Value,
        read_back: &str,
        goes_to: &[String],
    ) -> Result<Question, String> {
        work["question"] = json!(format!("Shall I do this? {read_back}"));
        work["say"] = json!(goes_to);
        self.begin_question(work)
    }

    fn begin_question(&self, work: Value) -> Result<Question, String> {
        let reply = ask_tasks(&self.ask, work.clone()).map_err(|why| {
            if pai_msgs::is_code(&why) {
                why
            } else {
                "away".to_owned()
            }
        })?;
        let task = reply["id"].as_u64().ok_or("bad_reply")?;
        let word = reply["word"].as_u64().ok_or("bad_reply")?;
        if task == 0 || word == 0 || work.get("id").is_some_and(|id| *id != task) {
            return Err("bad_reply".to_owned());
        }
        Ok(Question {
            task,
            word,
            run: work["run"].as_str().map(str::to_owned),
            until_us: work["until_us"].as_u64(),
        })
    }

    /// Retire just this question. Never repeat a write if the report is lost.
    pub(crate) fn finish_change(&self, question: &Question, result: &str) {
        let finish = json!({"run":question.run,"id":question.task,"word":question.word,"finish":true,"result":result});
        if ask_tasks(&self.asked, finish).is_err() {
            eprintln!("pai-control: could not retire the skill's question");
        }
    }

    pub(crate) fn answer_to(&self, question: &Question) -> Result<Value, String> {
        let Question {
            task,
            word,
            ref run,
            until_us,
        } = *question;
        let mut poll = json!({"id": task, "word": word});
        if let Some(run) = run {
            poll["run"] = json!(run);
        }
        loop {
            std::thread::sleep(LOOK);
            if self.is_over(task) {
                return Err("stopped".to_owned());
            }
            let waits = |work: &Work| work.waits;
            let work = self
                .work
                .lock()
                .expect("work")
                .get(&task)
                .is_some_and(waits);
            // A script's question can outlive the script. Its own task stays
            // until finish, so only the private answer settles that wait.
            if work && run.is_none() {
                continue;
            }
            match ask_tasks(&self.asked, poll.clone()) {
                Ok(said) if said["id"] != task || said["word"] != word => {
                    return Err("bad_reply".to_owned());
                }
                Ok(mut said) if said["answer"].is_object() => {
                    if self.is_over(task) {
                        return Err("stopped".to_owned());
                    }
                    return Ok(said["answer"].take());
                }
                // Tasks closes an unanswered question and keeps a timely answer.
                // A reply that it still waits can cross that answer on the bus.
                Ok(_) => {}
                Err(code) if ["no_answer", "not_asked"].contains(&code.as_str()) => {
                    return Err(code);
                }
                // Only use the clock when tasks cannot tell us.
                Err(_) if until_us.is_some_and(|end| pai_bus::monotonic_us() >= end) => {
                    return Err("no_answer".to_owned());
                }
                Err(_) => std::thread::sleep(LISTEN),
            }
        }
    }

    /// One of the schedule's functions, for the person who asked for the work:
    /// what it sets is kept as theirs, or the room's when nobody could tell.
    /// `pai-schedule` lets it change only what it set itself, by the work that
    /// `pai-act`, or the list's own claim here, names.
    fn timer(&self, task: u64, name: &str, args: Map<String, Value>) -> Value {
        let work = self.work.lock().expect("work");
        // Work is told before it is handed over, so this door has not heard
        // yet whose it is: never taken for nobody's.
        let Some(person) = work.get(&task).map(|work| work.person.clone()) else {
            return failed("away");
        };
        drop(work);
        let caller = ScheduleCaller {
            asker: ScheduleAsker {
                person: person.clone(),
                owner: false,
            },
            setter: person,
            everyone: false,
        };
        if name == timer_tool::LIST {
            return self.timers(task, &caller);
        }
        let request = ActRequest {
            caller: Some(caller),
            ..asks(&new_id(), task, ActionKind::Call, name, args)
        };
        let reply = match self.acts.send(&request) {
            Ok(reply) => reply,
            // It may have been set all the same, and is not taken back: the
            // agent reads the list before it asks again.
            Err(error) if error.kind() == io::ErrorKind::TimedOut => return failed("uncertain"),
            Err(_) => return failed("away"),
        };
        if reply.turn != "refused" {
            return json!({"ok": true, "result": reply.result.unwrap_or_else(|| json!({}))});
        }
        let mut said = failed(reply.why.as_deref().unwrap_or("refused"));
        if let Some(words) = reply.result {
            said["result"] = words;
        }
        said
    }

    /// All that `caller` may hear of, the pages of the schedule's list put
    /// together.
    fn timers(&self, task: u64, caller: &ScheduleCaller) -> Value {
        let mut items = Vec::new();
        let mut after = 0;
        loop {
            let ask = json!({"op": "call", "name": timer_tool::LIST, "args": {"after_id": after},
                "caller": caller, "claim": {"source": ActRequest::agents(task)}});
            let said = self
                .schedule
                .call_attached(&new_id(), &ask, None, 0, SCHEDULE_WAIT);
            let Ok((mut page, _)) = said else {
                return failed("away");
            };
            if page["ok"] != true {
                let mut said = failed(page["code"].as_str().unwrap_or("failed"));
                said["result"] = json!({"error": page["error"]});
                return said;
            }
            let mut list = page["result"].take();
            if let Some(more) = list["items"].as_array_mut() {
                items.append(more);
            }
            match list["next_after_id"].as_u64() {
                Some(next) if next > after => after = next,
                _ => {
                    list["items"] = json!(items);
                    return json!({"ok": true, "result": list});
                }
            }
        }
    }

    /// How loud it is set, by `world/state`.
    fn volume(&self) -> Option<SpeakerVolume> {
        let world = self.kept::<WorldView>(WorldState::TOPIC)?;
        world.signals?.now.volume
    }

    /// The value `topic` keeps, while it is in date.
    fn kept<T: serde::de::DeserializeOwned>(&self, topic: &str) -> Option<T> {
        let message = self.acts.bus().latest(topic).ok()??;
        (!message.expired).then(|| message.parse().ok())?
    }

    /// Turns the head there, then what is there: the body says a look is done
    /// once it is there, and holds it, so the first picture taken after that
    /// is the one asked for.
    fn look(&self, call: &Going, args: &Value) -> Value {
        let at = args["at"].as_str().unwrap_or_default();
        // The whole-arm looks of `body/move`, and the turn to a face.
        let name = match at {
            "person" => "look_at_face".to_owned(),
            at => format!("aim_{at}"),
        };
        match self.act(call, ActionKind::Body, &name, Map::new(), true) {
            Ended::Done(_) | Ended::Lit(..) => self.see(pai_bus::monotonic_us()),
            Ended::Short(why) | Ended::Not(why, _) => failed(&why),
        }
    }

    /// The camera's first picture taken since `since_us`, from the eyes. They
    /// judge each ask as they do the stream's: the camera's slide and the
    /// person's yes to being looked at.
    fn see(&self, since_us: u64) -> Value {
        loop {
            match self.picture() {
                // One from the way there. A camera that gives no newer one is
                // told as none by the eyes ([`camera_glimpse::FRESH`]).
                Ok((seen, _)) if seen.at_us < since_us => std::thread::sleep(LOOK),
                Ok((seen, picture)) => {
                    let age_ms = pai_bus::monotonic_us().saturating_sub(seen.at_us) / 1_000;
                    let mut result = json!({"seen_ms_ago": age_ms});
                    if let Some(points) = self.head_points(&seen) {
                        result["head_points"] = json!(points);
                    }
                    return json!({"ok": true, "result": result,
                        "pictures": [STANDARD.encode(picture)]});
                }
                Err(why) => return failed(why),
            }
        }
    }

    /// Where the head points, in words, from the joints as the body said them last. None when that is
    /// older than the picture by more than a picture may be old. By the time of day: the body counts
    /// its `at_us` from its own start, and the eyes theirs from the lamp's.
    fn head_points(&self, seen: &Glimpse) -> Option<String> {
        let said = self.acts.bus().latest(JointState::TOPIC).ok()??;
        let fresh = camera_glimpse::FRESH.as_millis() as u64;
        if said.header.at_unix_ms.saturating_add(fresh) < seen.at_unix_ms {
            return None;
        }
        let joints: JointState = said.parse().ok()?;
        let mut angles = [0.0; JOINTS.len()];
        for (angle, joint) in angles.iter_mut().zip(JOINTS) {
            let at = joints.name.iter().position(|name| name == joint)?;
            *angle = *joints.position.get(at)?;
        }
        let (left, up) = pai_body::aim::points(angles);
        let side = |degrees: f64, more: &str, less: &str| {
            let word = if degrees < 0.0 { less } else { more };
            format!("{:.0} degrees {word}", degrees.abs())
        };
        Some(format!(
            "{}, {}",
            side(left, "left", "right"),
            side(up, "up", "down")
        ))
    }

    /// The camera's newest picture, or why there is none.
    fn picture(&self) -> Result<(Glimpse, Vec<u8>), &'static str> {
        let asked = json!({"longest": SEEN_SIDE});
        let most = camera_glimpse::MOST_BYTES;
        let given = self
            .eyes
            .call_attached(&new_id(), &asked, None, most, SEE_WAIT);
        let (said, picture) = given.map_err(|error| {
            let none = error.to_string().contains(camera_glimpse::NONE);
            if none { "no_picture" } else { "away" }
        })?;
        let said = serde_json::from_value::<Glimpse>(said).ok();
        (said.filter(Glimpse::check)).zip(picture).ok_or("away")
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
                eprintln!("pai-control: act/progress not read: {error}");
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
        let reply = self.acts.send(&asks(id, task, kind, what, args));
        reply.map_err(|error| acts::unsaid(&error).to_owned())
    }
}

/// An agent's act for the work `task`, as `pai-act` is asked for it.
fn asks(id: &str, task: u64, kind: ActionKind, what: &str, args: Map<String, Value>) -> ActRequest {
    let args = args.into_iter().collect();
    ActRequest {
        task: Some(task),
        ..acts::request(id, ActFrom::Agent, kind, what, args)
    }
}

/// An act's own word of its end, as an agent is told it.
fn went(end: RobotOutcome) -> Ended {
    match (end.outcome, end.why) {
        (Went::Did, _) => Ended::Done(json!({"ok": true, "result": {}})),
        (Went::Failed, why) => Ended::Short(why.unwrap_or_else(|| "failed".into())),
        (_, Some(why)) => Ended::Not(why, None),
        (Went::Cut, None) => Ended::Not("cut".into(), None),
        (Went::Dropped, None) => Ended::Not("dropped".into(), None),
    }
}

fn failed(why: &str) -> Value {
    json!({"ok": false, "why": why})
}

/// A change that may have gone through: the agent checks the account before trying again.
fn maybe() -> Value {
    let mut not = failed("uncertain");
    not["unsure"] = true.into();
    not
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
    use pai_msgs::{ActLibrary, ActNow, NamedAct};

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

    fn calls_as_root(bus: &Bus, service: &str, stem: &str, unit: &'static str) -> Calls {
        let as_root: &'static [Writer] = Box::leak(Box::new([Writer::new(unit, "root")]));
        let named = Arc::new(move || -> pai_bus::Namer { Box::new(move |_| Some(named(unit))) });
        Calls::new_private_from_naming(bus, service, stem, SOURCE, as_root, named)
    }

    fn eyes_calls(bus: &Bus) -> Calls {
        const EYES_AS_ROOT: &[Writer] = &[Writer::new("pai-eyes.service", "root")];
        Calls::new_private_from_naming(
            bus,
            camera_glimpse::SERVICE,
            camera_glimpse::TYPE,
            SOURCE,
            EYES_AS_ROOT,
            Arc::new(|| Box::new(|_| Some(named("pai-eyes.service")))),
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
            let mut tools = Tools::with_calls(
                acts.clone(),
                search_calls(&bus),
                eyes_calls(&bus),
                calls_as_root(
                    &bus,
                    status::COMPUTERS,
                    status::COMPUTERS_TYPE,
                    "pai-tasks.service",
                ),
                [
                    calls_as_root(
                        &bus,
                        ServicesLinkedRequest::SERVICE,
                        ServicesLinkedRequest::STEM,
                        "pai-services.service",
                    ),
                    calls_as_root(
                        &bus,
                        ServicesReadRequest::SERVICE,
                        ServicesReadRequest::STEM,
                        "pai-services.service",
                    ),
                    calls_as_root(
                        &bus,
                        ServicesChangeRequest::SERVICE,
                        ServicesChangeRequest::STEM,
                        "pai-services.service",
                    ),
                ],
                calls_as_root(&bus, SCHEDULE.0, SCHEDULE.1, "pai-schedule.service"),
                [ASK, ASKED]
                    .map(|(name, kind)| calls_as_root(&bus, name, kind, "pai-tasks.service")),
            );
            tools.skills = dir.0.join("skills");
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
            let mut told = pai_ipc::act_ends::ActEnds::on(&bus, "act").unwrap();
            let mut now = bus
                .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
                .unwrap();
            let mut library = bus
                .publisher_declared(ActLibrary::TOPIC, &ActLibrary::declaration(), "act")
                .unwrap();
            let acts_there = ActLibrary {
                acts: ["nod", "bob", "headshake", "happy_wiggle", "whisper"]
                    .map(|name| NamedAct {
                        name: name.into(),
                        line: format!("What {name} shows."),
                        digest: "0".repeat(64),
                        open: false,
                        voice: None,
                        voice_only: name == "whisper",
                        says: Vec::new(),
                        reflex: false,
                    })
                    .into(),
            };
            let mut tell = move || library.publish_json(pai_bus::monotonic_us(), &acts_there);
            tell().unwrap();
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
                    told.tell(end.at_us, &end).unwrap();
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
                        tell().unwrap();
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
        tools.call(task, name, args, &Given::default()).unwrap()["answer"].take()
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
        let moves = json!({"moves": [{"name": "nod"}, {"name": "sit"}, {"name": "lower"}]});
        let said = act.call(Some(7), "move", &moves);
        assert_eq!(
            said,
            json!({"ok": true, "result": {"done": ["nod", "sit", "lower"]}})
        );
        assert!(began.elapsed() >= Duration::from_millis(240));
        let asked = act.asked();
        let whats: Vec<_> = asked.iter().map(|a| a.action.what.as_str()).collect();
        assert_eq!(whats, ["nod", "fold", "stand"]);
        let kinds: Vec<_> = asked.iter().map(|a| a.action.kind).collect();
        assert_eq!(kinds, [ActionKind::Act, ActionKind::Body, ActionKind::Body]);
        assert!(asked[0].action.args.is_empty() && asked[1].action.args.is_empty());
        assert_eq!(asked[2].share(), Some(60));
        // Who asks and for what work is the door's word.
        assert!(
            asked
                .iter()
                .all(|a| a.from == ActFrom::Agent && a.task == Some(7) && a.asked_by.is_none())
        );
        assert!(act.tools.open.lock().unwrap().is_empty());
    }

    /// The body has a `peek` and a `recoil` of its own: with no act of that name in the library no agent
    /// has them, and it is told what there is. `whisper` is only how words are said, and no move.
    #[test]
    fn a_move_the_library_does_not_have_moves_nothing() {
        let act = Act::new(Duration::ZERO, given, did);
        let there = act.call(Some(7), "status", &json!({"of": "moves"}))["result"]["moves"].take();
        let all = [
            "stand",
            "lower",
            "sit",
            "nod",
            "bob",
            "headshake",
            "happy_wiggle",
        ];
        assert_eq!(there, json!(all));
        for name in ["peek", "recoil", "fold", "aim_desk", "backflip", "whisper"] {
            let row = json!({"moves": [{"name": "nod"}, {"name": name}]});
            assert_eq!(
                act.call(Some(7), "move", &row),
                json!({"ok": false, "why": "unknown_act",
                    "result": {"done": [], "at": name, "moves": there}})
            );
        }
        assert!(act.asked().is_empty());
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

    /// A bumblebee's last bob went 22 of its 52 counts, and all it had shown was told as failed.
    #[test]
    fn a_row_goes_on_past_a_move_that_came_up_short_and_tells_it() {
        let act = Act::new(Duration::from_millis(5), given, |ask| {
            match ask.action.what.as_str() {
                "bob" => ("failed", Some("servo")),
                _ => did(ask),
            }
        });
        let row = |names: &[&str]| {
            let moves: Vec<_> = names.iter().map(|name| json!({"name": name})).collect();
            act.call(Some(7), "move", &json!({"moves": moves}))
        };
        let bob = json!({"name": "bob", "why": "servo"});
        assert_eq!(
            row(&["nod", "bob", "nod"]),
            json!({"ok": true, "result": {"done": ["nod", "nod"], "short": [bob]}})
        );
        assert_eq!(
            row(&["bob"]),
            json!({"ok": false, "why": "servo", "result": {"done": [], "short": [bob]}})
        );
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
    fn what_the_lamp_sees_is_the_eyes_picture_or_none_and_takes_no_turn() {
        let act = Act::new(Duration::ZERO, given, did);
        let ask = || act.call(Some(7), "see", &json!({}));
        assert_eq!(ask(), failed("away"), "with no eyes there");
        let bus = Bus::new(&act.dir.0).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            camera_glimpse::SERVICE,
            camera_glimpse::TYPE,
            "eyes",
            CONTROL,
            named("pai-control.service"),
        )
        .unwrap();
        let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_millis() as u64;
        let eyes = std::thread::spawn(move || {
            // The second is taken long after the body said its joints last.
            for at_unix_ms in [now, now + 10_000] {
                let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                assert_eq!(call.body, json!({"longest": SEEN_SIDE}));
                let said = json!({"width": 800, "height": 600, "at_us": pai_bus::monotonic_us(),
                    "at_unix_ms": at_unix_ms});
                let picture: Option<&[u8]> = Some(b"a jpeg");
                server.reply_attached(call, Ok(said), picture).unwrap();
            }
            let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
            let none = camera_glimpse::NONE.to_owned();
            server.reply(call, Err(none)).unwrap();
        });
        // The body as it says itself: standing, its base turned an eighth of a turn to its left, which is fewer counts.
        let counts = [1536, 2657, 2602, 2048, 1772];
        let position =
            counts.map(|count: i32| f64::from(count - 2048) * std::f64::consts::TAU / 4096.0);
        let joints = JointState {
            name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
                .map(str::to_owned)
                .to_vec(),
            position: position.to_vec(),
            velocity: Vec::new(),
            effort: Vec::new(),
            commanded: Vec::new(),
        };
        bus.publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
            .unwrap()
            // As the body stamps it: from its own start, a moment ago.
            .publish_json(1, &joints)
            .unwrap();
        let seen = ask();
        assert_eq!(seen["pictures"], json!([STANDARD.encode(b"a jpeg")]));
        assert_eq!(seen["ok"], true);
        assert!(seen["result"]["seen_ms_ago"].as_u64().unwrap() < 5_000);
        let points = seen["result"]["head_points"].as_str().unwrap();
        assert!(points.contains(" degrees left, "), "{points}");
        let points = &ask()["result"]["head_points"];
        assert_eq!(*points, Value::Null, "the body has gone quiet");
        assert_eq!(ask(), failed("no_picture"), "the slide, or no yes");
        eyes.join().unwrap();
        assert!(act.asked().is_empty());
    }

    /// The picture is of where it looks, never one from the way there.
    #[test]
    fn a_look_is_answered_with_the_first_picture_taken_there() {
        let act = Act::new(Duration::from_millis(100), given, did);
        let bus = Bus::new(&act.dir.0).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            camera_glimpse::SERVICE,
            camera_glimpse::TYPE,
            "eyes",
            CONTROL,
            named("pai-control.service"),
        )
        .unwrap();
        let before = pai_bus::monotonic_us();
        let eyes = std::thread::spawn(move || {
            let pictures: [(&[u8], bool); 3] = [(b"way", false), (b"way", false), (b"there", true)];
            for (picture, there) in pictures {
                let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                let at_us = if there {
                    pai_bus::monotonic_us()
                } else {
                    before
                };
                let said = json!({"width": 800, "height": 600, "at_us": at_us,
                    "at_unix_ms": 1_766_000_000_000_u64});
                server
                    .reply_attached(call, Ok(said), Some(picture))
                    .unwrap();
            }
        });
        let seen = act.call(Some(7), "look", &json!({"at": "desk"}));
        assert_eq!(seen["pictures"], json!([STANDARD.encode(b"there")]));
        assert_eq!(
            seen["result"]["head_points"],
            Value::Null,
            "with no body said"
        );
        eyes.join().unwrap();
        act.call(Some(7), "look", &json!({"at": "person"}));
        let asked = act.asked();
        let names: Vec<&str> = asked.iter().map(|ask| ask.action.what.as_str()).collect();
        assert_eq!(names, ["aim_desk", "look_at_face"]);
    }

    fn work(tasks: &[(u64, &str)]) -> TasksProgress {
        let tasks: Vec<_> = (tasks.iter())
            .map(|(id, status)| json!({"id": id, "status": status, "line_us": 1}))
            .collect();
        serde_json::from_value(json!({"store_id": "0".repeat(32), "tasks": tasks})).unwrap()
    }

    #[test]
    fn work_that_is_over_has_no_more_of_the_robot_until_it_goes_on_again() {
        let act = Act::new(Duration::ZERO, given, did);
        let nod = json!({"moves": [{"name": "nod"}]});
        for status in ["done", "failed", "stopped", "started"] {
            let mut jobs = work(&[(7, status), (8, "started")]);
            jobs.tasks[0].stop_requested = status == "started";
            act.tools.work(&jobs);
            for (name, args) in [("move", &nod), ("see", &json!({})), ("stop", &json!({}))] {
                assert_eq!(act.call(Some(7), name, args), failed("stopped"), "{name}");
            }
            assert_eq!(act.call(Some(8), "move", &nod)["ok"], true);
        }
        assert!(act.asked().iter().all(|ask| ask.task == Some(8)));
        act.tools.work(&work(&[(7, "started"), (8, "started")]));
        assert_eq!(act.call(Some(7), "move", &nod)["ok"], true);
    }

    #[test]
    fn a_picture_taken_as_its_work_ended_is_not_given() {
        let act = Act::new(Duration::ZERO, given, did);
        let bus = Bus::new(&act.dir.0).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            camera_glimpse::SERVICE,
            camera_glimpse::TYPE,
            "eyes",
            CONTROL,
            named("pai-control.service"),
        )
        .unwrap();
        let tools = act.tools.clone();
        let eyes = std::thread::spawn(move || {
            let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
            tools.work(&work(&[(7, "stopped")]));
            let said = json!({"width": 800, "height": 600, "at_us": pai_bus::monotonic_us(),
                "at_unix_ms": 1_766_000_000_000_u64});
            server
                .reply_attached(call, Ok(said), Some(b"late"))
                .unwrap();
        });
        assert_eq!(act.call(Some(7), "see", &json!({})), failed("stopped"));
        eyes.join().unwrap();
    }

    #[test]
    fn what_is_set_up_is_told_and_the_accounts_only_for_the_line_that_asked() {
        let act = Act::new(Duration::ZERO, given, did);
        let status = |of: &str| act.call(Some(7), "status", &json!({"of": of}));
        // Nobody says any of it yet.
        assert_eq!(status("usage_reports"), failed("away"));
        assert_eq!(status("settings")["result"]["camera"], "shut");
        let bus = Bus::new(&act.dir.0).unwrap();
        let mut world = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "test")
            .unwrap();
        let forty = SpeakerVolume {
            at_floor: false,
            volume: 40,
            muted: false,
        };
        let mut view = pai_world::World::new().view(pai_bus::monotonic_us(), false);
        view.signals.as_mut().unwrap().now.volume = Some(forty);
        world.publish_json(pai_bus::monotonic_us(), &view).unwrap();
        let told = status("settings");
        assert_eq!(told["ok"], true);
        assert_eq!(told["result"]["volume"], 40);
        assert!(told["result"].get("ok").is_none());

        // Work nobody asked for in a line has no owner to be told.
        act.tools.work(&work(&[(7, "started")]));
        assert_eq!(status("accounts"), failed("not_the_owner"));
        let mut asked = work(&[(7, "started")]);
        asked.tasks[0].cause = Some("l-9".into());
        act.tools.work(&asked);
        let serve =
            |service: &'static str, stem: &'static str, answers: Vec<Result<Value, String>>| {
                let caller = named("pai-control.service");
                let mut server =
                    Server::bind_private_for_test(&bus, service, stem, "test", CONTROL, caller)
                        .unwrap();
                std::thread::spawn(move || {
                    let mut asked = Vec::new();
                    for answer in answers {
                        let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                        asked.push(call.body.clone());
                        server.reply(call, answer).unwrap();
                    }
                    asked
                })
            };
        let accounts = serve(
            ServicesLinkedRequest::SERVICE,
            ServicesLinkedRequest::STEM,
            vec![
                Ok(json!({"linked": [{"name": "Gmail"}]})),
                Err(ServicesLinkedReply::NOT_THE_OWNER.into()),
            ],
        );
        let gmail = json!({"ok": true, "result": {"linked": ["Gmail"]}});
        assert_eq!(status("accounts"), gmail);
        assert_eq!(status("accounts"), failed("not_the_owner"));
        assert_eq!(accounts.join().unwrap(), vec![json!({"line": "l-9"}); 2]);
        let computers = serve(
            status::COMPUTERS,
            status::COMPUTERS_TYPE,
            vec![Ok(json!({"signed_in": "yes", "targets": [
                {"alias": "office", "engine": "codex", "name": "Sam's Mac"}]}))],
        );
        let told = status("computer");
        assert_eq!(told["result"]["computers"][0]["computer"], "Sam's Mac");
        computers.join().unwrap();
        assert!(act.asked().is_empty(), "a read takes no turn");
    }

    /// An agent reads the accounts its skill's own file names, for the line its work was asked for in,
    /// and no others.
    #[test]
    fn an_account_is_read_for_the_skill_that_names_it() {
        let act = Act::new(Duration::ZERO, given, did);
        let skills = act.dir.0.join("skills");
        for (skill, services) in [("calendar", "google_calendar = \"read\""), ("act", "")] {
            let folder = skills.join(skill);
            std::fs::create_dir_all(&folder).unwrap();
            let page = format!("---\nname: {skill}\ndescription: Someone asks.\n---\nDo it.\n");
            std::fs::write(folder.join("SKILL.md"), page).unwrap();
            let file = format!(
                "page = true\nkind = \"core\"\n[permissions]\nservices = {{ {services} }}\n"
            );
            std::fs::write(folder.join("skill.toml"), file).unwrap();
        }
        let read = |task: u64, service: &str| {
            let args = json!({"service": service, "what": "events", "with": {"day": "today", "service": "gmail"}});
            act.call(Some(task), "account", &args)
        };
        assert_eq!(read(7, "google_calendar"), failed("away"), "not heard of");
        let mut asked = work(&[
            (7, "started"),
            (8, "started"),
            (9, "started"),
            (10, "started"),
        ]);
        for (at, skill, line) in [
            (0, Some("calendar"), Some("l-9")),
            (1, Some("act"), Some("l-9")),
            (2, None, Some("l-9")),
            (3, Some("calendar"), None),
        ] {
            asked.tasks[at].skill = skill.map(str::to_owned);
            asked.tasks[at].cause = line.map(str::to_owned);
        }
        act.tools.work(&asked);
        assert_eq!(read(7, "gmail"), failed(NOT_IN_SKILL));
        assert_eq!(read(8, "google_calendar"), failed(NOT_IN_SKILL));
        assert_eq!(read(9, "google_calendar"), failed(NOT_IN_SKILL));
        assert_eq!(read(10, "google_calendar"), failed("not_the_owner"));

        let bus = Bus::new(&act.dir.0).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            ServicesReadRequest::SERVICE,
            ServicesReadRequest::STEM,
            "test",
            CONTROL,
            named("pai-control.service"),
        )
        .unwrap();
        let services = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in [
                json!({"result": {"quoted": [1]}}),
                json!({"why": "It isn't linked."}),
            ] {
                let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                asked.push(call.body.clone());
                server.reply(call, Ok(answer)).unwrap();
            }
            asked
        });
        let came = json!({"ok": true, "result": {"quoted": [1]}});
        assert_eq!(read(7, "google_calendar"), came);
        assert_eq!(read(7, "google_calendar"), failed("It isn't linked."));
        // The account that was judged is the one that is asked for.
        let of = json!({"service": "google_calendar", "what": "events", "day": "today"});
        assert_eq!(
            services.join().unwrap(),
            vec![json!({"line": "l-9", "args": of, "lamps_own": true}); 2]
        );
        assert!(act.asked().is_empty(), "a read takes no turn");
    }

    #[test]
    fn a_runs_held_change_asks_and_only_its_own_yes_goes_back_to_services() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixListener;
        let act = Act::new(Duration::ZERO, given, did);
        let bus = Bus::new(&act.dir.0).unwrap();
        let [mut ask, mut asked] = [ASK, ASKED].map(|(name, kind)| {
            Server::bind_private_for_test(
                &bus,
                name,
                kind,
                "test",
                CONTROL,
                named("pai-control.service"),
            )
            .unwrap()
        });
        let address = "ben@example.test";
        let text = "Mail to ben@example.test about dinner.";
        let socket = act.dir.0.join("service.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let mut services = crate::services::Services::new(socket);
        services.questions = Some(act.tools.clone());
        let request = json!({"op":"call","name":"service_write","skill":"post","run":"task-1",
            "args":{"question":"different","yes":true,"receipt":"forged","id":55}});
        // A zero deadline puts the first read after expiry without sleeping.
        // Tasks can still have a timely answer. Services may already have lost
        // its receipt, in which case the same work must report failure.
        let yes = || Ok(json!({"id":7,"word":5,"answer":{"yes":true}}));
        let no = || Ok(json!({"id":7,"word":5,"answer":{"yes":false}}));
        let cases = [
            (u64::MAX, yes(), Some("done")),
            (u64::MAX, no(), Some("cancelled")),
            (
                u64::MAX,
                Ok(json!({"id":7,"word":6,"answer":{"yes":true}})),
                Some("cancelled"),
            ),
            (0, yes(), Some("done")),
            (0, no(), Some("cancelled")),
            (0, yes(), Some("failed")),
            (0, Err("no_answer".to_owned()), None),
            (0, Err("not_asked".to_owned()), None),
            (u64::MAX, Err("nobody_to_ask".to_owned()), None),
        ];
        let replies = cases.each_ref().map(|(until, _, end)| (*until, *end));
        let (tx, rx) = std::sync::mpsc::channel();
        let account = std::thread::spawn(move || {
            for (i, (until_us, end)) in replies.into_iter().enumerate() {
                for prepare in [true, false] {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut line = String::new();
                    BufReader::new(&stream).read_line(&mut line).unwrap();
                    let body: Value = serde_json::from_str(&line).unwrap();
                    let reply = if prepare {
                        assert_eq!(body["ask_person"], true);
                        assert!(body.get("yes").is_none());
                        json!({"ok":true,"result":{"held":true,"sent":false,"read_back":text},
                            "question":{"receipt":format!("private-{i}"),"goes_to":[address],"until_us":until_us}})
                    } else {
                        assert_eq!(body["op"], "answer_person");
                        assert_eq!(body["run"], "task-1");
                        assert_eq!(body["skill"], "post");
                        assert_eq!(body["receipt"], format!("private-{i}"));
                        assert_eq!(body["sha256"], pai_services::serve::read_back_sha256(text));
                        tx.send(body["yes"].clone()).unwrap();
                        if end == Some("failed") {
                            json!({"ok":false,"error":"no such write waiting"})
                        } else {
                            json!({"ok":true,"result":{"sent":body["yes"]}})
                        }
                    };
                    writeln!(stream, "{reply}").unwrap();
                }
            }
        });
        let wait = Duration::from_secs(5);
        for (_, answer, end) in cases {
            let start = services.clone();
            let line = request.to_string();
            let script = std::thread::spawn(move || start.call(&line));
            let q = ask.recv(wait).unwrap().unwrap();
            assert_eq!(q.body["run"], "task-1");
            assert_eq!(q.body["skill"], "post");
            assert!(q.body.get("id").is_none());
            assert_eq!(q.body["question"], format!("Shall I do this? {text}"));
            assert_eq!(q.body["say"], json!([address]));
            if matches!(&answer, Err(code) if code == "nobody_to_ask") {
                ask.reply(q, answer).unwrap();
                assert!(script.join().unwrap().is_err());
            } else {
                ask.reply(q, Ok(json!({"id":7,"word":5}))).unwrap();
                assert_eq!(
                    script.join().unwrap().unwrap(),
                    json!({"result":{"held":true,"sent":false,"read_back":text}})
                );
                let poll = asked.recv(wait).unwrap().unwrap();
                assert_eq!(poll.body["id"], 7);
                assert_eq!(poll.body["word"], 5);
                assert_eq!(poll.body["run"], "task-1");
                asked.reply(poll, answer).unwrap();
                if let Some(result) = end {
                    let finish = asked.recv(wait).unwrap().unwrap();
                    assert_eq!(
                        finish.body,
                        json!({"id":7,"word":5,"run":"task-1","finish":true,"result":result})
                    );
                    asked
                        .reply(finish, Ok(json!({"id":7,"word":5,"finished":true})))
                        .unwrap();
                }
            }
            assert_eq!(
                rx.recv_timeout(wait).unwrap(),
                matches!(end, Some("done" | "failed"))
            );
        }
        assert!(asked.recv(Duration::ZERO).unwrap().is_none());
        account.join().unwrap();
    }

    /// The agent's question waits until the person answered, and gives it their words and whether
    /// those were a yes. One that can't be asked, or that nobody answered, says why.
    #[test]
    fn a_question_waits_for_the_persons_answer() {
        let act = Act::new(Duration::ZERO, given, did);
        act.tools.work(&work(&[(7, "started")]));
        let bus = Bus::new(&act.dir.0).unwrap();
        let mut servers = [ASK, ASKED].map(|(name, kind)| {
            let caller = named("pai-control.service");
            Server::bind_private_for_test(&bus, name, kind, "test", CONTROL, caller).unwrap()
        });
        let tasks = std::thread::spawn(move || {
            let mut asked = Vec::new();
            let yes =
                json!({"id": 7, "word": 5, "answer": {"words": "Yes, send it.", "yes": true}});
            for (of, says) in [
                (0, Ok(json!({"id": 7, "word": 5}))),
                (1, Ok(json!({"id": 7, "word": 5, "waits": true}))),
                (1, Err("busy".to_owned())),
                (1, Ok(yes)),
                (1, Ok(json!({"id": 7, "word": 5, "finished": true}))),
                (0, Err("nobody_to_ask".to_owned())),
                (0, Ok(json!({"id": 7, "word": 6}))),
                (1, Err("no_answer".to_owned())),
            ] {
                let call = servers[of].recv(Duration::from_secs(5)).unwrap().unwrap();
                asked.push(call.body.clone());
                servers[of].reply(call, says).unwrap();
            }
            asked
        });
        let given = Given::default();
        let ask = || {
            let question = json!({"question": "Shall I send it?"});
            let said = act.tools.call(Some(7), "ask_person", &question, &given);
            said.unwrap()["answer"].take()
        };
        let said = json!({"they_said": "Yes, send it.", "yes": true});
        assert_eq!(ask(), json!({"ok": true, "result": said}));
        // Only now that it is there.
        given.is();
        assert_eq!(ask(), failed("nobody_to_ask"));
        assert_eq!(ask(), failed("no_answer"));
        let asked = tasks.join().unwrap();
        assert_eq!(
            asked[0],
            json!({"id": 7, "question": "Shall I send it?", "say": []})
        );
        assert_eq!(asked[1], json!({"id": 7, "word": 5}));
        assert_eq!(asked[4], json!({"id": 7, "word": 5, "finish": true}));
        assert!(
            act.asked().is_empty(),
            "a question takes no turn of its own"
        );
    }

    /// A change is made once, as it was put to the person, and only on their yes: not on a no, not after
    /// a stop, not by a skill that may only read, and one nobody can vouch for is told so.
    #[test]
    fn a_change_in_an_account_is_made_on_the_persons_yes() {
        let act = Act::new(Duration::ZERO, given, did);
        for (skill, how) in [("mail", "write"), ("reads", "read")] {
            let folder = act.dir.0.join("skills").join(skill);
            std::fs::create_dir_all(&folder).unwrap();
            let page = format!("---\nname: {skill}\ndescription: Someone asks.\n---\nDo it.\n");
            std::fs::write(folder.join("SKILL.md"), page).unwrap();
            let file = format!(
                "page = true\nkind = \"core\"\n[permissions]\nservices = {{ gmail = \"{how}\" }}\n"
            );
            std::fs::write(folder.join("skill.toml"), file).unwrap();
        }
        let of = |status: &str| {
            let mut now = work(&[(7, status), (8, "started")]);
            for (task, skill) in now.tasks.iter_mut().zip(["mail", "reads"]) {
                (task.skill, task.cause) = (Some(skill.into()), Some("l-9".into()));
            }
            now
        };
        act.tools.work(&of("started"));
        let bus = Bus::new(&act.dir.0).unwrap();
        let change = (ServicesChangeRequest::SERVICE, ServicesChangeRequest::STEM);
        let mut servers = [ASK, ASKED, change].map(|(name, kind)| {
            let caller = named("pai-control.service");
            Server::bind_private_for_test(&bus, name, kind, "test", CONTROL, caller).unwrap()
        });
        let would = json!({"read_back": "To ben@example.test: at ten.", "account": "Ana's",
            "goes_to": ["ben@example.test"]});
        let (tools, stopped) = (act.tools.clone(), of("stopped"));
        let ready = json!({"would": would});
        let args = json!({"service": "gmail", "what": "send_mail",
            "with": {"to": ["ben@example.test"], "service": "google_drive"}});
        let while_going = args.clone();
        let (late, anew) = (ready.clone(), json!({"id": 7, "word": 6}));
        let others = std::thread::spawn(move || {
            // The agent asks again from beside: what that call is told comes on `told`.
            let beside = || {
                let (tools, args, (tell, told)) = (
                    tools.clone(),
                    while_going.clone(),
                    std::sync::mpsc::channel(),
                );
                std::thread::spawn(move || {
                    let said = tools.call(Some(7), "account_change", &args, &Given::default());
                    tell.send(said.unwrap()["answer"].take()).unwrap();
                });
                told
            };
            let next = |server: &mut Server| server.recv(Duration::from_secs(5)).unwrap().unwrap();
            let mut held = Vec::new();
            let answer =
                |yes: bool| json!({"id": 7, "word": 5, "answer": {"words": "Hm.", "yes": yes}});
            let word = json!({"id": 7, "word": 5});
            let mut asked = Vec::new();
            for (of, says) in [
                // A no: nothing more is asked of the account.
                (2, ready.clone()),
                (0, word.clone()),
                (1, answer(false)),
                (1, word.clone()),
                (2, ready.clone()),
                (0, word.clone()),
                (1, answer(true)),
                (1, word.clone()),
                (2, json!({"done": {"id": "m-1"}})),
                // It may have gone.
                (2, ready.clone()),
                (0, word.clone()),
                (1, answer(true)),
                (1, word.clone()),
                (2, json!({"why": "No answer came.", "unsure": true})),
                (2, json!({"why": "It isn't linked."})),
                // Their yes couldn't be used up: nothing is asked of the account.
                (2, ready.clone()),
                (0, word.clone()),
                (1, answer(true)),
                (1, Value::Null),
                // Another call that waited for the same yes has used it.
                (2, ready.clone()),
                (0, word.clone()),
                (1, answer(true)),
                (1, json!("answered_already")),
                // Made, and the reply lost with the agent's tools: asked again, the same change is told
                // what came of it, and neither the person nor the account is asked again: not even what it
                // would do, so an event moved meanwhile is found as it was asked for.
                (2, ready.clone()),
                (0, word.clone()),
                (1, answer(true)),
                (1, word.clone()),
                (2, json!({"done": {"id": "m-2"}})),
                // A stop that came with the yes.
                (2, ready),
                (0, word),
                (1, answer(true)),
            ] {
                let call = next(&mut servers[of]);
                asked.push((of, call.body.clone()));
                if asked.len() == 31 {
                    tools.work(&stopped);
                }
                // While the person is asked for `m-2`, the agent asks again twice: one call still makes the
                // change ready when their yes is used up, the other asks anew and has a yes then.
                if asked.len() == 26 {
                    let readying = beside();
                    held.push((readying, 2, next(&mut servers[2]), late.clone()));
                    let asking = beside();
                    let call = next(&mut servers[2]);
                    servers[2].reply(call, Ok(late.clone())).unwrap();
                    let call = next(&mut servers[0]);
                    servers[0].reply(call, Ok(anew.clone())).unwrap();
                    let yes = json!({"id": 7, "word": 6, "answer": {"words": "Yes.", "yes": true}});
                    held.push((asking, 1, next(&mut servers[1]), yes));
                }
                // Neither asks the person or the account again: the change is under way. The yes had
                // anew is used up all the same.
                if asked.len() == 28 {
                    for (told, of, call, says) in held.drain(..) {
                        servers[of].reply(call, Ok(says)).unwrap();
                        if of == 1 {
                            let call = next(&mut servers[1]);
                            assert_eq!(call.body, json!({"id": 7, "word": 6, "finish": true}));
                            servers[1].reply(call, Ok(anew.clone())).unwrap();
                        }
                        assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(maybe()));
                    }
                }
                // The agent asks again while the account makes `m-2`: nobody is asked, it may have gone.
                if asked.len() == 28 {
                    let going =
                        tools.call(Some(7), "account_change", &while_going, &Given::default());
                    assert_eq!(going.unwrap()["answer"], maybe());
                }
                let says = match says {
                    Value::Null => Err("busy".to_owned()),
                    Value::String(why) => Err(why),
                    says => Ok(says),
                };
                servers[of].reply(call, says).unwrap();
            }
            asked
        });
        let call = |task: u64, given: &Given| {
            let said = act.tools.call(Some(task), "account_change", &args, given);
            said.unwrap()["answer"].take()
        };
        // The reply reaches the agent.
        let send = |task: u64| {
            let given = Given::default();
            let said = call(task, &given);
            given.is();
            said
        };
        assert_eq!(send(8), failed(NOT_IN_SKILL));
        let [no, yes] = [false, true].map(|yes| json!({"they_said": "Hm.", "yes": yes}));
        assert_eq!(send(7), json!({"ok": true, "result": no}));
        let mut done: Value = yes;
        let unsure = done.clone();
        done["done"] = json!({"id": "m-1"});
        assert_eq!(send(7), json!({"ok": true, "result": done}));
        let told = send(7);
        assert_eq!((&told["ok"], &told["result"]), (&json!(false), &unsure));
        assert_eq!(told["unsure"], true);
        assert!(told.to_string().contains("No answer came."), "{told}");
        assert_eq!(send(7), failed("It isn't linked."));
        assert_eq!(send(7), failed("away"));
        assert_eq!(send(7)["unsure"], true);
        let mut again = unsure.clone();
        again["done"] = json!({"id": "m-2"});
        let again = json!({"ok": true, "result": again});
        assert_eq!(call(7, &Given::default()), again);
        assert_eq!(send(7), again);
        assert_eq!(send(7), failed("stopped"));
        let asked = others.join().unwrap();
        // The account that was judged is the one asked for, and what is done is what was agreed to.
        let args = json!({"service": "gmail", "action": "send_mail", "to": ["ben@example.test"]});
        let first = json!({"line": "l-9", "args": args});
        assert_eq!(asked[0].1, first);
        assert_eq!(asked[1].1["say"], json!(["ben@example.test"]));
        assert_eq!(asked[3].1, json!({"id": 7, "word": 5, "finish": true}));
        assert_eq!(asked[4].1, first);
        assert_eq!(asked[7].1, json!({"id": 7, "word": 5, "finish": true}));
        assert_eq!(
            asked[8].1,
            json!({"line": "l-9", "args": args, "agreed": would})
        );
        // One yes, one change: the lost reply's change was asked of the account once.
        let agreed = asked
            .iter()
            .filter(|(of, body)| *of == 2 && body.get("agreed").is_some());
        assert_eq!(agreed.count(), 3);
    }

    #[test]
    fn a_timer_is_asked_for_whoever_asked_for_the_work() {
        const PERSON: &str = "p-0123456789abcdef";
        let act = Act::new(
            Duration::from_secs(30),
            |ask| match ask.action.what.as_str() {
                "set_timer" => json!({"turn": "given", "result": {"status": "committed", "id": 3}}),
                _ => json!({"turn": "refused", "why": "not_yours", "result": {"error": "words"}}),
            },
            did,
        );
        let set = json!({"op": "set", "text": "tea", "seconds": 240});
        // Nobody has said yet whose work it is.
        assert_eq!(act.call(Some(7), "timer", &set), failed("away"));
        let mut works = work(&[(7, "started"), (8, "started")]);
        works.tasks[0].person = Some(PERSON.into());
        act.tools.work(&works);
        let committed = json!({"ok": true, "result": {"status": "committed", "id": 3}});
        assert_eq!(act.call(Some(7), "timer", &set), committed);
        assert_eq!(act.call(Some(8), "timer", &set), committed);
        let refused = act.call(Some(7), "timer", &json!({"op": "cancel", "id": 9}));
        assert_eq!(
            refused,
            json!({"ok": false, "why": "not_yours", "result": {"error": "words"}})
        );
        let asked = act.asked();
        let whats: Vec<_> = asked.iter().map(|ask| ask.action.what.as_str()).collect();
        assert_eq!(whats, ["set_timer", "set_timer", "cancel_reminder"]);
        let whose = |n: usize| asked[n].caller.clone().unwrap();
        assert_eq!(whose(0).setter.as_deref(), Some(PERSON));
        assert_eq!(whose(0).asker.person.as_deref(), Some(PERSON));
        // Nobody could tell who: the room's, never everyone's.
        assert_eq!(whose(1), ScheduleCaller::default());
        assert_eq!(asked[0].task, Some(7));
        // What no form of it takes is said in words.
        let both = json!({"op": "set", "text": "tea", "seconds": 5, "time": "09:00"});
        assert!(
            act.tools
                .call(Some(7), "timer", &both, &Given::default())
                .is_err()
        );

        // The list is a read, all its pages in one.
        let bus = Bus::new(&act.dir.0).unwrap();
        let caller = named("pai-control.service");
        let mut server =
            Server::bind_private_for_test(&bus, SCHEDULE.0, SCHEDULE.1, "test", CONTROL, caller)
                .unwrap();
        let pages = std::thread::spawn(move || {
            [(json!(4), 4), (Value::Null, 5)].map(|(next, id)| {
                let call = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                let body = call.body.clone();
                let page = json!({"ok": true, "result": {"items": [{"id": id}],
                    "next_after_id": next, "complete": next.is_null()}});
                server.reply(call, Ok(page)).unwrap();
                body
            })
        });
        let list = act.call(Some(7), "timer", &json!({"op": "list"}));
        assert_eq!(list["result"]["items"], json!([{"id": 4}, {"id": 5}]));
        assert_eq!(list["result"]["complete"], true);
        let [first, second] = pages.join().unwrap();
        assert_eq!(first["caller"]["asker"]["person"], PERSON);
        assert_eq!(first["claim"]["source"], "agent:7");
        assert_eq!(second["args"]["after_id"], 4);
        assert_eq!(act.asked().len(), 3, "a read takes no turn");
    }

    /// Where the head can't go, no picture is asked for.
    #[test]
    fn a_look_that_did_not_come_off_says_why_and_shows_nothing() {
        let act = Act::new(Duration::ZERO, given, |_| ("dropped", Some("collides")));
        let said = act.call(Some(7), "look", &json!({"at": "left"}));
        assert_eq!(said, failed("collides"));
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
            ("move", json!({"moves": [{"name": "nod", "task": 9}]})),
            ("fly", json!({})),
        ] {
            let refused = act
                .tools
                .call(Some(7), name, &args, &Given::default())
                .unwrap_err();
            assert_eq!(refused.code, ErrorCode::BadRequest, "{name}: {refused:?}");
        }
        let unnamed = act
            .tools
            .call(None, "stop", &json!({}), &Given::default())
            .unwrap_err();
        assert_eq!(unnamed.why, NO_TASK);
        assert!(act.asked().is_empty());
        // In its list, and not carried yet.
        assert_eq!(
            act.call(Some(7), "timer", &json!({"op": "list"})),
            failed("away")
        );
    }
}
