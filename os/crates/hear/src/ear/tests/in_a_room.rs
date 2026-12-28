//! A room as it was on 28 December, in real time: somebody has talked for a while, somebody calls the lamp in the middle of it, and the
//! first one talks on. The ear is the real one. Speech to text is played, and takes as long as the real one did: what is given to a
//! live reader at once it reads hardly faster than it was spoken. With readers that answer at once these tests say nothing, and the
//! others here have such ones.
use super::called_beside::{CALLER, RADIO, WithRadio};
use super::*;

/// Somebody talks, and neither reader makes a word of it: 13 of 24 Vietnamese lines were so to the English one (hear-m2, 28 Dec).
pub const UNREAD: u8 = 21;

/// A word that a reader writes "sev" at first and "seven" once it has heard a little more.
pub const SEVEN: u8 = 23;

/// 30 s of sound given at once were read after 24 s (hear-m2 on #13038, 28 Dec).
const LIVE_IN_A_SECOND: f64 = 30.0 / 24.0;

/// Waits until the live reader is through with `bytes` more, and says when that is.
pub async fn reads_live(read_by: tokio::time::Instant, bytes: usize) -> tokio::time::Instant {
    let long = Duration::from_secs_f64(bytes as f64 / 32_000.0 / LIVE_IN_A_SECOND);
    let read_by = read_by.max(tokio::time::Instant::now()) + long;
    tokio::time::sleep_until(read_by).await;
    read_by
}

/// A whole recording is there after 0.7 s, one of 12 s after 0.91 (`docs/pai-hear.md`; hear-m2, 28 Dec).
pub async fn reads_whole(bytes: usize) {
    let long = 0.7 + 0.0175 * bytes as f64 / 32_000.0;
    tokio::time::sleep(Duration::from_secs_f64(long)).await;
}

/// What a room was like for whoever called.
#[derive(Debug)]
struct Told {
    /// From the end of the call until the mind is first asked whose the words are, with somebody else's behind it.
    asked: Option<Duration>,
    /// Until the caller's words are a line of their own.
    parted: Option<Duration>,
    /// How many of the caller's six words are in it.
    words: usize,
}

/// Who speaks, and for how many ms, one after the other.
type Before = &'static [(u8, u64)];

/// Each stretch before the call, who speaks and for how long; then "Hey Lamp", 1 s that sounds as `called`, and what they want, 2 s;
/// then `after` talks on for `on`.
fn called_in_a_room(name: &str, before: Before, called: u8, after: u8, on: Duration) -> Told {
    let mut with = WithRadio::with_readers(name, true);
    // The clock of the room is the real one here.
    with.room.clock = Some(monotonic_us());
    for (voice, ms) in before {
        live(&mut with, *voice, *ms, |_, _| false);
    }
    live(&mut with, called, 1_000, |_, _| false);
    let said_us = with.room.clock.unwrap() - 500_000;
    with.name_told(said_us, true);
    let over = Instant::now() + Duration::from_secs(2);
    let mut told = Told {
        asked: None,
        parted: None,
        words: 0,
    };
    // The mind answers from the name on, also what it is asked while they still speak.
    let mut hears = |with: &mut WithRadio, line: &HearingLine| {
        let words = line.words.as_deref().unwrap_or_default();
        let since = Instant::now().saturating_duration_since(over);
        if line.since_name && words.contains("call") {
            if words.ends_with("news") {
                told.asked.get_or_insert(since);
            }
            with.reads(line);
        }
        if line.r#final && words.contains("call") && !words.contains("news") {
            told.parted = Some(since);
            told.words = words.split(' ').filter(|word| *word == "call").count();
        }
        told.parted.is_some()
    };
    live(&mut with, CALLER, 2_000, &mut hears);
    live(&mut with, after, on.as_millis() as u64, &mut hears);
    told
}

/// `voice` speaks for `ms`, no faster than it is spoken. Every line meanwhile goes to `each`, which ends it by saying so.
fn live(
    with: &mut WithRadio,
    voice: u8,
    ms: u64,
    mut each: impl FnMut(&mut WithRadio, &HearingLine) -> bool,
) {
    with.room.voice = voice;
    let began = Instant::now();
    for block in 0..ms / 20 {
        with.room.hears(20, true);
        while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            line.check().unwrap();
            if each(with, &line) {
                return;
            }
        }
        thread::sleep(
            (began + Duration::from_millis(20 * (block + 1)))
                .saturating_duration_since(Instant::now()),
        );
    }
}

