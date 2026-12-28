//! What `camera/glimpse` costs, both ways, by turns in one run: both sizes at every ask (today), the small one alone,
//! and the large one alone (made when a moment is sent). Drawn frames, 1280 by 960. A one-off, never merged.
use pai_eyes::glimpse::glimpse;
use std::time::Duration;

/// The CPU time this thread has taken.
fn spent() -> Duration {
    let told = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
    Duration::from_nanos(told.split(' ').next().unwrap().parse().unwrap())
}

fn room(seed: u32) -> Vec<u8> {
    let mut noise = seed;
    let rgb: Vec<u8> = (0..960u32)
        .flat_map(|y| (0..1280u32).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let edge = if (x / (37 + seed) + y / 53).is_multiple_of(2) {
                60
            } else {
                0
            };
            let at = |v: u32| v as u8 + edge + (noise >> 29) as u8;
            [
                at(x * 180 / 1280),
                at(y * 180 / 960),
                at((x + y + seed * 40) % 180),
            ]
        })
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 90)
        .encode(&rgb, 1280, 960, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

fn main() {
    let frames: Vec<Vec<u8>> = (1..=10).map(room).collect();
    println!(
        "frames of {} KB on average",
        frames.iter().map(Vec::len).sum::<usize>() / 10_000
    );
    for round in 1..=5 {
        let mut said = Vec::new();
        for (way, sides) in [
            ("both", &[320, 800][..]),
            ("small", &[320]),
            ("large", &[800]),
        ] {
            let mut bytes = 0;
            let began = spent();
            for frame in frames.iter().cycle().take(60) {
                for side in sides {
                    bytes += glimpse(frame, *side, 0, 0).unwrap().1.len();
                }
            }
            said.push(format!(
                "{way} {:.2} ms ({} KB)",
                (spent() - began).as_secs_f64() * 1e3 / 60.0,
                bytes / 60_000
            ));
        }
        println!("round {round}: {}", said.join(", "));
    }
}
