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

/// The server on `scratch`'s store with `pages`, at noon on; its socket, and what stops it.
fn serve(scratch: &Scratch, pages_now: Pages) -> (PathBuf, impl FnOnce()) {
    let store_dir = scratch.0.join("store");
    let local = || LocalTime::Offset(0);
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
    let stop = move || {
        stopper.stop();
        serving.join().unwrap().unwrap();
    };
    (socket, stop)
}

/// Orla's thing (an exchange and what was kept of it) and the room's (a line she was seen saying and what
/// was kept of it), said at noon, noted on today's page and on Orla's; other things noted that day (one on
/// Bram's page sharing a word with it) and three days before. `forget` (from the ids) forgets one way; then
/// no page holds the word and every other note stays, the day's pages too when `one` thing was forgotten
/// (the room's forget everything takes every day's page, after its answer).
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
    // The same day, nothing of it: stays.
    pages_now.note(NOON + 60_000, "watered the roses").unwrap();
    pages_now
        .note_about(ORLA, NOON, "drinks green tea")
        .unwrap();
    pages_now.note_about(BRAM, NOON, "fixed his bike").unwrap();
    // Shares a word with Orla's thing ("called"), on another person's page: stays.
    pages_now
        .note_about(BRAM, NOON, "his boat is called Quintaflux")
        .unwrap();
    let (socket, stop) = serve(&scratch, pages_now);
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
    stop();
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
    for (file, note) in [
        ("days/2026-10-13.md".to_owned(), "watered the roses"),
        (format!("people/{ORLA}.md"), "likes the garden"),
        (format!("people/{ORLA}.md"), "drinks green tea"),
        (format!("people/{BRAM}.md"), "fixed his bike"),
        (format!("people/{BRAM}.md"), "his boat is called Quintaflux"),
    ] {
        // The room's forget everything takes every day's page, after its answer.
        let checked = one || file.starts_with("people/");
        assert!(
            !checked
                || left
                    .iter()
                    .any(|(at, text)| *at == file && text.contains(note)),
            "{name}: {note}: {left:?}"
        );
    }
}

/// A kept thing with no distinctive word ("OK.") can't be told by its words (#8031): its day's page loses the
/// lines of its time, never another time's (the page is everybody's), and its person's page that day's notes;
/// another person's page and other days stay.
#[test]
fn a_forgotten_thing_without_a_distinctive_word_takes_the_lines_of_its_time() {
    let scratch = Scratch::new("x");
    let store_dir = scratch.0.join("store");
    let pages_now = Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    pages_now.note(BEFORE, "watered the garden").unwrap();
    pages_now.note(NOON, "Orla said it was fine").unwrap();
    pages_now
        .note(NOON + 3 * 3_600_000, "Bram fixed his bike")
        .unwrap();
    pages_now
        .note_about(ORLA, BEFORE, "likes the garden")
        .unwrap();
    pages_now
        .note_about(ORLA, NOON, "said it was fine")
        .unwrap();
    // The next day's note: a record with no word reaches the days its window touches only.
    pages_now
        .note_about(ORLA, NOON + 86_400_000, "drinks coffee")
        .unwrap();
    pages_now.note_about(BRAM, NOON, "fixed his bike").unwrap();
    let (socket, stop) = serve(&scratch, pages_now);
    let kept = ask(
        &socket,
        &json!({"op":"remember","person":ORLA,"at_unix_ms":NOON,"text":"OK."}),
    )["id"]
        .clone();
    let answer = ask(&socket, &json!({"op":"forget","person":ORLA,"id":kept}));
    assert_eq!(answer["removed"], 1, "{answer}");
    let left = pages(&store_dir);
    stop();
    let files: Vec<&str> = left.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        [
            "days/2026-10-10.md".to_owned(),
            "days/2026-10-13.md".to_owned(),
            format!("people/{ORLA}.md"),
            format!("people/{BRAM}.md"),
        ],
        "{left:?}"
    );
    assert_eq!(left[1].1, "# 2026-10-13\n\n- 15:00 Bram fixed his bike\n");
    assert!(
        !left[2].1.contains("said it was fine")
            && left[2].1.contains("likes the garden")
            && left[2].1.contains("drinks coffee"),
        "{left:?}"
    );
    assert!(left[3].1.contains("fixed his bike"), "{left:?}");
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

