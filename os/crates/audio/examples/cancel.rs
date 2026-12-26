//! The lamp's canceller over made-up sound, a pair of files at a time.
//!
//! ```text
//! cancel MIC.pcm RENDER.pcm OUT.pcm [MIC RENDER OUT ...]
//! ```
//!
//! Raw 16-bit samples: the microphone at 16 kHz, what the speaker played at
//! 24 kHz, both from the same moment. OUT is what `mic2/audio` would carry, and
//! OUT.linear the canceller's linear output, before its suppressor, and OUT.over
//! the sound cleaned to keep a voice over the lamp's.
//! No audio device is opened.
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};

fn samples(path: &str) -> Vec<i16> {
    let bytes = std::fs::read(path).expect("the sound");
    bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for files in args.chunks_exact(3) {
        let (microphone, render) = (samples(&files[0]), samples(&files[1]));
        let mut canceller = EchoProcessor::with_reference(false, Reference::Steady)
            .with_linear_output()
            .with_over_voice();
        let mut linear = Vec::with_capacity(microphone.len() * 2);
        let mut out = Vec::with_capacity(microphone.len() * 2);
        let mut over = Vec::with_capacity(microphone.len() * 2);
        let blocks = microphone
            .chunks_exact(CAPTURE_SAMPLES)
            .zip(render.chunks_exact(RENDER_SAMPLES));
        for (heard, played) in blocks {
            canceller
                .render(played.try_into().expect("a block"))
                .expect("rendered");
            let clean = canceller
                .capture(heard.try_into().expect("a block"), 0)
                .expect("captured");
            let before = canceller.linear().copied().unwrap_or([0; CAPTURE_SAMPLES]);
            linear.extend(before.iter().flat_map(|s| s.to_le_bytes()));
            let kept = canceller.over_voice().copied().unwrap_or(clean);
            over.extend(kept.iter().flat_map(|s| s.to_le_bytes()));
            out.extend(clean.iter().flat_map(|s| s.to_le_bytes()));
        }
        std::fs::write(&files[2], out).expect("written");
        std::fs::write(format!("{}.linear", files[2]), linear).expect("written");
        std::fs::write(format!("{}.over", files[2]), over).expect("written");
    }
}
