//! `--turns`: sentences said as people say them, with thoughts in the middle, noise and others talking (Quiet's list on
//! #12964, 26 Dec), and what `hearing/turn` and `hearing/line` made of each. The clips are `turn` in `clips.tsv`, whose
//! fourth column is `NAME;LINES;END`: how many lines it should be, and when its last word is over, in milliseconds.
use super::{Clip, Told, story::Lamp};
use serde_json::{Value, json};
use std::{
    io, thread,
    time::{Duration, Instant},
};

/// No line open for this long: nothing more comes.
const OVER: Duration = Duration::from_secs(3);
/// The longest a line may stay open once all is said.
const MOST: Duration = Duration::from_secs(30);
/// After the last word: a line that ends later has kept them waiting.
const IN_TIME: Duration = Duration::from_millis(2_500);
/// The stand-in that writes the words has its last one by then after it was said; else the clip counts for nothing.
const WRITTEN: Duration = Duration::from_millis(1_000);
/// The most changes shown of one clip.
const SHOWN: usize = 24;

/// What the scripted judge says at a pause: they are done where somebody who can't know what follows would think so.
pub fn judged(clips: &[Clip]) -> Vec<Value> {
    let said = clips.iter().filter(|clip| clip.kind == "turn");
    // Asked again, in the middle of a sentence that goes on.
    let again = json!({"first": "You said middle", "again": true, "first_ms": 200, "say": "wait"});
    let done = said.flat_map(|clip| clip.done.iter()).map(|done| {
        // By its last words: what a line lacks at its beginning is another fault.
        let from = done.rmatch_indices(' ').nth(2).map_or(0, |(at, _)| at + 1);
        json!({"first": "has just paused", "ends": format!("{}\"", &done[from..]), "again": true, "first_ms": 200, "say": "done"})
    });
    std::iter::once(again).chain(done).collect()
}

struct Turn {
    at: Duration,
    line: String,
    state: String,
}

/// Each change of a line's state since `from`.
fn turns(told: &Told, from: Instant) -> Vec<Turn> {
    let told = told.0.lock().unwrap();
    let of = told
        .iter()
        .filter(|(at, topic, _)| *at >= from && *topic == "hearing/turn");
    let mut all: Vec<Turn> = Vec::new();
    for (at, _, turn) in of {
        let text = |field: &str| turn[field].as_str().unwrap_or_default().to_owned();
        let (line, state) = (text("line"), text("state"));
        let last = all.iter().rev().find(|old| old.line == line);
        if last.is_none_or(|old| old.state != state) {
            all.push(Turn {
                at: *at - from,
                line,
                state,
            });
        }
    }
    all
}

fn open(turns: &[Turn]) -> bool {
    turns.iter().any(|one| {
        let ended = |other: &Turn| other.line == one.line && other.state == "ended";
        !turns.iter().any(ended)
    })
}

/// Plays them all, a line for each; how many went wrong.
pub fn play(lamp: &mut Lamp, clips: &[Clip], part: (usize, usize)) -> io::Result<usize> {
    let of = clips.iter().filter(|clip| clip.kind == "turn");
    let (mut wrong, mut count) = (0, 0);
    for clip in of.skip(part.0).step_by(part.1) {
        let mut note = clip.note.split(';');
        let name = note.next().unwrap_or_default();
        let mut number = || note.next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
        let (lines, end) = (number(), Duration::from_millis(number()));
        let from = Instant::now();
        lamp.say(clip)?;
        let said = Instant::now();
        let mut quiet = Instant::now();
        while quiet.elapsed() < OVER && said.elapsed() < MOST {
            thread::sleep(Duration::from_millis(50));
            if open(&turns(lamp.told, from)) {
                quiet = Instant::now();
            }
        }
        let turns = turns(lamp.told, from);
        let ends: Vec<&Turn> = turns.iter().filter(|one| one.state == "ended").collect();
        let heard: Vec<String> = lamp
            .told
            .over(from, "hearing/line")
            .iter()
            .filter_map(|(_, line)| line["words"].as_str())
            .filter(|words| !words.is_empty())
            .map(str::to_owned)
            .collect();
        let first_after = ends.iter().find(|one| one.at >= end);
        let late = first_after.map(|one| one.at - end);
        let all = heard.join(" ") == clip.words;
        let written = lamp.words.lock().unwrap().all_written;
        let written = written.map(|at| at - from);
        let counts = written.is_some_and(|at| at <= end + WRITTEN);
        let right = heard.len() as u64 == lines
            && all
            && !open(&turns)
            && late.is_some_and(|late| late <= IN_TIME);
        count += 1;
        wrong += usize::from(!right || !counts);
        println!(
            "{} {name}: {} lines with words of {lines}, {}, its last word at {:.1} s, written {}, and the end after it {}{}",
            match (counts, right) {
                (false, _) => "NOTHING",
                (true, true) => "ok   ",
                (true, false) => "WRONG",
            },
            heard.len(),
            if all {
                "every word"
            } else {
                "words lost or twice"
            },
            end.as_secs_f32(),
            written.map_or("never".to_owned(), |at| format!(
                "at {:.1} s",
                at.as_secs_f32()
            )),
            late.map_or("never".to_owned(), |late| format!(
                "{:.2} s later",
                late.as_secs_f32()
            )),
            if open(&turns) { ", one still open" } else { "" },
        );
        let mut names: Vec<&str> = Vec::new();
        let mut shown = Vec::new();
        for one in turns.iter().take(SHOWN) {
            let nth = names
                .iter()
                .position(|name| *name == one.line)
                .unwrap_or_else(|| {
                    names.push(&one.line);
                    names.len() - 1
                });
            shown.push(format!(
                "{:.2} {}{}",
                one.at.as_secs_f32(),
                one.state,
                nth + 1
            ));
        }
        println!(
            "        {}{}",
            shown.join(" · "),
            if turns.len() > SHOWN { " …" } else { "" }
        );
        for words in &heard {
            println!("        \"{words}\"");
        }
    }
    println!("{count} turns, {wrong} went wrong");
    Ok(wrong)
}