/// Pages noted on three days and on Orla's page, all with the word; the middle day's page then ends in half a
/// letter, as a power cut leaves it. Its pages dir, and the pages.
fn with_a_damaged_page(scratch: &Scratch) -> (PathBuf, Pages) {
    let store_dir = scratch.0.join("store");
    let pages_now = Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    for at in [NOON - 86_400_000, NOON, NOON + 86_400_000] {
        pages_now
            .note(at, &format!("Orla named her kite {MARK}"))
            .unwrap();
        pages_now.note(at, "watered the roses").unwrap();
    }
    pages_now
        .note_about(ORLA, NOON, &format!("her kite is {MARK}"))
        .unwrap();
    pages_now
        .note_about(ORLA, NOON, "drinks green tea")
        .unwrap();
    let dir = store_dir.join(pai_memory::pages::DIR);
    let damaged = dir.join("days/2026-10-13.md");
    let mut bytes = fs::read(&damaged).unwrap();
    bytes.push(0xc3);
    fs::write(&damaged, bytes).unwrap();
    (store_dir, pages_now)
}

/// No page with the word is left, the damaged one is gone, and every good page kept what it had besides.
fn none_left_after_the_damaged_page(store_dir: &Path, name: &str) {
    let left = pages(store_dir);
    let files: Vec<&str> = left.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        [
            "days/2026-10-12.md".to_owned(),
            "days/2026-10-14.md".to_owned(),
            format!("people/{ORLA}.md"),
        ],
        "{name}: {left:?}"
    );
    assert!(
        left.iter().all(|(_, text)| !text.contains(MARK)),
        "{name}: {left:?}"
    );
    assert!(
        left[..2]
            .iter()
            .all(|(_, text)| text.contains("watered the roses"))
            && left[2].1.contains("drinks green tea"),
        "{name}: {left:?}"
    );
}

/// A page that isn't text can't be shown not to hold the forgotten thing: it goes, and the scrub goes on to
/// every later day's page and person's page.
#[test]
fn a_forget_of_records_goes_on_past_a_page_that_is_not_text() {
    let scratch = Scratch::new("dr");
    let (store_dir, pages_now) = with_a_damaged_page(&scratch);
    let gone = pai_memory::pages::Gone {
        person: ORLA.to_owned(),
        at_unix_ms: NOON - 86_400_000,
        words: vec![MARK.to_lowercase()],
        near: Vec::new(),
        numbers: Vec::new(),
    };
    pages_now.forget_records(Some(&[gone])).unwrap();
    none_left_after_the_damaged_page(&store_dir, "records");
}

#[test]
fn a_forget_about_a_thing_goes_on_past_a_page_that_is_not_text() {
    let scratch = Scratch::new("da");
    let (store_dir, pages_now) = with_a_damaged_page(&scratch);
    pages_now
        .forget_about(&[vec![MARK.to_lowercase()]])
        .unwrap();
    none_left_after_the_damaged_page(&store_dir, "about");
}

