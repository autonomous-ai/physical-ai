//! One line's tool call, through the same turn giver as the talker's phrase marks.
use super::{ACTIONS_CALL, ASK_LIMIT, BODY_MOVE, BusActors, SKILLS_RUN, Service, code};
use pai_msgs::{ActAskReply, ActFrom, ActRequest, ActionKind, StepAction};
use serde_json::{Value, json};
pub(super) const ACT_ASK: Service = Service {
    name: ActAskReply::SERVICE,
    stem: ActAskReply::STEM,
    private: true,
};

fn request(service: Service, id: &str, body: &Value) -> Result<ActRequest, String> {
    let (kind, field) = match service {
        BODY_MOVE => (ActionKind::Body, "move"),
        SKILLS_RUN => (ActionKind::Skill, "skill"),
        ACTIONS_CALL => (ActionKind::Call, "name"),
        _ => return Err("unknown_tool".into()),
    };
    let line = body["cause"].as_str().ok_or("missing_line")?;
    let request = ActRequest {
        id: id.into(),
        at_us: crate::clock::now_us().max(1),
        cause: Some(line.into()),
        asked_by: Some(line.into()),
        from: ActFrom::Talk,
        action: StepAction {
            kind,
            what: body[field].as_str().ok_or("missing_name")?.into(),
            answers: None,
            args: match body.get("args") {
                None => Default::default(),
                Some(args) => serde_json::from_value(args.clone()).map_err(|_| "invalid_args")?,
            },
        },
        when: None,
        drawn: None,
    };
    request.check().map_err(|_| "invalid_request")?;
    Ok(request)
}

// Only admission is known at this point. The outcome supplies the final state.
fn admission(reply: Value) -> Result<Value, String> {
    let reply: ActAskReply = serde_json::from_value(reply).map_err(|_| "invalid_reply")?;
    reply.check().map_err(|_| "invalid_reply")?;
    let mut answer = match reply.turn.as_str() {
        "given" => json!({"accepted":true, "state":"given"}),
        "waits" => json!({"accepted":true, "state":"queued"}),
        "refused" => {
            let why = reply
                .why
                .filter(|v| pai_msgs::is_code(v))
                .ok_or("invalid_reply")?;
            json!({"accepted":false,"why":why})
        }
        _ => return Err("invalid_reply".into()),
    };
    if let Some(id) = reply.behind {
        answer["behind"] = id.into();
    }
    if let Some(next) = reply.next {
        answer["next"] = next.into();
    }
    if let Some(result) = reply.result {
        answer["result"] = result;
    }
    Ok(answer)
}

pub(super) fn told(reply: Result<Value, String>) -> Value {
    let Ok(mut body) = reply else {
        return super::told(reply);
    };
    let state = body.get_mut("state").map(Value::take);
    let behind = body.get_mut("behind").map(Value::take);
    let mut answer = super::told(Ok(body));
    if let Some(state) = state {
        answer["state"] = state;
    }
    if let Some(behind) = behind {
        answer["behind"] = behind;
    }
    answer
}

