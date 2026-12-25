//! Times one ask by the bus on the virtual lamp, as the talk makes it (`act/ask`, to `pai-act`) or as
//! `pai-act` and the kit's bridge make it (`actions/call`, to `pai-actions`), and says when the light
//! was asked for and shown. For `os/tools/brain-counts/doors/doors.py`; nothing here is the product's.
//!
//! `doors_bus BUS talk|act COUNT [new]` waits for a line on stdin (its caller is named to the bus's table first), then
//! prints a line a call: when it began and ended (CLOCK_MONOTONIC us) and its answer. `act-tools` asks for nothing to
//! change: a call for a function there is none of. `new` makes a new client for each call.
//! `doors_bus BUS watch` prints each `light/command`, `light/request` and `light/state` as it comes.
use pai_bus::{Bus, monotonic_us, service::Client};
use pai_msgs::ActAskReply;
use serde_json::{Value, json};
use std::{io, thread, time::Duration};

const COLOURS: [&str; 2] = ["blue", "warm"];

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (root, way) = match args.as_slice() {
        [root, way, ..] => (root, way.as_str()),
        _ => {
            return Err(io::Error::other(
                "doors_bus BUS talk|act|act-tools|watch [COUNT] [new]",
            ));
        }
    };
    let bus = Bus::new(root)?;
    if way == "watch" {
        return watch(&bus);
    }
    let count: usize = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(1);
    let new = args.get(3).is_some_and(|word| word == "new");
    io::stdin().read_line(&mut String::new())?;
    let open = || match way {
        "talk" => Client::new_private(&bus, ActAskReply::SERVICE, ActAskReply::STEM, "mind"),
        _ => Client::new_private(&bus, "actions/call", "pai_msgs/ActionsCall", "act"),
    };
    let mut kept: Option<Client> = None;
    for n in 0..count {
        let colour = COLOURS[n % 2];
        let id = format!("doors-{}-{n}", std::process::id());
        let began = monotonic_us();
        let body = match way {
            "talk" => json!({"id": id, "at_us": began, "from": "talk",
                "action": {"kind": "call", "what": "light_colour", "args": {"colour": colour}}}),
            "act" => {
                json!({"op": "call", "name": "light_colour", "args": {"colour": colour}, "id": id})
            }
            _ => json!({"op": "call", "name": "no_such_function", "args": {}, "id": id}),
        };
        if new {
            kept = None;
        }
        let client = match kept.as_mut() {
            Some(client) => client,
            None => kept.insert(open()?),
        };
        let answer = client
            .call(&id, &body, Duration::from_secs(5))
            .unwrap_or_else(|error| Value::String(error.to_string()));
        println!(
            "{}",
            json!({"began": began, "ended": monotonic_us(), "answer": answer})
        );
        thread::sleep(Duration::from_millis(150));
    }
    Ok(())
}

fn watch(bus: &Bus) -> io::Result<()> {
    let mut readers = Vec::new();
    for topic in ["light/command", "light/request", "light/state"] {
        let mut heard = bus.subscribe(topic, "doors_watch")?;
        readers.push(thread::spawn(move || {
            while let Ok(message) = heard.recv(Duration::from_secs(3600)) {
                let Some(message) = message else { continue };
                let said: Value = message.parse().unwrap_or_default();
                println!(
                    "{}",
                    json!({"topic": topic, "at": monotonic_us(), "said": said})
                );
            }
        }));
    }
    for reader in readers {
        let _ = reader.join();
    }
    Ok(())
}