/// Every heard line begins with the lamp's call ("Hey Lamp, ..."): a forgotten exchange's words are what
/// was said past it. Its "hey" and "lamp" once took every page line with either word, that day and every
/// later one; now only the coat's line goes. An exchange that was only the call carries no word or number,
/// and takes nothing: not even the lines of its time (#8031's rule for a record with no word).
#[test]
fn a_forgotten_exchange_takes_no_page_line_by_the_lamps_call() {
    const NEXT: u64 = NOON + 86_400_000;
    let scratch = Scratch::new("c");
    let store_dir = scratch.0.join("store");
    let pages_now = Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    pages_now.note(NOON, "Orla's coat is blue").unwrap();
    pages_now.note(NOON, "Likes the desk lamp dim").unwrap();
    pages_now
        .note(NOON, "Bram said hey to the neighbours")
        .unwrap();
    pages_now
        .note(NEXT, "Moved the lamp by the window")
        .unwrap();
    pages_now.note(NEXT, "Hey, the kettle is fixed").unwrap();
    pages_now
        .note_about(ORLA, NOON, "likes the desk lamp dim")
        .unwrap();
    pages_now
        .note_about(ORLA, NOON, "her coat is blue")
        .unwrap();
    let (socket, stop) = serve(&scratch, pages_now);
    let append = |heard: &str, said: &str, at: u64| {
        ask(
            &socket,
            &json!({"op":"append","person":ORLA,"at_unix_ms":at,"heard":heard,"said":said}),
        )["id"]
            .clone()
    };
    let coat = append("Hey Lamp, my coat is blue.", "Okay.", NOON);
    let call = append("Hey Lamp.", "Hi!", NOON + 1000);
    for id in [coat, call] {
        let answer = ask(&socket, &json!({"op":"forget","person":ORLA,"id":id}));
        assert_eq!(answer["removed"], 1, "{answer}");
    }
    let left = pages(&store_dir);
    stop();
    let page = |file: &str| {
        left.iter()
            .find(|(at, _)| at == file)
            .map_or("", |(_, text)| text.as_str())
    };
    let today = page("days/2026-10-13.md");
    let next = page("days/2026-10-14.md");
    let orla = page(&format!("people/{ORLA}.md"));
    assert!(
        !today.contains("coat") && !orla.contains("coat"),
        "{left:?}"
    );
    for (text, line) in [
        (today, "Likes the desk lamp dim"),
        (today, "Bram said hey to the neighbours"),
        (next, "Moved the lamp by the window"),
        (next, "Hey, the kettle is fixed"),
        (orla, "likes the desk lamp dim"),
    ] {
        assert!(text.contains(line), "{line}: {left:?}");
    }
}

/// Orla's exchange `heard` / `said` at `at` forgotten by id, after `day` notes (when, line) and notes on her
/// page (when, line); the pages left.
fn forgets_one_exchange(
    name: &str,
    at: u64,
    day: &[(u64, &str)],
    orla: &[(u64, &str)],
    heard: &str,
    said: &str,
) -> Vec<(String, String)> {
    let scratch = Scratch::new(name);
    let store_dir = scratch.0.join("store");
    let pages_now = Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    for (at, line) in day {
        pages_now.note(*at, line).unwrap();
    }
    for (at, line) in orla {
        pages_now.note_about(ORLA, *at, line).unwrap();
    }
    let (socket, stop) = serve(&scratch, pages_now);
    let id = ask(
        &socket,
        &json!({"op":"append","person":ORLA,"at_unix_ms":at,"heard":heard,"said":said}),
    )["id"]
        .clone();
    let answer = ask(&socket, &json!({"op":"forget","person":ORLA,"id":id}));
    assert_eq!(answer["removed"], 1, "{answer}");
    let left = pages(&store_dir);
    stop();
    left
}

/// Past the call, "I like it." has only an opener of the observation writer ("like"): never a word of its
/// own, or every "Likes ..." line would go. It has no distinctive word, so #8031's rule takes the day's page
/// lines of its time (here the page's only line, and the page with it) and Orla's notes of that day; her
/// other lines and the next day's page stay.
#[test]
fn a_forgotten_exchange_of_only_an_opener_takes_its_times_lines_not_every_likes_line() {
    const NEXT: u64 = NOON + 86_400_000;
    let left = forgets_one_exchange(
        "o1",
        NOON,
        &[
            (NOON, "Orla liked the song"),
            (NEXT, "Likes tea in the morning"),
        ],
        &[(BEFORE, "Likes jazz"), (NOON, "liked the song")],
        "Hey Lamp, I like it.",
        "Ok.",
    );
    let files: Vec<&str> = left.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        ["days/2026-10-14.md".to_owned(), format!("people/{ORLA}.md")],
        "{left:?}"
    );
    assert!(left[0].1.contains("Likes tea in the morning"), "{left:?}");
    assert!(
        left[1].1.contains("Likes jazz") && !left[1].1.contains("liked the song"),
        "{left:?}"
    );
}

