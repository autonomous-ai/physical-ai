//! For one test alone, never to be joined: asks `pai-memory` as one of the lamp's parts does, one ask a line.
//!
//!     exam_caller BUS_ROOT UNIT USER
//!
//! It stands in for UNIT in the virtual lamp's table of callers. Each line in is one of
//! `{"service","type","body"}`, answered as memory answers, or
//! `{"find": words, "person": id or null, "now_ms": n, "zone": name}`, answered with what the talk
//! would be told: the same ask twice (by words, then whole), worded by the talk's own functions.
use pai_bus::{Bus, service::Client, sim_units};
use pai_local_time::LocalTime;
use pai_mind::bus_door::{Recalling, found, recall_ask};
use pai_mind::remembered::{Asked, Remembered};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead as _, Write as _};
use std::time::Duration;

const WITHIN: Duration = Duration::from_secs(30);

struct Asks {
    bus: Bus,
    source: String,
    clients: HashMap<String, Client>,
    number: u64,
}

impl Asks {
    fn call(&mut self, service: &str, kind: &str, body: &Value) -> Result<Value, String> {
        if !self.clients.contains_key(service) {
            let client = Client::new_private(&self.bus, service, kind, &self.source)
                .map_err(|error| format!("client {service}: {error}"))?;
            self.clients.insert(service.to_owned(), client);
        }
        self.number += 1;
        let id = format!("exam-{}-{}", std::process::id(), self.number);
        let client = self.clients.get_mut(service).ok_or("no client")?;
        client
            .call(&id, body, WITHIN)
            .map_err(|error| format!("call {service}: {error}"))
    }

    fn find(&mut self, line: &Value) -> Result<Value, String> {
        let person = line["person"].as_str().map(str::to_owned);
        let now_ms = line["now_ms"].as_u64().ok_or("now_ms")?;
        let zone = LocalTime::zone(line["zone"].as_str().ok_or("zone")?)
            .map_err(|error| format!("zone: {error}"))?;
        let days = match (line["day_from"].as_str(), line["day_to"].as_str()) {
            (Some(from), Some(to)) => Some((from.to_owned(), to.to_owned())),
            _ => None,
        };
        let mut ask = recall_ask(&Asked {
            line: "exam".to_owned(),
            words: line["find"].as_str().ok_or("find")?.to_owned(),
            person: person.clone(),
            of_a_line: true,
            days,
        });
        // As the talk asks: what words find is there at once and begins the meaning, the second ask brings it.
        ask["words_first"] = true.into();
        let by_words = self.call("memory/recall", "pai_msgs/Recall", &ask)?;
        ask["words_first"] = false.into();
        let whole = self.call("memory/recall", "pai_msgs/Recall", &ask)?;
        let reply = if whole["ok"] == false { &by_words } else { &whole };
        let back = found(reply, Some((&zone, now_ms)), Recalling::ThinkingBack);
        let beside = found(reply, Some((&zone, now_ms)), Recalling::ForTheLine);
        let told = self.call(
            pai_msgs::memory_page::SERVICE,
            pai_msgs::memory_page::TYPE,
            &pai_msgs::MemoryTold::ask(person.as_deref()),
        )?;
        let standing = match serde_json::from_value::<pai_msgs::MemoryTold>(told.clone()) {
            Ok(told) => Remembered {
                week: Some(told.week),
                person: told.person,
                today: Some(told.today),
            }
            .told(),
            Err(error) => return Err(format!("told: {error}")),
        };
        Ok(json!({
            "ok": reply["ok"], "error": reply["error"], "whole_ok": whole["ok"],
            "vector_wait_us": whole["vector_wait_us"], "brought": back.brought,
            "not_told": back.not_told, "thinking_back": back.lines, "beside_the_line": beside.lines,
            "standing": standing, "raw": reply,
        }))
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [root, unit, user] = given.as_slice() else {
        return Err("exam_caller BUS_ROOT UNIT USER".into());
    };
    let root = std::path::PathBuf::from(root);
    sim_units::Table::at(root.join(sim_units::TABLE_FILE))?.started(
        std::process::id(),
        unit,
        user,
    )?;
    let mut asks = Asks {
        bus: Bus::new(root)?,
        source: unit.trim_end_matches(".service").to_owned(),
        clients: HashMap::new(),
        number: 0,
    };
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line: Value = serde_json::from_str(&line?)?;
        let answer = if line.get("find").is_some() {
            asks.find(&line)
        } else {
            match (line["service"].as_str(), line["type"].as_str()) {
                (Some(service), Some(kind)) => asks.call(service, kind, &line["body"]),
                _ => Err("service and type".to_owned()),
            }
        };
        let answer = answer.unwrap_or_else(|why| json!({"failed": why}));
        writeln!(out, "{answer}")?;
        out.flush()?;
    }
    Ok(())
}
