//! `pai-learn` itself, from the end of a talk to memory's mark (contract 0.527): the program on a bus of its own, memory's real store
//! behind its services, and two models. The one the lists go to refuses, so what they left there is asked whatever comes of those.
mod common;

use pai_bus::Bus;
use pai_bus::service::{Server, Writer};
use pai_memory::days::Days;
use pai_memory::days_protocol::answer;
use pai_memory::store::{LocalTime, Options};
use pai_msgs::WorldState;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const NOW: u64 = 1_791_892_800_000;
const ANA: &str = "p-0123456789abcdef";
/// Where the thinking's model is asked, by the door below, and nowhere else.
const PATH: &str = "/the/door/v1";

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn what_they_left_there_is_marked_though_no_list_is_made() {
    let tmp = tempfile::Builder::new()
        .prefix("ll")
        .tempdir_in("/tmp")
        .unwrap();
    let dir = tmp.path();
    let bus = Bus::new(dir.join("b")).unwrap();
    let bind =
        |name, ty| Server::bind_private(&bus, name, ty, "memory", &[Writer::same_user()]).unwrap();
    let mut remember = bind("memory/remember", "pai_msgs/Remember");
    let mut recall = bind("memory/recall", "pai_msgs/Recall");
    let mut page = bind(pai_msgs::memory_page::SERVICE, pai_msgs::memory_page::TYPE);
    let options = Options {
        dir: dir.join("store"),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let mut store = Days::open(options, NOW).unwrap();
    let mut ask = |body: &Value| -> Value {
        let answer = answer(&mut store, body.to_string().as_bytes(), NOW);
        serde_json::from_str(answer.line.trim()).unwrap()
    };
    for (minute, heard, said) in [
        (0, "my sister is coming at six", "Is she staying?"),
        (1, "I had the interview today", "How did it go?"),
        (2, "what's the weather tomorrow?", "Rain in the morning."),
    ] {
        let at = NOW - 600_000 + minute * 60_000;
        ask(&pai_mind::journal_line(at, heard, said, Some(ANA.into())));
    }
    let first = "what somebody said to a small lamp on their desk";
    let turn = |when: &str, say: &str| json!({"first": first, "when": when, "again": true, "first_ms": 1, "every_ms": 1, "say": say});
    let script = json!({"turns": [turn("They said: \"I had the interview", "left"), turn("They said", "answered")]});
    let script = pai_model_standin::Script::parse(&script.to_string()).unwrap();
    let model = pai_model_standin::Standin::start(script).unwrap();
    model.only_chat_at(&format!("{PATH}/chat/completions"));
    let base = model.base_url();
    let origin = base.strip_suffix("/v1").unwrap();
    let private = |name: &str, text: String| {
        let file = dir.join(name);
        fs::write(&file, text).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        file
    };
    let key = private("key", model.token().to_owned());
    let settings = json!({"llm_base_url": base, "llm_model": "lists", "llm_credential_file": key});
    let settings = private("settings.json", settings.to_string());
    let models = private("models", format!("pai-thought thinks {origin}{PATH}\n"));
    let _learn = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-learn"))
            .env_clear()
            .arg("--bus-root")
            .arg(dir.join("b"))
            .arg("--second-config")
            .arg(&settings)
            .arg("--models")
            .arg(&models)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut world = bus
        .publisher_declared(
            WorldState::TOPIC,
            &WorldState::declaration(),
            WorldState::SOURCE,
        )
        .unwrap();
    let (began, mut n, mut marks) = (Instant::now(), 0, Vec::new());
    while marks.is_empty() {
        assert!(began.elapsed() < Duration::from_secs(60), "never marked");
        n += 1;
        let now = pai_bus::monotonic_us();
        let view = common::world(now, n, false);
        world.publish_json(now, &view).unwrap();
        if let Some(asked) = remember.recv(Duration::from_millis(20)).unwrap() {
            let reply = match asked.body["begin"] == true {
                true => json!({"ok": true, "from": 1}),
                false => {
                    let reply = ask(&asked.body);
                    marks.push((asked.body.clone(), reply["left"].clone()));
                    reply
                }
            };
            remember.reply(asked, Ok(reply)).unwrap();
        }
        if let Some(asked) = recall.recv(Duration::from_millis(20)).unwrap() {
            let reply = ask(&asked.body);
            recall.reply(asked, Ok(reply)).unwrap();
        }
        if let Some(asked) = page.recv(Duration::from_millis(20)).unwrap() {
            page.reply(asked, Ok(json!({"text": "", "through": null})))
                .unwrap();
        }
    }
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].0["op"], "left_there");
    assert_eq!(marks[0].1, true);
    let last = store.written_of(ANA).unwrap().last;
    let left: Vec<_> = last
        .iter()
        .map(|line| (line.heard.as_str(), line.left))
        .collect();
    assert_eq!(
        left,
        [
            ("my sister is coming at six", false),
            ("I had the interview today", true),
            ("what's the weather tomorrow?", false)
        ]
    );
}