/// 10:00 on the forgotten exchange's day, and the minutes around it.
const TEN: u64 = NOON - 2 * 3_600_000;
const MINUTE: u64 = 60_000;

/// The pages after Orla's `heard` / `said` at 10:00 is forgotten, with lines on its day at 09:00, 09:49,
/// 09:50, 10:00, `ten_oh_one`, 10:04 to 10:05 (twice), 10:06, `ten_oh_seven` and Bram's at 15:00, and one the
/// next day; each page's file name and text.
fn forgets_at_ten(
    name: &str,
    heard: &str,
    said: &str,
    ten_oh_one: &str,
    ten_oh_seven: &str,
) -> Vec<(String, String)> {
    forgets_one_exchange(
        name,
        TEN,
        &[
            (TEN - 60 * MINUTE, "Watered the roses"),
            (TEN - 11 * MINUTE, "Opened the window"),
            (TEN - 10 * MINUTE, "Orla came in"),
            (TEN, "Orla said no"),
            (TEN + MINUTE, ten_oh_one),
            (TEN + 4 * MINUTE, "Orla sat down"),
            (TEN + 5 * MINUTE, "Orla sat down"),
            (TEN + 6 * MINUTE, "The kettle boiled"),
            (TEN + 7 * MINUTE, ten_oh_seven),
            (TEN + 5 * 60 * MINUTE, "Bram fixed his bike"),
            (TEN + 24 * 60 * MINUTE, "Locker 42 was opened"),
        ],
        &[],
        heard,
        said,
    )
}

/// No distinctive word or number past the call ("no" is common, "OK" short), but more than the call: the
/// day's page loses the lines from ten minutes before to five after (#8031: the time a page may have noted
/// it in), and keeps the rest of the day, which holds other people's notes too, and the next day.
#[test]
fn a_forgotten_exchange_with_no_distinctive_word_takes_the_lines_of_its_time() {
    let left = forgets_at_ten(
        "w1",
        "Hey Lamp, no.",
        "OK.",
        "Orla nodded",
        "The cat came in",
    );
    let files: Vec<&str> = left.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        ["days/2026-10-13.md", "days/2026-10-14.md"],
        "{left:?}"
    );
    assert_eq!(
        left[0].1,
        "# 2026-10-13\n\n- 09:00 Watered the roses\n- 09:49 Opened the window\n- 10:06 The kettle \
         boiled\n- 10:07 The cat came in\n- 15:00 Bram fixed his bike\n"
    );
}

/// "Hey Lamp, 42." / "OK.": a number of one or two digits the person said takes every line that holds it on
/// the days of its time, at 10:01 and at 10:07 (a note written after the time of a wordless record); the
/// next day's "Locker 42" is another day and stays, as do the other lines of its time, and "10" of a line's
/// time is no number of it.
#[test]
fn a_forgotten_short_number_takes_its_days_lines_with_it() {
    let left = forgets_at_ten(
        "w2",
        "Hey Lamp, 42.",
        "OK.",
        "Locker code is 42",
        "Locker 42 is stuck",
    );
    let files: Vec<&str> = left.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        ["days/2026-10-13.md", "days/2026-10-14.md"],
        "{left:?}"
    );
    assert!(!left[0].1.contains("42"), "{left:?}");
    assert!(left[1].1.contains("Locker 42 was opened"), "{left:?}");
    for line in [
        "- 10:00 Orla said no",
        "- 10:06 The kettle boiled",
        "- 15:00 Bram",
    ] {
        assert!(left[0].1.contains(line), "{line}: {left:?}");
    }
}

