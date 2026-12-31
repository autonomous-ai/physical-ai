//! The real learner is killed between memory's atomic replacement and its reply.
//! The private bus peers below stand in for the service loop, using memory's real
//! page files. The scripted model records every line it was asked to read.
mod common;

use pai_bus::{
    Bus,
    service::{Server, Writer},
};
use pai_memory::{pages::Pages, store::LocalTime};
use pai_msgs::WorldState;
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const WHO: &str = "p-0123456789abcdef";
const OTHER: &str = "p-0123456789abcdee";

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(server: &mut Server, answer: impl FnOnce(&Value) -> Value) {
    let ask = server
        .recv(Duration::from_secs(30))
        .unwrap()
        .expect("learner request");
    let reply = answer(&ask.body);
    server.reply(ask, Ok(reply)).unwrap();
}

fn open(dir: &Path) -> Pages {
    Pages::open(dir, LocalTime::Offset(0), 30).unwrap()
}

#[derive(Clone, Copy)]
enum Start {
    New,
    Upgrade,
    Forget,
}

fn interrupted(start: Start) {
    let tmp = tempfile::Builder::new()
        .prefix("lr")
        .tempdir_in("/tmp")
        .unwrap();
    let dir = tmp.path();
    let bus = Bus::new(dir.join("b")).unwrap();
    let bind =
        |name, ty| Server::bind_private(&bus, name, ty, "memory", &[Writer::same_user()]).unwrap();
    let mut remember = bind("memory/remember", "pai_msgs/Remember");
    let mut recall = bind("memory/recall", "pai_msgs/Recall");
    let mut page = bind(pai_msgs::memory_page::SERVICE, pai_msgs::memory_page::TYPE);
    let pages = open(dir);
    match start {
        Start::New => {}
        Start::Upgrade => {
            pages.learned(Some(WHO), &["Existing fact".into()]).unwrap();
        }
        Start::Forget => {
            pages
                .learned_through(Some(WHO), &["Gone".into()], Some(205))
                .unwrap();
            pages.forget_list(None).unwrap();
        }
    }
    drop(pages);
    // First conversation is one line, then 203 more. Leave a hole for a
    // forgotten exchange or a line belonging to a different person.
    let ids: Vec<u64> = (1..=205).filter(|n| *n != 90).collect();
    let turns: Vec<_> = (0..7)
        .map(|i| {
            json!({"first_ms":1,"every_ms":1,
        "say":json!({"list":if i==0 {vec!["First"]} else {vec!["First","Middle"]}}).to_string()})
        })
        .collect();
    let script = pai_model_standin::Script::parse(&json!({"turns":turns}).to_string()).unwrap();
    let model = pai_model_standin::Standin::start(script).unwrap();
    let key = dir.join("key");
    let settings = dir.join("settings.json");
    fs::write(&key, model.token()).unwrap();
    fs::write(
        &settings,
        json!({"llm_base_url":model.base_url(),"llm_model":"test",
        "llm_credential_file":key})
        .to_string(),
    )
    .unwrap();
    for file in [key, settings.clone()] {
        fs::set_permissions(file, fs::Permissions::from_mode(0o600)).unwrap();
    }
    for resume in [false, true] {
        let pages = open(dir);
        let mut child = Running(
            Command::new(env!("CARGO_BIN_EXE_pai-learn"))
                .env_clear()
                .arg("--bus-root")
                .arg(dir.join("b"))
                .arg("--second-config")
                .arg(&settings)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        // The room keeps talking across the start and the restart. In the first
        // case it is a conversation with the lamp through its first look.
        let mut world = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        let start_talking = matches!(start, Start::New) && !resume;
        let began = Instant::now();
        let mut closed = None;
        for n in 1.. {
            let talking = start_talking && began.elapsed() < Duration::from_secs(6);
            let now = pai_bus::monotonic_us();
            let view = common::world(now, n, talking);
            world.publish_json(now, &view).unwrap();
            if !talking {
                closed.get_or_insert_with(Instant::now);
            }
            if let Some(ask) = remember.recv(WorldState::EVERY).unwrap() {
                assert!(!talking, "learning started during the talk");
                eprintln!(
                    "conversation closed to start of learning: {:?}",
                    closed.unwrap().elapsed()
                );
                assert_eq!(ask.body["begin"], true);
                let mark = json!({"ok":true,"from":pages.list_mark()});
                remember.reply(ask, Ok(mark)).unwrap();
                break;
            }
            assert!(
                began.elapsed() < Duration::from_secs(30),
                "the TV held up learning"
            );
        }
        serve(&mut recall, |q| {
            assert_eq!(*q, json!({"op":"said_by","back":0}));
            json!({"said":{(WHO):205}})
        });
        serve(&mut page, |q| {
            assert_eq!(q["who"], WHO);
            let (answer, through) = pages.learned_page(WHO).unwrap();
            assert_eq!(through, resume.then_some(1));
            json!({"text":answer.text,"through":through})
        });
        let mut cursor = u64::from(resume);
        while cursor < 205 {
            serve(&mut recall, |q| {
                assert_eq!(q["after"], cursor);
                assert_eq!(q["person"], WHO);
                let exchanges: Vec<_> = ids
                    .iter()
                    .copied()
                    .filter(|id| *id > cursor)
                    .take(q["limit"].as_u64().unwrap() as usize)
                    .map(|id| {
                        json!({"id":id,"heard":format!("fact{id}"),
                        "at_unix_ms":if id==1 {1} else {600000+id}})
                    })
                    .collect();
                cursor = exchanges.last().unwrap()["id"].as_u64().unwrap();
                json!({"exchanges":exchanges,"more":cursor<205})
            });
        }
        loop {
            let ask = remember
                .recv(Duration::from_secs(30))
                .unwrap()
                .expect("save batch");
            let body = &ask.body;
            assert_eq!(body["from"], pages.list_mark());
            assert_eq!(body["person"], WHO);
            let through = body["through"].as_u64().unwrap();
            let list: Vec<String> = serde_json::from_value(body["list"].clone()).unwrap();
            let kept = pages
                .learned_through(Some(WHO), &list, Some(through))
                .unwrap();
            if !resume {
                assert_eq!(through, 1);
                child.0.kill().unwrap();
                assert!(!child.0.wait().unwrap().success());
                // Even another speaker's forget cannot roll this page forward.
                pages.forget_person(OTHER).unwrap();
                break;
            }
            remember
                .reply(ask, Ok(json!({"ok":true,"kept":kept})))
                .unwrap();
            if through == 205 {
                break;
            }
        }
    }
    let asked = model.asked();
    let inputs: Vec<Value> = asked
        .iter()
        .map(|a| serde_json::from_str(a.body["messages"][1]["content"].as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(inputs[1]["list"], json!(["First"]));
    let facts: Vec<_> = inputs
        .iter()
        .flat_map(|i| i["talk"].as_array().unwrap())
        .map(|l| l["heard"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        facts,
        ids.iter().map(|id| format!("fact{id}")).collect::<Vec<_>>()
    );
    let (answer, through) = open(dir).learned_page(WHO).unwrap();
    assert_eq!(through, Some(205));
    assert_eq!(
        pai_learn::learner::listed(&answer.text),
        ["First", "Middle"]
    );
}

#[test]
fn kill_after_first_batch() {
    interrupted(Start::New)
}
#[test]
fn kill_while_upgrading_an_unmarked_list() {
    interrupted(Start::Upgrade)
}
#[test]
fn kill_during_rebuild_after_forget() {
    interrupted(Start::Forget)
}
