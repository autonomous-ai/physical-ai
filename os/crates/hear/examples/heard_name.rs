//! Read a JSON line per sure hearing on stdin. Give the recognizer alternative
//! (transcript, words) plus at_us relative to this recording, and optionally
//! after (transcript from the call onward). No sound, service or key needed.
//! Output stays on the counting machine. Do not post transcripts.
#[path = "../src/address.rs"]
mod address;
use address::Address;
use pai_hear::words::{self, Word};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let name = Address::default();
        name.heard(row["at_us"].as_u64().ok_or("missing at_us")?);
        let after = row["after"]
            .as_str()
            .unwrap_or_default()
            .split_whitespace()
            .map(|word| Word {
                word: word.to_owned(),
                from: 0.0,
                to: 0.0,
            })
            .collect::<Vec<_>>();
        let result = json!({"type":"Results","channel":{"alternatives":[row]}});
        let read = words::heard(&result.to_string()).ok_or("bad alternative")?;
        let written = if after.is_empty() {
            name.write(&read.words, &read.each)
        } else {
            name.live(&read.words, &read.each, &after)
        };
        println!("{}", json!({"before":read.words,"written":written}));
    }
    Ok(())
}