/// Only the call is heard, and the lamp's reply has the number ("Hey Lamp." / "OK, 42."): the reply gives no
/// number, but the exchange is more than the call, so as a record with no word the lines of its time go
/// (the 10:01 "Locker code is 42" with them), and the 10:07 line and the next day stay.
#[test]
fn a_forgotten_call_with_a_number_in_the_reply_takes_the_lines_of_its_time() {
    let left = forgets_at_ten(
        "w3",
        "Hey Lamp.",
        "OK, 42.",
        "Locker code is 42",
        "Locker 42 is stuck",
    );
    let files: Vec<&str> = left.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        ["days/2026-10-13.md", "days/2026-10-14.md"],
        "{left:?}"
    );
    assert!(
        !left[0].1.contains("Locker code is 42") && !left[0].1.contains("Orla said no"),
        "{left:?}"
    );
    assert!(left[0].1.contains("- 10:07 Locker 42 is stuck"), "{left:?}");
    assert!(left[1].1.contains("Locker 42 was opened"), "{left:?}");
}

/// What a forgotten exchange shares with a line only by chance stays: a short number on a later day ("set 7
/// alarms" and "bus 7", "21 degrees" and "turned 21"; a person's note two days on), a person's note's date
/// ("2026"), and a day's line's "N times" ("time").
#[test]
fn a_forgotten_exchange_keeps_the_lines_it_shares_only_a_number_date_or_time_with() {
    const NEXT: u64 = NOON + 86_400_000;
    for (name, heard, said, day, orla, stays) in [
        (
            "p1",
            "Hey Lamp, set 7 alarms.",
            "Done.",
            (NEXT, "Took bus 7 home"),
            (NEXT + 86_400_000, "rode bus 7"),
            ["Took bus 7 home", "rode bus 7"],
        ),
        (
            "p2",
            "Hey Lamp, make it 21 degrees.",
            "OK.",
            (NEXT, "Orla turned 21"),
            (NEXT + 86_400_000, "turned 21"),
            ["Orla turned 21", "turned 21"],
        ),
        (
            "p3",
            "Hey Lamp, what year is it?",
            "It's 2026.",
            (NOON + 30 * MINUTE, "Watered the roses"),
            (NEXT, "drinks green tea"),
            ["Watered the roses", "drinks green tea"],
        ),
    ] {
        let left = forgets_one_exchange(name, NOON, &[day], &[orla], heard, said);
        for line in stays {
            assert!(
                left.iter().any(|(_, text)| text.contains(line)),
                "{name}: {line}: {left:?}"
            );
        }
    }
    let left = forgets_one_exchange(
        "p4",
        NOON,
        &[
            (NOON + 4 * MINUTE, "Orla sat down"),
            (NOON + 5 * MINUTE, "Orla sat down"),
        ],
        &[],
        "Hey Lamp, what time is it?",
        "Noon.",
    );
    assert!(
        left.iter()
            .any(|(_, text)| text.contains("- 12:04 to 12:05, 2 times: Orla sat down")),
        "{left:?}"
    );
}

/// What the person said past the call reaches every later day; what only the lamp's reply has, the time of
/// the exchange alone. "Lamp ơi, bật đèn" / "Dạ, em bật đèn rồi nhé.": "bật" and "đèn" are heard, so Bram's
/// "bật đèn" three days on goes; "rồi" is only the reply's, so "Bram về nhà rồi" that afternoon stays.
#[test]
fn a_forgotten_replys_own_words_take_only_lines_of_its_time() {
    const DAY: u64 = 86_400_000;
    let left = forgets_one_exchange(
        "pe",
        TEN,
        &[
            (TEN + 2 * MINUTE, "Orla said rồi"),
            (TEN + 5 * 60 * MINUTE, "Bram về nhà rồi"),
            (TEN + 3 * DAY, "Bram bật đèn phòng khách"),
            (TEN + 3 * DAY + MINUTE, "Bram về rồi"),
        ],
        &[(TEN + 3 * DAY, "về nhà rồi")],
        "Lamp ơi, bật đèn",
        "Dạ, em bật đèn rồi nhé.",
    );
    assert_eq!(
        left,
        [
            (
                "days/2026-10-13.md".to_owned(),
                "# 2026-10-13\n\n- 15:00 Bram về nhà rồi\n".to_owned()
            ),
            (
                "days/2026-10-16.md".to_owned(),
                "# 2026-10-16\n\n- 10:01 Bram về rồi\n".to_owned()
            ),
            (format!("people/{ORLA}.md"), left[2].1.clone()),
        ],
        "{left:?}"
    );
    assert!(left[2].1.contains("về nhà rồi"), "{left:?}");
}