/// Printed, for a look at all of it: `cargo test -p pai-hear --lib in_a_room -- --ignored --nocapture`. On 28 December: with all that
/// was said before given to the live reader, 3.5 s after 2 s of talk, 6.6 after 5, 16.6 after 15, and never after 30; with it read as one
/// recording 1.3 to 2.4 s, also where half of it can't be read, or the name can't. Where none of the talk before the call can be read it
/// was never asked, either way, as long as the ear knew by words alone that somebody had spoken before the name; by the sound 1.8 s.
#[test]
#[ignore = "a minute long, and it judges nothing"]
fn how_long_until_somebody_among_others_is_known() {
    // How long somebody had talked, and whether the readers wrote it; and whether they wrote the name.
    let rooms: [(&str, Before, u8); 8] = [
        ("room-2", &[(RADIO, 2_000)], CALLER),
        ("room-5", &[(RADIO, 5_000)], CALLER),
        ("room-15", &[(RADIO, 15_000)], CALLER),
        ("room-30", &[(RADIO, 30_000)], CALLER),
        (
            "room-half-unread",
            &[(RADIO, 5_000), (UNREAD, 25_000)],
            CALLER,
        ),
        (
            "room-name-unread",
            &[(RADIO, 5_000), (UNREAD, 25_000)],
            UNREAD,
        ),
        ("room-all-unread", &[(UNREAD, 30_000)], CALLER),
        // And whoever talks on can't be read either.
        ("room-unread-on", &[(UNREAD, 30_000)], CALLER),
    ];
    let rooms = rooms.map(|(name, before, called)| {
        let on = Duration::from_secs(40);
        let after = if name.ends_with("-on") { UNREAD } else { RADIO };
        thread::spawn(move || (name, called_in_a_room(name, before, called, after, on)))
    });
    for room in rooms {
        let (name, told) = room.join().unwrap();
        let s = |one: Option<Duration>| {
            one.map_or("never".to_owned(), |one| {
                format!("{:.1} s", one.as_secs_f64())
            })
        };
        println!(
            "ROOM {name}: asked {}, parted {}, {} words",
            s(told.asked),
            s(told.parted),
            told.words
        );
    }
}

/// Hearing's bar (#13038, 28 Dec, 17:54): that others follow a call is asked about within 5 s. With the live reader given all that was said
/// before, it took 7 s after 5 s of talk and 17 after 15. So it is where no reader can write a word of what was said before.
#[test]
fn a_call_among_others_is_asked_about_in_time() {
    let rooms: [(&str, Before); 2] = [("read", &[(RADIO, 5_000)]), ("unread", &[(UNREAD, 5_000)])];
    let rooms = rooms.map(|(name, before)| {
        thread::spawn(move || called_in_a_room(name, before, CALLER, RADIO, Duration::from_secs(8)))
    });
    for room in rooms {
        let told = room.join().unwrap();
        let in_time = |one: Option<Duration>| one.is_some_and(|one| one < Duration::from_secs(5));
        assert!(in_time(told.asked) && in_time(told.parted), "{told:?}");
    }
}

/// Nobody around the caller can be read, neither before the call nor behind it. That they have finished is known by their own words, and
/// that somebody goes on by the reader, which is through with the sound behind them and found no word in it. Until 28 December that
/// call stood open for as long as they talked. Nothing of theirs is lost, though the mind takes them for finished after each word.
#[test]
fn a_call_ends_also_among_people_nobody_can_read() {
    let told = called_in_a_room(
        "unread-on",
        &[(UNREAD, 5_000)],
        CALLER,
        UNREAD,
        Duration::from_secs(15),
    );
    assert!(
        told.parted.is_some_and(|one| one < Duration::from_secs(8)),
        "{told:?}"
    );
    assert_eq!(told.words, 6, "{told:?}");
}

/// The caller's last word is written anew where it stands, after the mind has said that they have finished. It is asked about anew, and
/// the line has the word as it was written last.
#[test]
fn a_last_word_that_is_written_anew_is_the_lines() {
    let mut with = WithRadio::with_readers("sev", true);
    with.room.clock = Some(monotonic_us());
    live(&mut with, UNREAD, 3_000, |_, _| false);
    live(&mut with, CALLER, 1_000, |_, _| false);
    let said_us = with.room.clock.unwrap() - 500_000;
    with.name_told(said_us, true);
    let mut last = None;
    let mut hears = |with: &mut WithRadio, line: &HearingLine| {
        let words = line.words.clone().unwrap_or_default();
        if line.since_name && words.contains("call") {
            with.says(
                line,
                Finished::Yes,
                Some((0, words.split(' ').count() as u16)),
            );
        }
        if line.r#final && words.contains("call") {
            last = Some(words);
        }
        last.is_some()
    };
    live(&mut with, CALLER, 1_000, &mut hears);
    live(&mut with, SEVEN, 500, &mut hears);
    live(&mut with, UNREAD, 10_000, &mut hears);
    assert_eq!(last.as_deref(), Some("call call call call seven"));
}
