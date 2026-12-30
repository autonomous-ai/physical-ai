//! How often the camera shows another picture than the one the last thought had ([`pai_thought::another`]), over pictures the lamp took, one a
//! second. Asks no model and prints numbers alone.
//!
//!     cargo run --release -p pai-thought --example another_picture -- FILE.jpg FILE.jpg …    (in the order they were taken)
//!
//! `at once`: held against the last one that counted, as the thinking does it, and every one that differs counts.
//! `once still`: the same, but only where it is the same as the one just before it.
use pai_thought::another::Grey;

fn main() {
    let (mut at_once, mut once_still) = ((None, 0), (None, 0));
    let (mut before, mut seen, mut moving, mut spent) = (None, 0u32, 0u32, 0u128);
    for path in std::env::args().skip(1) {
        let Ok(jpeg) = std::fs::read(&path) else {
            continue;
        };
        let began = std::time::Instant::now();
        let Some(now) = Grey::of(&jpeg) else {
            continue;
        };
        seen += 1;
        let differs = |had: &Option<Grey>| had.as_ref().is_none_or(|had| now.is_another(had));
        let moves = differs(&before);
        moving += u32::from(moves);
        if differs(&at_once.0) {
            at_once = (Some(now.clone()), at_once.1 + 1);
        }
        spent += began.elapsed().as_micros();
        if !moves && differs(&once_still.0) {
            once_still = (Some(now.clone()), once_still.1 + 1);
        }
        before = Some(now);
    }
    println!(
        "{seen} pictures, {moving} differ from the one just before · another one, at once {} · once still {} · {} us each",
        at_once.1,
        once_still.1,
        spent / u128::from(seen.max(1))
    );
}