/// "Hey Lamp, set a timer for 100 seconds." / "OK, off it goes.": "set", "timer", "second" and 100 (three
/// digits, a word) are heard and reach every later day; "off" and "goes" are only the reply's, and a later
/// day's line with them stays.
#[test]
fn a_forgotten_timer_takes_its_heard_words_every_day_and_the_replys_only_at_its_time() {
    const DAY: u64 = 86_400_000;
    let left = forgets_one_exchange(
        "pd",
        TEN,
        &[
            (TEN + 3 * DAY, "Bram set the table"),
            (TEN + 3 * DAY + MINUTE, "The timer rang"),
            (TEN + 3 * DAY + 2 * MINUTE, "Room 100 is cold"),
            (TEN + 3 * DAY + 3 * MINUTE, "Bram turned off the fan"),
            (TEN + 3 * DAY + 4 * MINUTE, "The bus goes at noon"),
        ],
        &[],
        "Hey Lamp, set a timer for 100 seconds.",
        "OK, off it goes.",
    );
    assert_eq!(
        left,
        [(
            "days/2026-10-16.md".to_owned(),
            "# 2026-10-16\n\n- 10:03 Bram turned off the fan\n- 10:04 The bus goes at noon\n"
                .to_owned()
        )],
        "{left:?}"
    );
}

/// A kept thing's own text is the person's content, not the lamp's reply: its words reach every later day.
/// Forgetting "The camping stove is in the blue trunk" takes Bram's "opened the blue trunk" three days on.
#[test]
fn a_forgotten_kept_things_words_take_a_later_days_line_naming_it() {
    const DAY: u64 = 86_400_000;
    let scratch = Scratch::new("kt");
    let store_dir = scratch.0.join("store");
    let pages_now = Pages::open(&store_dir, LocalTime::Offset(0), 30).unwrap();
    pages_now
        .note(TEN + 3 * DAY, "Bram opened the blue trunk")
        .unwrap();
    pages_now
        .note(TEN + 3 * DAY + MINUTE, "Bram fixed his bike")
        .unwrap();
    let (socket, stop) = serve(&scratch, pages_now);
    let kept = ask(
        &socket,
        &json!({"op":"remember","person":ORLA,"at_unix_ms":TEN,"text":"The camping stove is in the blue trunk"}),
    )["id"]
        .clone();
    let answer = ask(&socket, &json!({"op":"forget","person":ORLA,"id":kept}));
    assert_eq!(answer["removed"], 1, "{answer}");
    let left = pages(&store_dir);
    stop();
    assert_eq!(
        left,
        [(
            "days/2026-10-16.md".to_owned(),
            "# 2026-10-16\n\n- 10:01 Bram fixed his bike\n".to_owned()
        )],
        "{left:?}"
    );
}

