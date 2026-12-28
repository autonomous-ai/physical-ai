//! `move_lamp`, as programs call it: the lamp's own `move` skill's function. Where no skill has it,
//! `skills/call` with that name is asked of `pai-act` as the move for its word ([`MOVES`]), and
//! `skills/tools` still lists it. The answers are the skill's own, also for a move that is not
//! made, and `skills/events` tells the clients of its beginning and its end, as with a dance.
use crate::{Shared, dance};
use pai_ipc::act_ask::{self, NotDone};
use pai_msgs::{ActFrom, ActRequest, ActionKind, Drawn, DrawnMove, SkillStage, StepAction};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::Arc, time::Duration};

/// The name programs call, as the skill's function was named.
pub(crate) const NAME: &str = "move_lamp";
/// The skill it was of, as `skills/events` names it.
const SKILL: &str = "move";
/// The bridge's name as it asks.
const SOURCE: &str = "bridge";
/// The longest the ask is waited for.
const WITHIN: Duration = Duration::from_secs(2);
/// The one argument: which move.
const WHICH: &str = "move";
/// What the answer asks to be said with it, as the skill's did.
const SAYS: &str = "Say one short line that you are moving as asked, and stop. For left or right: \"Turning to look.\" For up or down: \"Let me look.\" For centre: \"Here I am.\" For nod: \"Mm-hm.\" For shake: \"Mm-mm.\"";
/// What stands before why in the answer to a move that is not made.
const NOT_MADE: &str = "I can't move right now, so I did nothing. Say so in a few words; never say you are moving or dancing. Why:";

