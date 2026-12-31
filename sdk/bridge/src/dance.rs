//! A program's dance. The lamp's own `dance` skill is gone, and a released program still calls it:
//! `skills/call` with that name is asked of `pai-act` as the act for its style, and `skills/tools`
//! still lists it. The call is answered as the dance starts; `skills/events` tells the clients it
//! began and that it is done, with what `pai-act` says on `act/progress` where it was not danced
//! to its end. A stop takes the act as it takes any other.
use crate::Shared;
use pai_bus::{Bus, Subscriber};
use pai_ipc::act_ask;
use pai_msgs::{
    ActFrom, ActNow, ActProgress, ActRequest, ActionKind, RobotOutcome, SkillEvent, SkillStage,
    StepAction, Went,
};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// The name programs call, as the skill was named.
pub(crate) const NAME: &str = "dance";
/// The act for a dance of no style.
const PLAIN: &str = "dance_529";
/// The act for a long one, whatever its style.
const LONG: &str = "dance_long";
/// The bridge's name as it asks, and as it reads `act/now`.
const SOURCE: &str = "bridge";
const WATCHER: &str = "bridge_dance";
/// The longest the ask is waited for.
const WITHIN: Duration = Duration::from_secs(2);
/// How long one look for a word of the act waits.
pub(crate) const LOOK: Duration = Duration::from_millis(200);

/// The one dance that plays now, by its act's id.
#[derive(Default)]
pub(crate) struct Dancing(Mutex<Option<String>>);

impl Dancing {
    fn playing(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the floor for the act `id`, if nobody dances.
    fn begin(&self, id: &str) -> bool {
        let mut playing = self.playing();
        let free = playing.is_none();
        if free {
            *playing = Some(id.to_owned());
        }
        free
    }

    fn end(&self) {
        *self.playing() = None;
    }
}

/// The act for `args` (`style`, `long`, as the skill took them); `turn` picks between two.
fn act_of(args: &Value, turn: u64) -> Result<&'static str, String> {
    let pair = |one, other| if turn.is_multiple_of(2) { one } else { other };
    let style = match &args["style"] {
        Value::Null => None,
        Value::String(style) => Some(style.as_str()),
        _ => return Err("style is calm, upbeat or jazz".into()),
    };
    let act = match style {
        None => PLAIN,
        Some("calm") => pair("music_chill", "music_waltz"),
        Some("upbeat") => pair("music_groove", "music_hype"),
        Some("jazz") => "music_jazz",
        Some(_) => return Err("style is calm, upbeat or jazz".into()),
    };
    Ok(if args["long"] == true { LONG } else { act })
}