/// A reply's own words don't stop the wordless window: with no word or number of the person's past the
/// call, the lines of its time go whatever the lamp said, the 10:01 "Orla nodded" among them. The second case
/// is a Vietnamese fixture on purpose ("Lamp, no." / "Yes."; "không" is a common word).
#[test]
fn a_forgotten_exchange_with_only_reply_words_takes_the_lines_of_its_time() {
    for (name, heard, said) in [
        ("r1", "Hey Lamp, no.", "Okay."),
        ("r2", "Lamp ơi, không.", "Dạ vâng."),
        ("r3", "Hey Lamp, I like it.", "Great!"),
    ] {
        let left = forgets_at_ten(name, heard, said, "Orla nodded", "The cat came in");
        assert_eq!(
            left[0].1,
            "# 2026-10-13\n\n- 09:00 Watered the roses\n- 09:49 Opened the window\n- 10:06 The kettle \
             boiled\n- 10:07 The cat came in\n- 15:00 Bram fixed his bike\n",
            "{name}: {left:?}"
        );
    }
}

/// A number of three digits or more in the lamp's reply is content: "Orla said the gate code is 4417."
/// takes every later line with 4417, that afternoon and three days on. "gate" and "code" are only the
/// reply's, so a line with them and no 4417 would stay.
#[test]
fn a_forgotten_replys_long_number_takes_every_later_line_with_it() {
    const DAY: u64 = 86_400_000;
    let left = forgets_one_exchange(
        "gc",
        TEN,
        &[
            (TEN + 4 * 60 * MINUTE, "Gate code 4417"),
            (TEN + 3 * DAY, "Gate code is 4417 now"),
            (TEN + 3 * DAY + MINUTE, "Bram fixed his bike"),
        ],
        &[],
        "Hey Lamp, what did Orla tell you?",
        "Orla said the gate code is 4417.",
    );
    assert_eq!(
        left,
        [(
            "days/2026-10-16.md".to_owned(),
            "# 2026-10-16\n\n- 10:01 Bram fixed his bike\n".to_owned()
        )],
        "{left:?}"
    );
}

/// Only the call is heard and the reply holds a long number ("Hey Lamp." / "OK, 4417."): the number is a
/// word, so the afternoon's "code 4417" goes, not only the lines of its time.
#[test]
fn a_forgotten_call_with_a_long_number_in_the_reply_takes_its_later_line() {
    let left = forgets_one_exchange(
        "gw",
        TEN,
        &[
            (TEN + 4 * 60 * MINUTE, "code 4417"),
            (TEN + 4 * 60 * MINUTE + MINUTE, "Bram fixed his bike"),
        ],
        &[],
        "Hey Lamp.",
        "OK, 4417.",
    );
    assert_eq!(
        left,
        [(
            "days/2026-10-13.md".to_owned(),
            "# 2026-10-13\n\n- 14:01 Bram fixed his bike\n".to_owned()
        )],
        "{left:?}"
    );
}

/// A reply's number that is part of a formatted one, or a year, is no word of the person's: forgetting
/// "Lamp ơi, vé xe buýt bao nhiêu?" / "Dạ, 30.000 đồng ạ." (a Vietnamese fixture: "how much is the bus
/// ticket?" / "30,000 dong.") keeps Bram's "50.000 đồng" and Orla's "1,000" three days on, and "On March 3,
/// 2027." keeps every later "2027".
#[test]
fn a_forgotten_replys_formatted_number_or_year_keeps_later_lines() {
    const DAY: u64 = 86_400_000;
    for (name, heard, said, day, orla) in [
        (
            "fn",
            "Lamp ơi, vé xe buýt bao nhiêu?",
            "Dạ, 30.000 đồng ạ.",
            "Bram mua vé 50.000 đồng",
            "paid 1,000 for the rent",
        ),
        (
            "yr",
            "Hey Lamp, when is my dentist?",
            "On March 3, 2027.",
            "Bram's passport expires in 2027",
            "marathon in 2027",
        ),
    ] {
        let left = forgets_one_exchange(
            name,
            TEN,
            &[(TEN + 3 * DAY, day)],
            &[(TEN + 3 * DAY, orla)],
            heard,
            said,
        );
        for line in [day, orla] {
            assert!(
                left.iter().any(|(_, text)| text.contains(line)),
                "{name}: {line}: {left:?}"
            );
        }
    }
}
