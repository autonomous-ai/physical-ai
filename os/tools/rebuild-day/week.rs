//! Create the fixed, invented week inputs. See WEEK.md. No chat service is called.
use pai_learn::{learner, list};
use pai_memory::{
    Options,
    days::Days,
    days_protocol,
    semantic::local::{Local, Model},
    store::LocalTime,
};
use pai_mind::{
    bus_door::{self, Recalling},
    remembered::{Asked, Remembered},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

fn send(store: &mut Days, request: Value, now: u64) -> Value {
    let line = days_protocol::answer(store, request.to_string().as_bytes(), now).line;
    let reply: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(reply["ok"], true, "{reply}");
    reply
}

fn main() {
    let file = PathBuf::from("tools/rebuild-day/weeks.tsv");
    let pins: Value =
        serde_json::from_str(&fs::read_to_string("deploy/product/models.json").unwrap()).unwrap();
    let digest = |file: &str| {
        pins["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pin| pin["path"] == format!("/opt/pai/memory/models/semantic/{file}"))
            .unwrap()["sha256"]
            .as_str()
            .unwrap()
    };
    let path = PathBuf::from(std::env::var_os("PAI_MEMORY_SEMANTIC_MODEL").unwrap());
    let model = Arc::new(Mutex::new(
        Model::open(&path, digest("model.onnx"), digest("tokenizer.json")).unwrap(),
    ));
    let zone = LocalTime::Offset(420);
    let on =
        |date: &str| (pai_local_time::day_of(date).unwrap() as u64) * 86_400_000 + 3 * 3_600_000;
    let now = on("2026-12-27");
    let updated = on("2026-12-24");
    let first = on("2026-12-17");
    let time = pai_mind::time::told(&zone, now);
    let who = "p-0123456789abcdef";
    let mut rows = Vec::new();
    let acts = pai_msgs::ActLibrary::default();
    let prefix = pai_mind::prompt(&acts, None, None, &[]);
    let prefix = prefix.split("\n\nThe lamp's world view").next().unwrap();
    for (n, line) in fs::read_to_string(file)
        .unwrap()
        .lines()
        .skip(1)
        .enumerate()
    {
        let parts: Vec<_> = line.split('\t').collect();
        let [topic, opening, prior, closed, open, question] = parts[..] else {
            panic!("row {n}")
        };
        for (ended, latest) in [(true, closed), (false, open)] {
            let old = [prior.to_owned()];
            let exchange =
                json!({"heard":latest,"said":"Thanks for the update.","at_unix_ms":updated});
            let mut input = learner::input(
                Some(pai_mind::time::told(&zone, updated + 600_000)),
                &old,
                &[exchange],
                |at| Some(pai_mind::time::told(&zone, at)),
            );
            input["who"] = json!("Jo");
            let learn = list::ask(&input).unwrap();
            assert_eq!(learn[0]["content"], list::PROMPT);
            let scratch = tempfile::tempdir().unwrap();
            let mut store = Days::open(
                Options {
                    dir: scratch.path().join("m"),
                    keep_days: 30,
                    local: LocalTime::Offset(420),
                },
                now,
            )
            .unwrap();
            let encoder = model.clone();
            let (done, ready) = mpsc::channel();
            let engine = Local::new(
                "fixture",
                Box::new(move |text| {
                    let vector = encoder.lock().unwrap().embed(text)?;
                    done.send(()).unwrap();
                    Ok(vector)
                }),
            )
            .with_exchanges(true);
            store.enable_semantic(Box::new(engine)).unwrap();
            for (at, words, said) in [
                (first, opening, "I see."),
                (updated, latest, "Thanks for the update."),
            ] {
                send(
                    &mut store,
                    json!({"op":"append","at_unix_ms":at,"heard":words,"said":said,"speaker":who}),
                    now,
                );
                ready.recv_timeout(Duration::from_secs(30)).unwrap();
            }
            store.semantic_idle().unwrap();
            let ask = bus_door::recall_ask(&Asked {
                line: topic.into(),
                words: question.into(),
                person: Some(who.into()),
                of_a_line: true,
                ..Default::default()
            });
            let reply = send(&mut store, ask, now);
            let found = bus_door::found(&reply, Some((&zone, now)), Recalling::ForTheLine);
            let person = pai_msgs::MemoryOfPerson {
                name: Some("Jo".into()),
                week: Some(pai_msgs::Chapter {
                    from: "2026-12-14".into(),
                    to: "2026-12-20".into(),
                    text: prior.into(),
                }),
                ..Default::default()
            };
            let memory = Remembered {
                person: Some(person),
                ..Default::default()
            };
            let prompt =
                pai_mind::prompt_remembering(&acts, None, &memory, None, Some(&time), &found.lines);
            let suffix = prompt.strip_prefix(prefix).unwrap();
            rows.push(json!({"id":format!("W{:02}{}",n+1,if ended {"E"} else {"O"}),"learn":learn[1]["content"],"suffix":suffix,"question":question,"begin_seen":suffix.contains(opening),"update_seen":suffix.contains(latest)}));
            eprintln!("{topic} {ended} {}", found.lines.len());
        }
    }
    let note = pai_mind::learned_note(&["#".into()]);
    println!(
        "{}",
        json!({"list_prompt":list::PROMPT,"note":note.strip_suffix('#').unwrap(),"prefix":prefix,"cases":rows})
    );
}
