//! What [`pai_thought::person_memory`] says of one person's pictures, a line for each that has something: to be held against `Person` of
//! `os/tools/brain-counts/looks/room/room_memory.py` (`beside_the_script.py` there does it). Asks no model.
//!
//!     cargo run --release -p pai-thought --example person_memory -- FILE TIMES      (their pictures, as `cut` gives them, one after the other; TIMES a line for each: ms, and how many times as high as wide)
//!     … --example person_memory -- --cut HIGH WIDE FILE BOXES OUT      (grey pictures one after the other, a box a line for each: writes what the program cuts out)
use pai_thought::person_memory::{HIGH_AROUND, Person, Sits, WIDE_AROUND, cut};

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    if let [how, high, wide, pictures, boxes, out] = given.as_slice()
        && how == "--cut"
        && let (Ok(high), Ok(wide)) = (high.parse::<usize>(), wide.parse::<usize>())
    {
        let pictures = std::fs::read(pictures).unwrap_or_default();
        let boxes = std::fs::read_to_string(boxes).unwrap_or_default();
        let all = pictures.chunks_exact(high * wide).zip(boxes.lines());
        let cuts = all.flat_map(|(picture, line)| {
            let mut numbers = line.split_whitespace().filter_map(|n| n.parse().ok());
            cut(
                picture,
                high,
                wide,
                std::array::from_fn(|_| numbers.next().unwrap_or(0.0)),
            )
        });
        if let Err(error) = std::fs::write(out, cuts.collect::<Vec<u8>>()) {
            eprintln!("{out}: {error}");
        }
        return;
    }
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
            Some(Sits::Back) => println!("{n} back"),
            None => {}
        }
    }
    eprintln!(
        "{many} pictures, {} us each",
        began.elapsed().as_micros() / u128::from(many.max(1_u64))
    );
}
