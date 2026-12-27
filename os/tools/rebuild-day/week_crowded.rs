//! Test the same questions amid 13 days of other talk. No answers or model scoring.

use pai_memory::{
    Options,
    days::Days,
    days_protocol,
    semantic::local::{Local, Model},
    store::LocalTime,
};
use pai_mind::{
    bus_door::{self, Recalling},
    remembered::Asked,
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

    let who = "p-0123456789abcdef";
    let text = fs::read_to_string(file).unwrap();
    let stories: Vec<Vec<_>> = text
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect())
        .collect();
    let jobs = [
        "Please give me a little more light for the",
        "I have to pick up the",
        "I haven't found a place to store the",
        "How long does it take to clean the",
        "Has anyone seen the",
        "I think I should return the",
        "I might have left a mark on the",
        "What was the last thing I told you about the",
        "I was hoping to borrow the",
        "Could you show me how to mend the",
        "Is it possible to borrow the",
        "I just put a label on the",
        "What did we decide about the",
        "I remember writing a note about the",
        "Please remind me to put away the",
        "I made room on the top shelf for the",
        "I was really upset about losing the",
        "I wonder what happened to the",
        "I'd like to make room for the",
        "I could do with a new",
    ];
    let objects = [
        "desk mat",
        "stapler",
        "umbrella",
        "whiteboard",
        "violin case",
        "camera bag",
        "notebook",
        "tea towel",
        "laptop stand",
        "suitcase",
        "pencil sharpener",
        "paintbrush",
        "toolbox",
    ];
    let mut filler = Vec::new();
    for (d, thing) in objects.iter().enumerate() {
        for (j, start) in jobs.iter().enumerate() {
            let at = on("2026-12-14") + d as u64 * 86_400_000 + j as u64 * 1_800_000;
            filler.push((at, format!("{start} {thing}."), "I see."));
        }
    }
    let cache = Arc::new(Mutex::new(
        std::collections::HashMap::<String, Vec<f32>>::new(),
    ));
    for (group, col) in [("E", 3), ("O", 4)] {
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
        let vectors = cache.clone();
        let (done, ready) = mpsc::channel();
        let engine = Local::new(
            "fixture",
            Box::new(move |text| {
                let mut memo = vectors.lock().unwrap();
                let vector = match memo.get(text) {
                    Some(vector) => vector.clone(),
                    None => {
                        let v = encoder.lock().unwrap().embed(text)?;
                        memo.insert(text.to_owned(), v.clone());
                        v
                    }
                };
                done.send(()).unwrap();
                Ok(vector)
            }),
        )
        .with_exchanges(true);
        store.enable_semantic(Box::new(engine)).unwrap();

        let mut all = filler.clone();
        for (i, row) in stories.iter().enumerate() {
            all.push((
                first + 60_000 * (i as u64 + 1),
                row[1].to_string(),
                "I see.",
            ));
            all.push((
                updated + 60_000 * (i as u64 + 1),
                row[col].to_string(),
                "Thanks for the update.",
            ));
        }
        all.sort_by_key(|row| row.0);
        for (at, words, said) in all {
            send(
                &mut store,
                json!({"op":"append","at_unix_ms":at,"heard":words,"said":said,"speaker":who}),
                now,
            );
            ready.recv_timeout(Duration::from_secs(30)).unwrap();
        }
        store.semantic_idle().unwrap();
        for (i, row) in stories.iter().enumerate() {
            let mut ask = bus_door::recall_ask(&Asked {
                line: row[0].into(),
                words: row[5].into(),
                person: Some(who.into()),
                of_a_line: true,
                ..Default::default()
            });
            for words in [true, false] {
                ask["words_first"] = json!(words);
                let reply = send(&mut store, ask.clone(), now);
                let found = bus_door::found(&reply, Some((&zone, now)), Recalling::ForTheLine)
                    .lines
                    .join("\n");
                println!(
                    "W{:02}{group} {} {} {} {}",
                    i + 1,
                    if words { "words" } else { "full" },
                    reply["entries"].as_array().unwrap().len(),
                    found.contains(row[1]),
                    found.contains(row[col])
                );
            }
        }
    }
}
