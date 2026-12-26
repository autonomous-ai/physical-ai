//! `place MIC.pcm RENDER.pcm`: how late the echo lies, for each 10 ms, in capture samples.
use pai_audio::{CAPTURE_SAMPLES, RENDER_SAMPLES, place::EchoPlace};
fn samples(path: &str) -> Vec<i16> {
    let bytes = std::fs::read(path).expect("the sound");
    bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect()
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (heard, played) = (samples(&args[0]), samples(&args[1]));
    let mut place = EchoPlace::new();
    let (mut took, mut most) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    let mut blocks = 0;
    for (heard, played) in heard
        .chunks_exact(CAPTURE_SAMPLES)
        .zip(played.chunks_exact(RENDER_SAMPLES))
    {
        let began = std::time::Instant::now();
        place.render(played.try_into().expect("a block"));
        place.capture(heard.try_into().expect("a block"));
        let one = began.elapsed();
        (took, most, blocks) = (took + one, most.max(one), blocks + 1);
        println!("{:.1}", place.place().unwrap_or(-1.0));
    }
    eprintln!("{:?} a block, most {most:?}", took / blocks);
}
