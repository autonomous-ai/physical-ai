//! How a part that isn't the talker asks for a person's timers and reminders: the voice's own tools,
//! the app's page and a skill's step. A change is an act, asked of the action layer (`act/ask`), which
//! asks `schedule/call`; reading the list, and a person's whole forget, go to `schedule/call` itself.
//! Never asked twice: a change nobody confirmed may have been made.
use crate::{
    client,
    tools::{self, Caller},
};
use pai_msgs::{ActAskReply, ActFrom, ActRequest, ActionKind, StepAction};
use serde_json::{Value, json};
use std::{
    io,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

/// How long an asker with no limit of its own waits: past the schedule's own
/// ([`crate::runtime::REQUEST_DEADLINE`]), so its answer comes before the wait ends.
pub const WITHIN: Duration = Duration::from_millis(1_500);

const ACT: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-act.service", "pai")];

/// One ask of a service by its name, answered within the time given.
type Send = dyn Fn(&'static str, &Value, Duration) -> io::Result<Value> + std::marker::Send + Sync;

/// Where one part asks, under its own name.
#[derive(Clone)]
pub struct Door {
    source: &'static str,
    from: ActFrom,
    send: Arc<Send>,
}

impl std::fmt::Debug for Door {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Door({})", self.source)
    }
}

/// What an ask is for, beside the tool and its arguments.
#[derive(Clone, Copy, Debug, Default)]
pub struct For<'a> {
    /// Whose timers and reminders; none, the room's.
    pub caller: Option<&'a Caller>,
    /// The line, or the app's ask, in which a person asked; none, the lamp's own idea.
    pub asked_by: Option<&'a str>,
    /// What it is for: a skill's run.
    pub cause: Option<&'a str>,
}

/// Why no answer came from the schedule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// Nothing was asked of it: nothing changed.
    NotAsked,
    /// It was asked, and may have done it.
    Unknown,
}

impl Lost {
    /// As the schedule's own fixed failures are told.
    pub fn told(self) -> Value {
        tools::unanswered(self == Self::Unknown)
    }
}

impl Door {
    /// The door of the part `source`, whose changes come `from`, on the bus at `root`.
    pub fn new(root: PathBuf, source: &'static str, from: ActFrom) -> Self {
        Self::with(source, from, move |service, body, within| {
            let (kind, servers) = match service {
                client::SERVICE => (client::TYPE, client::SERVER),
                _ => (ActAskReply::STEM, ACT),
            };
            pai_ipc::private_call::ask(&root, service, kind, servers, source, body, within)
        })
    }

