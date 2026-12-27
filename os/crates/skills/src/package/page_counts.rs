//! Completed personal page requests, split by their authenticated origin.
//! Only the manage helper writes these totals. They never identify a page,
//! a request or a person. The report takes a difference between readings.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

const FILE: &str = "page-counts.json";
const NEW: &str = "page-counts.json.new";
const LOCK: &str = ".page-counts.lock";

#[derive(Default, Serialize, Deserialize)]
struct Count {
    kept: u64,
    on: u64,
    left_off: u64,
    refused: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Totals {
    made_by_voice: Count,
    made_by_app: Count,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    from: Origin,
    state: Outcome,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Origin {
    Talk,
    App,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    On,
    Off,
    NotKept,
}

fn read(state: &Path) -> io::Result<Totals> {
    let file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(state.join(FILE))
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Totals::default()),
        Err(e) => return Err(e),
    };
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    serde_json::from_reader(file.take(1024)).map_err(io::Error::other)
}

pub(super) fn report(state: &Path) -> Result<Value, String> {
    read(state).map(|t| json!(t)).map_err(|e| e.to_string())
}

fn discard(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub(super) fn forget(state: &Path, wait: Duration) -> io::Result<()> {
    if !state.is_dir() {
        return Ok(());
    }
    let _held = crate::usage::hold_counts(&state.join(LOCK), wait, true)?;
    discard(&state.join(NEW))?;
    discard(&state.join(FILE))
}

pub(super) fn record(state: &Path, wait: Duration, receipt: &Value) -> Result<Value, String> {
    let r: Receipt = serde_json::from_value(receipt.clone()).map_err(|_| "invalid page receipt")?;
    write(state, wait, r).map_err(|e| e.to_string())?;
    Ok(json!({"counted": true}))
}

fn write(state: &Path, wait: Duration, receipt: Receipt) -> io::Result<()> {
    let _held = crate::usage::hold_counts(&state.join(LOCK), wait, true)?;
    let mut totals = read(state)?;
    let count = match receipt.from {
        Origin::Talk => &mut totals.made_by_voice,
        Origin::App => &mut totals.made_by_app,
    };
    let outcome = match receipt.state {
        Outcome::On => &mut count.on,
        Outcome::Off => &mut count.left_off,
        Outcome::NotKept => &mut count.refused,
    };
    *outcome = outcome.saturating_add(1);
    count.kept = count.on.saturating_add(count.left_off);
    let temp = state.join(NEW);
    discard(&temp)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    file.write_all(&serde_json::to_vec(&totals).map_err(io::Error::other)?)?;
    file.sync_all()?;
    fs::rename(temp, state.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::super::{Asker, Pushes, asked};
    use super::*;

    #[test]
    fn only_tasks_counts_and_only_cloud_reads_then_forgets() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let call = |asker, request: Value| {
            let pushes = Pushes {
                asker,
                dev: root,
                push: root,
                kit: None,
                key_file: root,
            };
            let mut out = Vec::new();
            asked(
                root,
                root,
                root,
                Duration::ZERO,
                None,
                Some(pushes),
                request.to_string().as_bytes(),
                &mut out,
            )
            .unwrap();
            serde_json::from_slice::<Value>(&out).unwrap()
        };
        let tally = |from, state| json!({"count_page": {"from":from,"state":state}});
        let read = || json!({"page_counts":{}});
        for peer in [Asker::App, Asker::Control, Asker::Bridge] {
            assert!(call(peer, tally("talk", "on"))["refused"].is_string());
        }
        for peer in [Asker::Tasks, Asker::Control, Asker::Bridge] {
            assert!(call(peer, read())["refused"].is_string());
        }
        for bad in [
            json!({"count_page":{"from":"talk","state":"on","words":"private"}}),
            tally("unknown", "on"),
            tally("talk", "making"),
        ] {
            assert!(call(Asker::Tasks, bad)["refused"].is_string());
        }
        for (origin, outcome) in [("talk", "on"), ("app", "off"), ("app", "not_kept")] {
            assert_eq!(
                call(Asker::Tasks, tally(origin, outcome))["done"]["counted"],
                true
            );
        }
        let totals = json!({"made_by_voice":{"kept":1,"on":1,"left_off":0,"refused":0},
                            "made_by_app":{"kept":1,"on":0,"left_off":1,"refused":1}});
        assert_eq!(call(Asker::App, read())["done"], totals);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(root.join(FILE)).unwrap()).unwrap(),
            totals
        );
        assert!(call(Asker::App, json!({"forget_counts":{}}))["done"].is_string());
        assert!(!root.join(FILE).exists());
        assert_eq!(call(Asker::App, read())["done"], json!(Totals::default()));
    }
}
