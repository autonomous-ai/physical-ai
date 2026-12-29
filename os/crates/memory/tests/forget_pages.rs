//! A forget of one thing reaches the day's and people's pages (#13092): the real server on a real socket,
//! the Days store, pages written by `Pages::note` and `Pages::note_about`. Every way of forgetting one
//! thing, and the room's forget everything, leaves no page with the forgotten word; what a page holds from
//! before the forgotten thing was said stays.
use pai_memory::{Options, Server, days::Days, pages::Pages, store::LocalTime};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

/// 2026-10-13 12:00 UTC: when the marked thing is said.
const NOON: u64 = 1_791_892_800_000;
/// Three days before, when only other things were said.
const BEFORE: u64 = NOON - 3 * 86_400_000;
const ORLA: &str = "p-a1a1a1a1a1a1a1a1";
const BRAM: &str = "p-b2b2b2b2b2b2b2b2";
const MARK: &str = "Zorbelline";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(format!("/tmp/lpg{}{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::DirBuilder::new()
            .mode(0o700)
            .create(dir.join("store"))
            .unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ask(socket: &Path, request: &Value) -> Value {
    let stream = UnixStream::connect(socket).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut client = BufReader::new(stream);
    client
        .get_mut()
        .write_all(format!("{request}\n").as_bytes())
        .unwrap();
    let mut line = String::new();
    client.read_line(&mut line).unwrap();
    let answer: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(answer["ok"], true, "{request}: {answer}");
    answer
}

/// Each page's file name and text, under the pages' `days` and `people`.
fn pages(store: &Path) -> Vec<(String, String)> {
    let mut all = Vec::new();
    for dir in ["days", "people"] {
        for entry in fs::read_dir(store.join(pai_memory::pages::DIR).join(dir)).unwrap() {
            let file = entry.unwrap().path();
            let name = format!("{dir}/{}", file.file_name().unwrap().to_str().unwrap());
            all.push((name, fs::read_to_string(&file).unwrap()));
        }
    }
    all.sort();
    all
}

/// Orla's thing (an exchange and what was kept of it) and the room's (a line she was seen saying and what
/// was kept of it), said at noon, noted on today's page and on both people's pages; other things noted
/// three days before. `forget` (from the ids) forgets one way; then no page holds the word, and what was
/// noted of Orla before stays, and the day's page before too when `one` thing was forgotten (the room's
/// forget everything takes every day's page, after its answer).
fn forgets_from_the_pages(name: &str, forget: impl Fn(&Value) -> Value, one: bool) {
    let scratch = Scratch::new(name);
    let store_dir = scratch.0.join("store");
    let local = || LocalTime::Offset(0);
    let pages_now = Pages::open(&store_dir, local(), 30).unwrap();
    pages_now.note(BEFORE, "watered the garden").unwrap();
    pages_now
        .note_about(ORLA, BEFORE, "likes the garden")
        .unwrap();
    pages_now
        .note(NOON, &format!("Orla named her kite {MARK}"))
        .unwrap();
    pages_now
        .note_about(ORLA, NOON, &format!("her kite is {MARK}"))
        .unwrap();
    pages_now
        .note_about(BRAM, NOON, &format!("saw the kite {MARK} in the hall"))
        .unwrap();
    let store = Days::open(
        Options {
            dir: store_dir.clone(),
            keep_days: 30,
            local: local(),
        },
        NOON,
    )
    .unwrap();
    let socket = scratch.0.join("m.sock");
    let mut server = Server::bind(&socket).unwrap();
    server.keeping_pages(pages_now);
    let stopper = server.stopper();
    let serving = thread::spawn(move || {
        let mut store = store;
        let mut now = NOON;
        server.run(
            &mut store,
            &mut || {
                now += 1;
                now
            },
            &mut |_| {},
        )
    });
    let exchange = ask(
        &socket,
        &json!({"op":"append","person":ORLA,"at_unix_ms":NOON,
            "heard":format!("my kite is called {MARK}"),"said":"A fine name."}),
    )["id"]
        .clone();
    let kept = ask(
        &socket,
        &json!({"op":"remember","person":ORLA,"at_unix_ms":NOON + 1000,
            "text":format!("Orla's kite is called {MARK}"),"source_ids":[exchange]}),
    )["id"]
        .clone();
    let room_exchange = ask(
        &socket,
        &json!({"op":"append","at_unix_ms":NOON + 2000,"speaker":ORLA,
            "heard":format!("the kite {MARK} is in the hall"),"said":"I will remember."}),
    )["id"]
        .clone();
    let room_kept = ask(
        &socket,
        &json!({"op":"remember","at_unix_ms":NOON + 3000,"speaker":ORLA,
            "text":format!("The kite {MARK} lives in the hall"),"source_ids":[room_exchange]}),
    )["id"]
        .clone();
    let ids = json!({"exchange":exchange,"kept":kept,"room_kept":room_kept});
    let answer = ask(&socket, &forget(&ids));
    assert_ne!(answer["removed"], 0, "{answer}");
    let left = pages(&store_dir);
    stopper.stop();
    serving.join().unwrap().unwrap();
    assert!(
        left.iter().all(|(_, text)| !text.contains(MARK)),
        "{name}: {left:?}"
    );
    assert!(
        !one
            || left
                .iter()
                .any(|(file, text)| file == "days/2026-10-10.md"
                    && text.contains("watered the garden")),
        "{name}: {left:?}"
    );
    assert!(
        left.iter()
            .any(|(file, text)| *file == format!("people/{ORLA}.md")
                && text.contains("likes the garden")),
        "{name}: {left:?}"
    );
}

#[test]
fn a_forget_by_id_leaves_no_page_with_it() {
    forgets_from_the_pages(
        "i",
        |ids| json!({"op":"forget","person":ORLA,"id":ids["kept"]}),
        true,
    );
}

#[test]
fn a_selective_forget_leaves_no_page_with_it() {
    forgets_from_the_pages(
        "s",
        |ids| json!({"op":"forget","person":ORLA,"id":ids["kept"],"selective":true}),
        true,
    );
}

#[test]
fn a_forget_of_an_exchange_leaves_no_page_with_it() {
    forgets_from_the_pages(
        "e",
        |ids| json!({"op":"forget","person":ORLA,"id":ids["exchange"]}),
        true,
    );
}

#[test]
fn a_forget_of_the_rooms_kept_thing_leaves_no_page_with_it() {
    forgets_from_the_pages(
        "r",
        |ids| json!({"op":"forget","id":ids["room_kept"]}),
        true,
    );
}

#[test]
fn a_forget_of_the_last_thing_leaves_no_page_with_it() {
    forgets_from_the_pages("l", |_| json!({"op":"forget_last","person":ORLA}), true);
}

#[test]
fn a_forget_of_a_persons_words_leaves_no_page_with_them() {
    forgets_from_the_pages(
        "w",
        |_| json!({"op":"exchanges_forget","person":ORLA,"about":[[MARK.to_lowercase()]]}),
        true,
    );
}

#[test]
fn a_forget_about_a_thing_leaves_no_page_with_it() {
    forgets_from_the_pages(
        "a",
        |_| json!({"op":"forget_about","about":[[MARK.to_lowercase()]],"speaker":ORLA}),
        true,
    );
}

#[test]
fn a_forget_of_what_a_person_was_seen_saying_leaves_no_page_with_it() {
    forgets_from_the_pages("d", |_| json!({"op":"forget_said","speaker":ORLA}), true);
}

#[test]
fn the_rooms_forget_of_everything_leaves_no_persons_page_with_it() {
    forgets_from_the_pages("o", |_| json!({"op":"forget_all"}), false);
}