fn request(id: String, what: &str, now_us: u64) -> ActRequest {
    let args = BTreeMap::from([
        (ActRequest::SOURCE.to_owned(), json!("skill:dance")),
        (ActRequest::PRIORITY.to_owned(), json!("skill")),
    ]);
    ActRequest {
        id,
        at_us: now_us.max(1),
        cause: None,
        asked_by: None,
        from: ActFrom::Computer,
        withheld: None,
        forgot_us: None,
        action: StepAction {
            kind: ActionKind::Act,
            what: what.to_owned(),
            answers: None,
            args,
        },
        when: None,
        drawn: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// `skills/call` of [`NAME`]: the skill's own shape of answer.
pub(crate) async fn call(
    shared: &Arc<Shared>,
    request_of: &Map<String, Value>,
) -> Result<Value, String> {
    let args = request_of.get("args").cloned().unwrap_or(Value::Null);
    let what = match act_of(&args, pai_ipc::monotonic_us() / 1_000) {
        Ok(what) => what,
        Err(why) => return Ok(json!({"ok": false, "error": why})),
    };
    let id = pai_ipc::call_id::call_id(SOURCE);
    if !shared.dancing.begin(&id) {
        return Ok(json!({"ok": true, "result": {"next": "I'm still dancing."}}));
    }
    let shared = shared.clone();
    let asked = tokio::task::spawn_blocking(move || {
        let root = shared.config.bus.root();
        // Listening from before the ask, so that no word of the act is missed.
        let listening = heard(&shared.config.bus);
        let request = request(id.clone(), what, pai_ipc::monotonic_us());
        if let Err(why) = act_ask::request(root, SOURCE, &request, WITHIN) {
            shared.dancing.end();
            return Err(why);
        }
        tell(
            &shared,
            NAME,
            SkillStage::Triggered,
            format!("a program's dance: {what}"),
        );
        std::thread::spawn(move || {
            let end = match listening {
                Ok((now, ends)) => until_over(now, ends, &id),
                Err(why) => {
                    eprintln!("pai-bridge: the dance's end is not heard: {why}");
                    None
                }
            };
            shared.dancing.end();
            tell(
                &shared,
                NAME,
                SkillStage::Done,
                words("dance", end.as_ref()),
            );
        });
        Ok(())
    })
    .await
    .map_err(|why| format!("the dance was not asked: {why}"))?;
    Ok(match asked {
        Ok(()) => json!({"ok": true, "result": {"next": "The dance is starting."}}),
        Err(why) => json!({"ok": false, "error": format!("I can't dance just now: {why:?}")}),
    })
}

/// Tells the clients on `skills/events` how the lamp's own `skill` goes.
pub(crate) fn tell(shared: &Shared, skill: &str, stage: SkillStage, why: String) {
    let event = SkillEvent {
        skill: skill.to_owned(),
        stage,
        why,
        allowed: None,
    };
    if let Ok(payload) = serde_json::to_vec(&event) {
        shared.feeds.say(SkillEvent::TOPIC, payload);
    }
}

/// `act/now` and `act/progress`, listened to together.
pub(crate) fn heard(bus: &Bus) -> io::Result<(Subscriber, Subscriber)> {
    Ok((
        bus.subscribe(ActNow::TOPIC, WATCHER)?,
        pai_ipc::act_ends::subscribe(bus, WATCHER)?,
    ))
}

/// Whether `pai-act` still has an act, by `act/now`.
pub(crate) struct Held {
    listening: Subscriber,
    seen: bool,
    since: Instant,
}

impl Held {
    pub(crate) fn new(listening: Subscriber) -> Self {
        Self {
            listening,
            seen: false,
            since: Instant::now(),
        }
    }

    /// False once `act/now` held the act `id` and holds it no longer, or never names it or is silent
    /// for as long as one word of it is good for. Waits up to `within` for its next word.
    pub(crate) fn still(&mut self, id: &str, within: Duration) -> bool {
        let mut wait = within;
        while let Ok(Some(message)) = self.listening.recv(wait) {
            wait = Duration::ZERO;
            let Ok(now) = serde_json::from_slice::<ActNow>(&message.payload) else {
                continue;
            };
            match holds(&now, id) {
                true => self.seen = true,
                false if self.seen => return false,
                false => continue,
            }
            self.since = Instant::now();
        }
        self.since.elapsed() < ActNow::LASTS
    }
}

/// Returns once the act `id` is over, with how `pai-act` said it ended, or without that word once
/// `pai-act` has it no longer ([`Held`]).
pub(crate) fn until_over(
    listening: Subscriber,
    mut ends: Subscriber,
    id: &str,
) -> Option<RobotOutcome> {
    let mut end = move |within| {
        while let Ok(Some(message)) = ends.recv(within) {
            if let Ok(told) = message.parse::<ActProgress>()
                && told.id == id
                && let Some(end) = told.end()
            {
                return Some(end);
            }
        }
        None
    };
    let mut held = Held::new(listening);
    while held.still(id, LOOK) {
        if let Some(end) = end(Duration::ZERO) {
            return Some(end);
        }
    }
    // Its end may be said just after `act/now` has let it go.
    end(LOOK)
}

/// What `skills/events` says of the end of a dance or a move, as `of` names it: a move the body would not make, or a stop, is said as the
/// skill said it, in the words of its `done`.
pub(crate) fn words(of: &str, end: Option<&RobotOutcome>) -> String {
    let short = end.and_then(|end| match (end.outcome, end.undone.first()) {
        (Went::Did, None) => None,
        (Went::Did, Some(step)) => Some((step.outcome, Some(&step.why), &step.by)),
        (went, _) => Some((went, end.why.as_ref(), &end.by)),
    });
    let Some((went, why, by)) = short else {
        return format!("the {of} is over");
    };
    let went = match went {
        Went::Dropped => "dropped",
        Went::Failed => "failed",
        Went::Cut => "cut short",
        Went::Did => "done in part",
    };
    let why = why.map_or(String::new(), |why| format!(": {why}"));
    let by = by.as_ref().map_or(String::new(), |by| format!(", by {by}"));
    format!("the {of} was {went}{why}{by}")
}

fn holds(now: &ActNow, id: &str) -> bool {
    [&now.head, &now.voice, &now.skills]
        .into_iter()
        .any(|queue| {
            queue
                .now
                .iter()
                .chain(&queue.waiting)
                .any(|held| held.id == id)
        })
}

/// Whether a call of `name`, [`NAME`] or [`crate::moves::NAME`], is the lamp's to answer, by what `skills/tools` reads: a skill of
/// that name is its own, and where the list can't be read the call goes to `pai-skills`, which
/// alone knows, so that nobody's own dance is ever answered by the lamp's.
pub(crate) fn is_the_lamps(tools: &Result<Value, String>, name: &str) -> bool {
    tools.as_ref().is_ok_and(|tools| {
        tools["tools"]
            .as_array()
            .is_some_and(|list| !list.iter().any(|tool| tool["name"] == name))
    })
}

/// The lamp's skills' tools with the dance among them, as they were listed.
pub(crate) fn listed(mut tools: Value) -> Value {
    if is_the_lamps(&Ok(tools.clone()), NAME)
        && let Some(list) = tools["tools"].as_array_mut()
    {
        list.push(json!({
            "name": NAME,
            "description": "Dance: calm, upbeat or jazz; a long one if asked for.",
            "parameters": {"type": "object", "properties": {
                "style": {"type": "string", "enum": ["calm", "upbeat", "jazz"]},
                "long": {"type": "boolean"},
            }},
        }));
    }
    tools
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_style_is_its_act() {
        let act = |args: Value, turn| act_of(&args, turn);
        assert_eq!(act(json!({}), 0), Ok("dance_529"));
        assert_eq!(act(Value::Null, 1), Ok("dance_529"));
        assert_eq!(act(json!({"style": "calm"}), 0), Ok("music_chill"));
        assert_eq!(act(json!({"style": "calm"}), 1), Ok("music_waltz"));
        assert_eq!(act(json!({"style": "upbeat"}), 0), Ok("music_groove"));
        assert_eq!(act(json!({"style": "upbeat"}), 1), Ok("music_hype"));
        assert_eq!(act(json!({"style": "jazz"}), 1), Ok("music_jazz"));
        assert_eq!(
            act(json!({"style": "jazz", "long": true}), 0),
            Ok("dance_long")
        );
        assert!(act(json!({"style": "tango"}), 0).is_err());
    }

    #[test]
    fn the_ask_is_one_a_programs_act_may_be() {
        let asked = request("d1".into(), PLAIN, 5);
        assert_eq!(asked.check(), Ok(()));
        assert_eq!(asked.from, ActFrom::Computer);
        assert_eq!(asked.action.kind, ActionKind::Act);
    }

    #[test]
    fn the_dance_is_over_once_act_now_holds_it_no_longer() {
        let root = std::path::PathBuf::from(format!("/tmp/dance-{}", std::process::id()));
        let bus = pai_bus::Bus::new(root.clone()).unwrap();
        let (listening, ends) = heard(&bus).unwrap();
        let mut says = bus
            .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
            .unwrap();
        let mut say = |held: Value| {
            let queue = |now: Value| json!({"now": now, "waiting": []});
            let now: ActNow = serde_json::from_value(json!({"head": queue(held),
                "voice": queue(Value::Null), "skills": queue(Value::Null), "posture": null}))
            .unwrap();
            says.publish_json(
                pai_ipc::monotonic_us(),
                &serde_json::to_value(&now).unwrap(),
            )
            .unwrap();
        };
        // Another's word, the act, and the head free again.
        say(Value::Null);
        say(json!({"id": "d1", "from": "computer", "what": "dance_529", "since_us": 1}));
        say(Value::Null);
        let began = Instant::now();
        assert_eq!(until_over(listening, ends, "d1"), None);
        assert!(began.elapsed() < ActNow::LASTS, "it ended by the word");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A dance really running: `pai-act` takes it and `act/now` holds it for a second.
    #[tokio::test]
    async fn a_second_call_while_it_dances_starts_nothing_and_done_comes_at_the_end() {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let config = crate::Config::new(bus.clone(), crate::Sockets::under(&root.join("run")));
        let shared = Arc::new(Shared::new(config, String::new(), String::new()));
        let feed = shared.feeds.topic(&bus, SkillEvent::TOPIC).unwrap();
        let (mut events, _) = feed.join(&bus.now());

        let (taken, was_taken) = std::sync::mpsc::channel();
        let act = pai_ipc::private_call::fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            1,
            move |asked| {
                let _ = taken.send(asked["id"].as_str().unwrap().to_owned());
                Some(json!({"turn": "given"}))
            },
        );
        let playing = {
            let bus = bus.clone();
            std::thread::spawn(move || {
                let mut says = bus
                    .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
                    .unwrap();
                let id: String = was_taken.recv().unwrap();
                let held =
                    json!({"id": id, "from": "computer", "what": "dance_529", "since_us": 1});
                let began = Instant::now();
                loop {
                    let dances = began.elapsed() < Duration::from_secs(1);
                    let queue = |now: &Value| json!({"now": now, "waiting": []});
                    let none = Value::Null;
                    let head = if dances { &held } else { &none };
                    says.publish_json(
                        pai_ipc::monotonic_us(),
                        &json!({"head": queue(head), "voice": queue(&none),
                            "skills": queue(&none), "posture": null}),
                    )
                    .unwrap();
                    if !dances {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            })
        };

        let began = Instant::now();
        let asks = Map::new();
        let first = call(&shared, &asks).await.unwrap();
        assert_eq!(first["result"]["next"], "The dance is starting.");
        tokio::time::sleep(Duration::from_millis(300)).await;
        let second = call(&shared, &asks).await.unwrap();
        assert_eq!(second["result"]["next"], "I'm still dancing.");

        let mut stage = async || {
            let frame = tokio::time::timeout(Duration::from_secs(5), events.recv())
                .await
                .unwrap()
                .unwrap();
            serde_json::from_slice::<SkillEvent>(&frame.payload)
                .unwrap()
                .stage
        };
        assert_eq!(stage().await, SkillStage::Triggered);
        assert_eq!(stage().await, SkillStage::Done);
        assert!(
            began.elapsed() >= Duration::from_secs(1),
            "not before its end"
        );
        playing.join().unwrap();
        assert_eq!(act.join().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_end_short_of_the_dance_is_heard_and_said() {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let (listening, ends) = heard(&bus).unwrap();
        let mut says = pai_ipc::act_ends::ActEnds::on(&bus, "act").unwrap();
        let end = |ask: &str, outcome: &str, why: Value, undone: Value| {
            json!({"ask": ask, "cause": null, "who": "body", "what": "act.dance_529",
                "outcome": outcome, "why": why, "by": null, "undone": undone,
                "at_us": 2, "took_ms": 1})
        };
        for said in [
            end("another", "did", Value::Null, json!([])),
            end("d1", "failed", json!("would_tip"), json!([])),
        ] {
            let said: RobotOutcome = serde_json::from_value(said).unwrap();
            says.tell(pai_ipc::monotonic_us(), &said).unwrap();
        }
        let began = Instant::now();
        let heard = until_over(listening, ends, "d1");
        assert!(began.elapsed() < ActNow::LASTS, "it ended by the word");
        assert_eq!(
            words("dance", heard.as_ref()),
            "the dance was failed: would_tip"
        );

        let said = |value: Value| words("dance", serde_json::from_value(value).ok().as_ref());
        let step = json!([{"what": "move.draw", "outcome": "dropped", "why": "would_tip"}]);
        assert_eq!(
            said(end("d1", "did", Value::Null, step)),
            "the dance was dropped: would_tip"
        );
        assert_eq!(
            said(end("d1", "cut", json!("stopped"), json!([]))),
            "the dance was cut short: stopped"
        );
        assert_eq!(
            said(end("d1", "did", Value::Null, json!([]))),
            "the dance is over"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// A person's own skill of the name is called, and the lamp's dance only where there is none.
    #[tokio::test]
    async fn a_dance_of_your_own_is_the_one_called() {
        use std::io::{BufRead, BufReader, Write};
        let root = pai_ipc::eyes_who::test_root();
        let skills = root.join("run/pai-skills");
        std::fs::create_dir_all(&skills).unwrap();
        let bus = Bus::new(&root).unwrap();
        let config = crate::Config::new(bus, crate::Sockets::under(&root.join("run")));
        let shared = Arc::new(Shared::new(config, String::new(), String::new()));
        let socket = std::os::unix::net::UnixListener::bind(skills.join("call.sock")).unwrap();
        let theirs = std::thread::spawn(move || {
            for stream in socket.incoming().take(2) {
                let mut stream = stream.unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                writeln!(stream, r#"{{"ok":true,"result":{{"next":"theirs"}}}}"#).unwrap();
            }
        });
        let act = pai_ipc::private_call::fake_server(
            &root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-act.service",
            1,
            |_| Some(json!({"turn": "given"})),
        );
        let asks = async |listed: Option<&str>| {
            let file = skills.join("tools.json");
            match listed {
                Some(name) => {
                    let tools = json!({"tools": [{"name": name}]}).to_string();
                    std::fs::write(file, tools).unwrap();
                }
                None => std::fs::remove_file(file).unwrap(),
            }
            let mut request = Map::new();
            request.insert("name".into(), json!(NAME));
            let service = crate::services::Service::SkillsCall;
            let reply = crate::services::call(service, &shared, request).await;
            reply.unwrap()["result"]["next"].clone()
        };

        assert_eq!(asks(Some(NAME)).await, "theirs", "a skill of their own");
        assert_eq!(asks(None).await, "theirs", "no list to go by");
        assert_eq!(asks(Some("other")).await, "The dance is starting.");
        theirs.join().unwrap();
        assert_eq!(act.join().unwrap().len(), 1, "one ask, the lamp's dance");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn one_dances_at_a_time_and_is_listed_once() {
        let dancing = Dancing::default();
        assert!(dancing.begin("a"));
        assert!(!dancing.begin("b"));
        dancing.end();
        assert!(dancing.begin("b"));

        let once = listed(json!({"tools": [{"name": "other"}]}));
        assert_eq!(once["tools"].as_array().unwrap().len(), 2);
        assert_eq!(listed(once.clone()), once);
    }
}
