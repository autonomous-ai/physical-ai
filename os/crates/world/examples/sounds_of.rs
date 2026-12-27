//! What a recorded hour's sounds become (contract 0.370): `sounds_of < LINES`, one JSON object to a line, `{"topic", "at_us",
//! "body"}`, in the order they were sent. Taken are `ears/classes`, `ears/sudden`, `body/now`, `speaker/played` and
//! `voice/state`. It prints each sound that `pai-world` tells of, when, and by what name; no sound and no word is in it.
use pai_bus::Message;
use pai_msgs::WorldEventKind;
use pai_world::{
    World,
    read::{self, Clock, Counts, Input},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};

const INPUTS: [Input; 5] = [
    Input::Sound,
    Input::Sudden,
    Input::BodyNow,
    Input::Played,
    Input::VoiceState,
];

fn main() -> io::Result<()> {
    let (mut world, mut counts) = (World::new(), Counts::default());
    let mut first_us = None;
    for (seq, line) in io::stdin().lock().lines().enumerate() {
        let line: Value = serde_json::from_str(&line?)?;
        let topic = line["topic"].as_str().unwrap_or_default();
        let Some(input) = INPUTS
            .into_iter()
            .find(|input| input.topic_and_type().0 == topic)
        else {
            continue;
        };
        let now_us = line["at_us"].as_u64().unwrap_or_default();
        let began_us = *first_us.get_or_insert(now_us);
        let header = json!({"topic": topic, "kind": "event", "enc": "json", "type": input.topic_and_type().1, "source": "recording",
            "boot": "recording", "seq": seq + 1, "at_us": now_us, "at_unix_ms": now_us / 1_000});
        let message = Message {
            header: serde_json::from_value(header)?,
            payload: serde_json::to_vec(&line["body"])?,
            gap: 0,
            publisher_restarted: false,
            expired: false,
        };
        let clock = Clock {
            now_us,
            now_unix_ms: now_us / 1_000,
        };
        read::feed(&mut world, input, &message, clock, &mut counts);
        world.view(now_us, false);
        for event in world.take_events() {
            if matches!(
                event.kind,
                WorldEventKind::Sound | WorldEventKind::SuddenSound
            ) {
                let names: Vec<String> = (event.sounded_like.iter())
                    .map(|guess| format!("{} {}", guess.name, guess.sure_percent))
                    .collect();
                let at_s = (event.at_us - began_us) as f64 / 1e6;
                println!("{at_s:.1}\t{:?}\t{}", event.kind, names.join(", "));
            }
        }
    }
    eprintln!("not readable: {}", counts.unreadable);
    Ok(())
}
