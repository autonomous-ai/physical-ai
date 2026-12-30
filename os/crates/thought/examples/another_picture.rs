//! How often the camera shows another picture than the one the last thought had ([`pai_thought::another`]), over pictures the lamp took. Asks no
//! model and prints numbers alone.
//!
//!     cargo run --release -p pai-thought --example another_picture -- MS FILE.jpg FILE.jpg …    (in the order they were taken, MS apart)
//!     cargo run --release -p pai-thought --example another_picture -- MS --greys WIDE HIGH FILE    (one after the other in one file, a byte a point)
use pai_thought::another::Pictures;
use std::process::exit;

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let Some(apart_ms) = given.first().and_then(|ms| ms.parse::<u64>().ok()) else {
        eprintln!("how many ms lie between two of them comes first");
        exit(2);
    };
    let mut views = Pictures::default();
    let (mut seen, mut asked, mut spent) = (0u64, 0u64, 0u128);
    let mut takes = |take: &dyn Fn(&mut Pictures, u64)| {
        let began = std::time::Instant::now();
        seen += 1;
        take(&mut views, seen * apart_ms * 1_000);
        if views.is_another() {
            asked += 1;
            views.is_shown(views.newest().cloned());
        }
        spent += began.elapsed().as_micros();
    };
    if given.get(1).is_some_and(|how| how == "--greys") {
        let size = |n: usize| given.get(n).and_then(|size| size.parse::<usize>().ok());
        let (Some(wide), Some(high), Some(path)) = (size(2), size(3), given.get(4)) else {
            eprintln!("--greys WIDE HIGH FILE");
            exit(2);
        };
        let all = std::fs::read(path).unwrap_or_default();
        for grey in all.chunks_exact((wide * high).max(1)) {
            takes(&|views, at_us| views.sees_grey(at_us, grey, wide, high));
        }
    } else {
        for path in &given[1..] {
            if let Ok(jpeg) = std::fs::read(path) {
                takes(&|views, at_us| views.sees(at_us, &jpeg));
            }
        }
    }
    let hours = (seen * apart_ms) as f64 / 3_600_000.0;
    println!(
        "{seen} pictures · another one {asked} times, {:.0} an hour · {} us each",
        asked as f64 / hours.max(1e-9),
        spent / u128::from(seen.max(1))
    );
}