impl BusActors {
    pub(super) fn ask_turn(
        &self,
        service: Service,
        id: &str,
        body: &Value,
    ) -> Result<Value, String> {
        let request = request(service, id, body)?;
        let body = serde_json::to_value(request).map_err(|_| "invalid_request")?;
        // A slow admission must not hold the memory client lock.
        let mut client =
            super::private(&self.bus, "act/ask", ACT_ASK.stem, ACT_ASK).map_err(|e| code(&e))?;
        admission(client.call(id, &body, ASK_LIMIT).map_err(|e| code(&e))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcomes;

    #[test]
    fn no_receipt_is_not_success_and_admission_is_not_completion() {
        for bad in [
            json!({}),
            json!({"turn":"refused"}),
            json!({"turn":"unknown"}),
            json!({"turn":"given","behind":"other"}),
            json!({"turn":"waits","why":"held"}),
            json!({"turn":"waits","behind":"not an id"}),
        ] {
            assert!(admission(bad).is_err());
        }
        let refused = told(admission(json!({"turn":"refused","why":"held"})));
        assert_eq!(refused, json!({"ok":false,"why":"held"}));
        let queued = told(admission(json!({"turn":"waits","behind":"before"})));
        assert_eq!(
            outcomes::told(queued, None),
            json!({"ok":true,"state":"queued","behind":"before"})
        );
        let given = told(admission(
            json!({"turn":"given","next":"tell them","result":{"ready":true}}),
        ));
        assert_eq!(
            outcomes::told(given, None),
            json!({"ok":true,"state":"given","next":"tell them","result":{"ready":true}})
        );
    }

    #[test]
    fn settings_keep_their_name_and_arguments() {
        let ask = request(
            ACTIONS_CALL,
            "setting",
            &json!({"cause":"line","name":"set_volume","args":{"level":33}}),
        )
        .unwrap();
        assert_eq!(ask.action.kind, ActionKind::Call);
        assert_eq!(ask.action.what, "set_volume");
        assert_eq!(ask.action.args["level"], 33);
        let reply =
            admission(json!({"turn":"refused","why":"held","result":{"changed":false}})).unwrap();
        assert_eq!(
            told(Ok(reply)),
            json!({"ok":false,"why":"held","result":{"changed":false}})
        );
    }

    #[test]
    fn a_pose_or_skill_keeps_its_arguments_and_its_line() {
        for (name, args) in [
            ("pose", json!({"pose":"lower"})),
            ("dance", json!({"speed":2})),
        ] {
            let request = request(
                SKILLS_RUN,
                "ask",
                &json!({"cause":"line","skill":name,"args":args}),
            )
            .unwrap();
            assert_eq!(request.action.kind, ActionKind::Skill);
            assert_eq!(request.action.what, name);
            assert_eq!(json!(request.action.args), args);
            assert_eq!(request.asked_by.as_deref(), Some("line"));
            assert_eq!(request.cause, request.asked_by);
            assert!(request.when.is_none());
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn private_skill_receipts_reach_the_model_without_a_direct_retry() {
        use crate::{acts, model::Call};
        use pai_bus::service::{Caller, Server};
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let mut server = Server::bind_private_for_test(
            &bus,
            "act/ask",
            "pai_msgs/ActAsk",
            "act",
            &[pai_bus::Writer::new("pai-test.service", "root")],
            Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-test.service".into()),
            },
        )
        .unwrap();
        let actors = BusActors::with_outcomes(bus, Default::default());
        for (name, args, reply, expected) in [
            (
                "run_skill",
                json!({"skill":"dance","args":{"speed":2}}),
                json!({"turn":"given","next":"Ready","result":{"speed":2}}),
                json!({"ok":true,"state":"given","next":"Ready","result":{"speed":2}}),
            ),
            (
                "set_pose",
                json!({"pose":"lower"}),
                json!({"turn":"waits","behind":"earlier"}),
                json!({"ok":true,"state":"queued","behind":"earlier"}),
            ),
            (
                "run_skill",
                json!({"skill":"dance"}),
                json!({"turn":"refused","why":"held"}),
                json!({"ok":false,"why":"held"}),
            ),
        ] {
            let id = format!("ask-{}", reply["turn"].as_str().unwrap());
            let call = Call {
                id: id.clone(),
                name: name.into(),
                args,
            };
            std::thread::scope(|scope| {
                let began = std::time::Instant::now();
                let worker = scope.spawn(|| acts::act(&actors, &[], &call, &id, ("line", 1)));
                let req = server.recv(ASK_LIMIT).unwrap().unwrap();
                assert_eq!(req.call_id, id);
                assert_eq!(req.body["id"], id);
                assert_eq!(req.body["asked_by"], "line");
                assert!(req.body.get("claim").is_none());
                assert_eq!(req.body["action"]["kind"], "skill");
                server.reply(req, Ok(reply)).unwrap();
                let (_, answer) = worker.join().unwrap();
                eprintln!("{id} private receipt {:?}", began.elapsed());
                assert_eq!(answer, expected);
            });
        }
        assert!(server.recv(std::time::Duration::ZERO).unwrap().is_none());
    }
}
