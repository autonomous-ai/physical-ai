//! What [`pai_thought::person_memory`] says of one person's pictures, a line for each that has something: to be held against `Person` of
//! `os/tools/brain-counts/looks/room/room_memory.py` (`beside_the_script.py` there does it). Asks no model.
//!
//!     cargo run --release -p pai-thought --example person_memory -- FILE TIMES      (their pictures, as `cut` gives them, one after the other; TIMES a line for each: ms, and how many times as high as wide)
use pai_thought::person_memory::{HIGH_AROUND, Person, Sits, WIDE_AROUND};

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [pictures, times] = given.as_slice() else {
        eprintln!("FILE TIMES");
        std::process::exit(2);
    };
    let pictures = std::fs::read(pictures).unwrap_or_default();
    let times = std::fs::read_to_string(times).unwrap_or_default();
    let mut them = Person::default();
    let began = std::time::Instant::now();
    let all = pictures
        .chunks_exact(HIGH_AROUND * WIDE_AROUND)
        .zip(times.lines());
    let mut many = 0;
    for (n, (picture, line)) in all.enumerate() {
        let numbers: Vec<f64> = line
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect();
        let [ms, tall] = numbers.as_slice() else {
            continue;
        };
        many += 1;
        match them.sees((ms * 1_000.0) as u64, picture, *tall as f32) {
            Some(Sits::First) => println!("{n} first"),
            Some(Sits::New) => println!("{n} new"),
            None => {}
        }
    }
    eprintln!(
        "{many} pictures, {} us each",
        began.elapsed().as_micros() / u128::from(many.max(1_u64))
    );
}
