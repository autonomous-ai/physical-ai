//! What `mic2/audio`'s `own` would say of a recorded pair, 20 ms to a line: `yes`, `no` or `unknown`, and how loud the
//! cleaned sound is, in dBFS, and the same `own` of `mic2/over_voice`.
//!
//! ```text
//! own MIC.pcm RENDER.pcm [CLEAN.pcm]
//! ```
//!
//! CLEAN.pcm gets the cleaned sound itself. Raw 16-bit samples from the same moment on: the microphone at 16 kHz, what the speaker played at 24 kHz.
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES};

fn samples(path: &str) -> Vec<i16> {
    let bytes = std::fs::read(path).expect("the sound");
    let whole = bytes.chunks_exact(2);
    whole.map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let (microphone, render) = (samples(&files[0]), samples(&files[1]));
    let mut canceller =
        EchoProcessor::with_reference(false, pai_audio::Reference::Steady).with_over_voice();
    let mut cleaned: Vec<u8> = Vec::new();
    let mut half: Option<(Option<bool>, f64, Option<bool>)> = None;
    let heard = microphone.chunks_exact(CAPTURE_SAMPLES);
    for (heard, played) in heard.zip(render.chunks_exact(RENDER_SAMPLES)) {
        let played = played.try_into().expect("a block");
        canceller.render(played).expect("rendered");
        let heard = heard.try_into().expect("a block");
        let clean = canceller.capture(heard, 0).expect("captured");
        cleaned.extend(clean.iter().flat_map(|sample| sample.to_le_bytes()));
        let power: f64 = clean
            .iter()
            .map(|&s| (f64::from(s) / 32_768.0).powi(2))
            .sum();
        let now = canceller.whose();
        let now_kept = canceller.whose_kept();
        let Some((before, first, before_kept)) = half.take() else {
            half = Some((now, power, now_kept));
            continue;
        };
        let said = |own: Option<bool>| match own {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        };
        let says = said(before.filter(|_| before == now));
        let kept = if [before_kept, now_kept].contains(&Some(false)) {
            Some(false)
        } else {
            before_kept.and(now_kept)
        };
        let level = 10.0 * ((first + power) / 320.0 + 1e-12).log10();
        println!("{says}\t{level:.1}\t{}", said(kept));
    }
    if let Some(file) = files.get(2) {
        std::fs::write(file, cleaned).expect("the cleaned sound");
    }
}