    /// A door whose asks `send` carries: a test's stand-in for the bus.
    pub fn with(
        source: &'static str,
        from: ActFrom,
        send: impl Fn(&'static str, &Value, Duration) -> io::Result<Value>
        + std::marker::Send
        + Sync
        + 'static,
    ) -> Self {
        let send = Arc::new(send);
        Self { source, from, send }
    }

    /// A test's door to a stand-in Schedule: `line` answers each call as `schedule/call` does, a
    /// change's too, as pai-act has it done.
    #[cfg(any(test, feature = "test-seam"))]
    pub fn to_a_stand_in(
        source: &'static str,
        from: ActFrom,
        line: impl Fn(&Value, Duration) -> io::Result<Value> + std::marker::Send + Sync + 'static,
    ) -> Self {
        Self::with(source, from, move |service, body, within| {
            if service == client::SERVICE {
                return line(body, within);
            }
            let act = &body["action"];
            let mut asked = json!({"op": "call", "name": act["what"], "args": act["args"]});
            if let Some(caller) = body.get("caller") {
                asked["caller"] = caller.clone();
            }
            let answer = line(&asked, within)?;
            Ok(match answer["ok"].as_bool() {
                Some(true) => json!({"turn": "given", "result": answer.get("result")}),
                Some(false) => json!({"turn": "refused",
                    "why": answer["code"].as_str().unwrap_or("no"),
                    "result": {"error": answer["error"]}}),
                None => answer,
            })
        })
    }

    /// The tool `name` ([`tools::is_tool`]): the schedule's own answer, `{"ok":true,"result":{…}}` or
    /// `{"ok":false,"code","error"}`, all within `within`.
    pub fn call(
        &self,
        name: &str,
        args: &Value,
        who: For<'_>,
        within: Duration,
    ) -> Result<Value, Lost> {
        if !tools::is_tool(name) {
            return Err(Lost::NotAsked);
        }
        if tools::changes(name) {
            return self.act(name, args, who, within);
        }
        let mut line = json!({"op": "call", "name": name, "args": args});
        if let Some(caller) = who.caller {
            line["caller"] = json!(caller);
        }
        self.schedule(&line, within, Lost::NotAsked)
    }

    /// Every timer and reminder `person` set, cancelled (their "forget everything about me").
    pub fn forget(&self, person: &str, within: Duration) -> Result<Value, Lost> {
        let line = json!({"op": tools::FORGET_OP, "person": person});
        self.schedule(&line, within, Lost::Unknown)
    }

    fn schedule(&self, line: &Value, within: Duration, late: Lost) -> Result<Value, Lost> {
        let answer =
            (self.send)(client::SERVICE, line, within).map_err(|error| match error.kind() {
                io::ErrorKind::NotConnected | io::ErrorKind::PermissionDenied => Lost::NotAsked,
                _ => late,
            })?;
        answer["ok"].is_boolean().then_some(answer).ok_or(late)
    }

    fn act(&self, name: &str, args: &Value, who: For<'_>, within: Duration) -> Result<Value, Lost> {
        let begun = Instant::now();
        let id = format!("{}-{}", self.source, client::call_id());
        // A person's own app asks for nobody else: its ask is the person's.
        let apps = (self.from == ActFrom::App).then(|| id.clone());
        let request = ActRequest {
            id,
            at_us: pai_ipc::monotonic_us().max(1),
            cause: who.cause.map(str::to_owned),
            asked_by: who.asked_by.map(str::to_owned).or(apps),
            from: self.from,
            action: StepAction {
                kind: ActionKind::Call,
                what: name.to_owned(),
                answers: None,
                args: args
                    .as_object()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
            },
            when: None,
            withheld: None,
            forgot_us: None,
            drawn: None,
            work: None,
            piece: None,
            said_us: None,
            task: None,
            caller: who.caller.cloned(),
        };
        // Its arguments are the schedule's to judge; what no ask can carry is told as it tells them.
        if !args.is_object() || request.check().is_err() {
            return Ok(tools::bad_arguments());
        }
        let left = within.saturating_sub(begun.elapsed());
        let reply =
            (self.send)(ActAskReply::SERVICE, &json!(request), left).map_err(
                |error| match error.kind() {
                    io::ErrorKind::NotConnected | io::ErrorKind::PermissionDenied => Lost::NotAsked,
                    _ => Lost::Unknown,
                },
            )?;
        let reply: ActAskReply = serde_json::from_value(reply).map_err(|_| Lost::Unknown)?;
        let result = reply.result.unwrap_or_default();
        match (reply.turn.as_str(), reply.why.as_deref()) {
            // Given with nothing to tell isn't the schedule's yes: what it did isn't known.
            ("given", _) if result.is_object() => Ok(json!({"ok": true, "result": result})),
            // The schedule's own no, in its own words.
            ("refused", Some(code)) if result["error"].is_string() => {
                Ok(json!({"ok": false, "code": code, "error": result["error"]}))
            }
            // The action layer asked it and heard nothing it could tell.
            ("refused", Some("no_answer" | "refused")) => Err(Lost::Unknown),
            ("refused", _) => Err(Lost::NotAsked),
            _ => Err(Lost::Unknown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    type Asked = Arc<Mutex<Vec<(&'static str, Value)>>>;

    fn door(
        answer: impl Fn() -> io::Result<Value> + std::marker::Send + Sync + 'static,
    ) -> (Door, Asked) {
        let asked = Asked::default();
        let kept = asked.clone();
        let door = Door::with("test", ActFrom::App, move |service, body, _| {
            kept.lock().unwrap().push((service, body.clone()));
            answer()
        });
        (door, asked)
    }
    /// A yes with no result tells nothing of what was done: it isn't known, never told as done.
    #[test]
    fn a_yes_with_no_result_is_not_known() {
        let (door, asked) = door(|| Ok(json!({"turn": "given"})));
        let args = json!({"id": 7});
        let told = door.call("cancel_reminder", &args, For::default(), WITHIN);
        assert_eq!(told, Err(Lost::Unknown));
        assert_eq!(asked.lock().unwrap().len(), 1, "asked once");
    }

    /// A change goes to the action layer, as the act it is, with whose it is; the list goes to the
    /// schedule and is no act.
    #[test]
    fn a_change_is_an_act_and_the_list_is_read() {
        let (door, asked) = door(|| Ok(json!({"turn": "given", "ok": true, "result": {"id": 3}})));
        let everyone = Caller {
            everyone: true,
            ..Caller::default()
        };
        let who = For {
            caller: Some(&everyone),
            ..For::default()
        };
        let args = json!({"text": "tea", "seconds": 60});
        let set = door.call("set_timer", &args, who, WITHIN).unwrap();
        assert_eq!(set, json!({"ok": true, "result": {"id": 3}}));
        door.call("list_reminders", &json!({}), who, WITHIN)
            .unwrap();
        door.forget("p-0123456789abcdef", WITHIN).unwrap();
        let asked = asked.lock().unwrap();
        let services: Vec<_> = asked.iter().map(|(service, _)| *service).collect();
        assert_eq!(services, ["act/ask", "schedule/call", "schedule/call"]);
        let request: ActRequest = serde_json::from_value(asked[0].1.clone()).unwrap();
        request.check().unwrap();
        assert_eq!(
            (request.from, request.asked_by),
            (ActFrom::App, Some(request.id))
        );
        assert_eq!(
            (request.action.what.as_str(), json!(request.action.args)),
            ("set_timer", args)
        );
        assert_eq!(request.caller, Some(everyone));
        assert_eq!(
            asked[1].1,
            json!({"op": "call", "name": "list_reminders", "args": {},
                "caller": {"asker": {"person": null, "owner": false}, "setter": null, "everyone": true}})
        );
    }

    /// Whether a change may have been made is never guessed: only what surely never reached the
    /// schedule is told as not done.
    #[test]
    fn a_change_with_no_answer_is_told_as_unknown() {
        let refused = |why: &str| json!({"turn": "refused", "why": why});
        let said = json!({"turn": "refused", "why": "not_found", "result": {"error": "Gone."}});
        let gone = json!({"ok": false, "code": "not_found", "error": "Gone."});
        let cases: [(Result<Value, io::ErrorKind>, Result<Value, Lost>); 8] = [
            (Err(io::ErrorKind::NotConnected), Err(Lost::NotAsked)),
            (Err(io::ErrorKind::TimedOut), Err(Lost::Unknown)),
            (Ok(refused("held")), Err(Lost::NotAsked)),
            (Ok(refused("not_there")), Err(Lost::NotAsked)),
            (Ok(refused("no_answer")), Err(Lost::Unknown)),
            (Ok(refused("refused")), Err(Lost::Unknown)),
            (Ok(json!({"turn": "waits"})), Err(Lost::Unknown)),
            (Ok(said), Ok(gone)),
        ];
        for (answer, told) in cases {
            let case = format!("{answer:?}");
            let (door, asked) = door(move || answer.clone().map_err(io::Error::from));
            let args = json!({"id": 1});
            assert_eq!(
                door.call("cancel_reminder", &args, For::default(), WITHIN),
                told,
                "{case}"
            );
            assert_eq!(asked.lock().unwrap().len(), 1, "asked once: {case}");
        }
        assert_eq!(Lost::Unknown.told()["code"], "uncertain");
        assert_eq!(Lost::NotAsked.told()["code"], "unavailable");
    }
}
