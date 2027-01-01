//! What [`pai_thought::room_memory`] says of grey pictures, a line for each that has something: to be held against `os/tools/brain-counts/looks/room/room_memory.py`
//! (`beside_the_script.py` there does it). Asks no model.
//!
//!     cargo run --release -p pai-thought --example room_memory -- MS HIGH WIDE FILE [BOXES]      (one after the other in one file, a byte a point, MS apart)
//!
//! BOXES: a line for each picture, four numbers for each of the people in it, from the left, from the top, how wide, how high, in shares of the picture.
//!
//! `N new|back|bare SHARE PAST ROW COLUMN`: which picture, how much of it, how much past all it knows, and the middle of the spot in points. Behind them how long each took.
use pai_thought::room_memory::{Kind, Room};
use std::process::exit;

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize| given.get(at).and_then(|given| given.parse::<usize>().ok());
    let (Some(ms), Some(high), Some(wide), Some(path)) =
        (number(0), number(1), number(2), given.get(3))
    else {
        eprintln!("MS HIGH WIDE FILE");
        exit(2);
    };
    let all = std::fs::read(path).unwrap_or_else(|error| {
        eprintln!("{path}: {error}");
        exit(1);
    });
    let boxes = given
        .get(4)
        .map(|path| std::fs::read_to_string(path).unwrap_or_default());
    let boxes: Vec<Vec<[f32; 4]>> = (boxes.iter().flat_map(|all| all.lines()))
        .map(|line| {
            let numbers: Vec<f32> = line
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect();
            let four = numbers.chunks_exact(4);
            four.map(|four| [four[0], four[1], four[2], four[3]])
                .collect()
        })
        .collect();
    let mut room = Room::new(high, wide);
    let (mut seen, mut spent, mut longest) = (0_u64, 0, 0);
    for grey in all.chunks_exact(high * wide) {
        let people = boxes.get(seen as usize).map_or(&[][..], Vec::as_slice);
        let began = std::time::Instant::now();
        let told = room.sees(seen * ms as u64 * 1_000, grey, people, None);
        let took = began.elapsed().as_micros();
        (spent, longest) = (spent + took, longest.max(took));
        if let Some(spot) = told {
            let points: Vec<usize> = (0..spot.points.len())
                .filter(|at| spot.points[*at])
                .collect();
            let middle = |of: &dyn Fn(usize) -> usize| {
                points.iter().map(|at| of(*at)).sum::<usize>() as f64 / points.len().max(1) as f64
            };
            println!(
                "{seen} {} {:.4} {:.4} {:.1} {:.1} {}",
                match spot.kind {
                    Kind::New => "new",
                    Kind::Back => "back",
                    Kind::Bare => "bare",
                },
                spot.share,
                spot.past,
                middle(&|at| at / wide),
                middle(&|at| at % wide),
                // Whether it can say how the spot was before: past all it remembers there is no before.
                match (spot.place, spot.was.is_empty()) {
                    (None, _) => "past",
                    (_, false) => "was",
                    (_, true) => "unsaid",
                }
            );
        }
        seen += 1;
    }
    eprintln!(
        "{seen} pictures, {} views, {} us each, {longest} at the most",
        room.views(),
        spent / u128::from(seen.max(1))
    );
}