/// How `pai-act` is asked for one.
enum Asked {
    /// An act of the library, for its moves alone.
    Act(&'static str),
    /// One of the body's own.
    Body(&'static str),
    /// Drawn here: there, held about two seconds, and back.
    Drawn(&'static str, [i16; 5]),
}

/// Each word a program may give, and the move it is.
const MOVES: [(&str, Asked); 7] = [
    ("left", Asked::Drawn("turn-left", [0, 0, -120, 0, 0])),
    ("right", Asked::Drawn("turn-right", [0, 0, 120, 0, 0])),
    ("up", Asked::Drawn("head-up", [-100, 0, 0, 0, 0])),
    ("down", Asked::Drawn("head-down", [100, 0, 0, 0, 0])),
    ("centre", Asked::Body("look_at_face")),
    ("nod", Asked::Act("nod")),
    ("shake", Asked::Act("headshake")),
];

fn drawn(there: [i16; 5]) -> DrawnMove {
    let half = there.map(|counts| counts / 2);
    let mut frames = vec![[0; 5], half];
    frames.extend([there; 9]);
    frames.extend([half, [0; 5]]);
    DrawnMove {
        step_ms: 250,
        frames,
        hand_over_at_ms: None,
        path: Default::default(),
        as_it_is: false,
    }
}

fn request(asked: &Asked) -> ActRequest {
    let mut args = BTreeMap::from([
        (ActRequest::SOURCE.to_owned(), json!("skill:move")),
        (ActRequest::PRIORITY.to_owned(), json!("skill")),
    ]);
    let (kind, what, drawn) = match asked {
        Asked::Act(what) => {
            args.insert(ActRequest::MOVES_ALONE.to_owned(), json!(true));
            (ActionKind::Act, what, None)
        }
        Asked::Body(what) => (ActionKind::Body, what, None),
        Asked::Drawn(what, there) => (ActionKind::Body, what, Some(Drawn::Move(drawn(*there)))),
    };
    ActRequest {
        id: pai_ipc::call_id::call_id(SOURCE),
        at_us: pai_ipc::monotonic_us().max(1),
        cause: None,
        asked_by: None,
        from: ActFrom::Computer,
        withheld: None,
        forgot_us: None,
        action: StepAction {
            kind,
            what: (*what).to_owned(),
            answers: None,
            args,
        },
        when: None,
        drawn,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// The word and the move `args` names; none for a call that names none, which moves nothing.
fn which(args: &Value) -> Result<Option<&'static (&'static str, Asked)>, String> {
    let given = match args {
        Value::Null => return Ok(None),
        Value::Object(given) => given,
        _ => return Err("the arguments are an object".into()),
    };
    if let Some(other) = given.keys().find(|key| *key != WHICH) {
        return Err(format!("{other} is not an argument of this tool"));
    }
    let Some(word) = given.get(WHICH) else {
        return Ok(None);
    };
    MOVES
        .iter()
        .find(|(name, _)| word == name)
        .map(Some)
        .ok_or_else(|| format!("{WHICH} is one of {:?}", words()))
}

fn words() -> [&'static str; 7] {
    MOVES.each_ref().map(|(name, _)| *name)
}

/// `skills/call` of [`NAME`]: the skill's own shape of answer.
pub(crate) async fn call(
    shared: &Arc<Shared>,
    request_of: &Map<String, Value>,
) -> Result<Value, String> {
    let made = json!({"ok": true, "result": {"next": SAYS}});
    let (word, asked) = match which(request_of.get("args").unwrap_or(&Value::Null)) {
        Ok(Some(chosen)) => chosen,
        Ok(None) => return Ok(made),
        Err(why) => return Ok(json!({"ok": false, "error": why})),
    };
    let shared = shared.clone();
    let done = tokio::task::spawn_blocking(move || {
        // Listening from before the ask, so that no word of the move is missed.
        let listening = dance::heard(&shared.config.bus);
        let request = request(asked);
        match act_ask::request(shared.config.bus.root(), SOURCE, &request, WITHIN) {
            // Given, or it may have been: its end is told either way.
            Ok(()) | Err(NotDone::Unknown) => {}
            Err(NotDone::NotAsked(why) | NotDone::Said(why)) => return Err(why),
        }
        let began = format!("a program's move: {word}");
        dance::tell(&shared, SKILL, SkillStage::Triggered, began);
        std::thread::spawn(move || {
            let end = match listening {
                Ok((now, ends)) => dance::until_over(now, ends, &request.id),
                Err(why) => {
                    eprintln!("pai-bridge: the move's end is not heard: {why}");
                    None
                }
            };
            let over = dance::words(SKILL, end.as_ref());
            dance::tell(&shared, SKILL, SkillStage::Done, over);
        });
        Ok(())
    })
    .await
    .map_err(|why| format!("the move was not asked: {why}"))?;
    Ok(match done {
        Ok(()) => made,
        Err(why) => json!({"ok": false, "error": format!("{NOT_MADE} {why}")}),
    })
}

/// The lamp's skills' tools with [`NAME`] among them, as it was listed.
pub(crate) fn listed(mut tools: Value) -> Value {
    if dance::is_the_lamps(&Ok(tools.clone()), NAME)
        && let Some(list) = tools["tools"].as_array_mut()
    {
        list.push(json!({
            "name": NAME,
            "description": "Call whenever someone asks the lamp to move, even in a word or two - \"nod\", \"nod your head\", \"shake your head\", \"turn left\", \"look up\", \"look down\", \"look at me\", \"come back to the middle\". Call it, never only answer. Small, and back by itself.",
            "parameters": {"type": "object", "properties": {
                WHICH: {
                    "type": "string",
                    "enum": words(),
                    "description": "left or right to turn, up or down to look, centre to face them, nod, or shake.",
                },
            }},
        }));
    }
    tools
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Bus;
    use pai_msgs::{ActAskReply, BodyMoveRequest, SkillEvent};

    /// Every word the released function took still has its move, and one `pai-act` takes.
    #[test]
    fn every_old_word_has_its_move() {
        let released = ["left", "right", "up", "down", "centre", "nod", "shake"];
        assert_eq!(words(), released);
        for word in released {
            let (_, asked) = which(&json!({ "move": word })).unwrap().unwrap();
            let request = request(asked);
            assert_eq!(request.check(), Ok(()), "{word}");
            assert_eq!(request.source(), Some("skill:move"), "{word}");
            match (asked, &request.drawn) {
                (Asked::Body(what), None) => assert!(BodyMoveRequest::NAMED.contains(what)),
                (Asked::Act(_), None) => {
                    assert_eq!(request.action.args[ActRequest::MOVES_ALONE], true)
                }
                (Asked::Drawn(what, _), Some(Drawn::Move(drawn))) => {
                    assert_eq!(drawn.check(), Ok(()), "{word}");
                    assert!(!BodyMoveRequest::is_own(what), "{word}");
                }
                _ => panic!("{word}: {request:?}"),
            }
        }
        let left = drawn([0, 0, -120, 0, 0]).frames;
        assert_eq!(left.len(), 13);
        assert_eq!((left[0], left[1]), ([0; 5], [0, 0, -60, 0, 0]));
        assert_eq!((left[2], left[10]), (left[5], [0, 0, -120, 0, 0]));
        assert_eq!((left[11], left[12]), ([0, 0, -60, 0, 0], [0; 5]));
    }

    #[test]
    fn a_call_it_does_not_know_is_answered_as_the_skill_did() {
        let why = |args: Value| which(&args).err();
        assert_eq!(why(json!({})), None);
        assert_eq!(why(Value::Null), None);
        assert_eq!(
            why(json!({"move": "jump"})).unwrap(),
            r#"move is one of ["left", "right", "up", "down", "centre", "nod", "shake"]"#
        );
        assert_eq!(
            why(json!({"fast": true})).unwrap(),
            "fast is not an argument of this tool"
        );
        assert_eq!(why(json!([])).unwrap(), "the arguments are an object");
    }

    #[test]
    fn it_is_listed_once_and_a_skill_of_that_name_is_its_own() {
        let list = listed(json!({"tools": []}));
        assert_eq!(list["tools"][0]["name"], NAME);
        assert_eq!(listed(list.clone()), list);
    }

    /// One that is made and one `pai-act` refuses: the same two answers as the skill's.
    #[tokio::test]
    async fn a_move_is_asked_of_pai_act_and_a_refusal_is_told() {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let config = crate::Config::new(bus.clone(), crate::Sockets::under(&root.join("run")));
        let shared = Arc::new(Shared::new(config, String::new(), String::new()));
        let feed = shared.feeds.topic(&bus, SkillEvent::TOPIC).unwrap();
        let (mut events, _) = feed.join(&bus.now());
        let act = pai_ipc::private_call::fake_server(
            &root,
            (ActAskReply::SERVICE, ActAskReply::STEM),
            "pai-act.service",
            2,
            |asked| {
                Some(match asked["action"]["what"].as_str() {
                    Some("turn-left") => json!({"turn": "given"}),
                    _ => json!({"turn": "refused", "why": "busy"}),
                })
            },
        );
        let ask = |word: &str| {
            let Value::Object(ask) = json!({"name": NAME, "args": {"move": word}}) else {
                unreachable!()
            };
            ask
        };
        let left = call(&shared, &ask("left")).await.unwrap();
        assert_eq!(left, json!({"ok": true, "result": {"next": SAYS}}));
        let up = call(&shared, &ask("up")).await.unwrap();
        assert_eq!(
            up,
            json!({"ok": false, "error": format!("{NOT_MADE} busy")})
        );
        for stage in [SkillStage::Triggered, SkillStage::Done] {
            let told = tokio::time::timeout(Duration::from_secs(10), events.recv());
            let told = told.await.unwrap().unwrap();
            let told: SkillEvent = serde_json::from_slice(&told.payload).unwrap();
            assert_eq!((told.skill.as_str(), told.stage), (SKILL, stage));
        }
        assert_eq!(act.join().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }
}
