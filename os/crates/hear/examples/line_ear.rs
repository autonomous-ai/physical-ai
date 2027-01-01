//! COUNT ONLY, never to be joined. A recorded pair through the canceller; per 10 ms what pai-hear's line ear would be given.
//! Numbers only come out: no sound, no words.
//!
//!     cargo run --release -p pai-hear --example line_ear -- IN_DIR OUT_DIR NAME...
//!     python3 crates/hear/examples/line_ear_count.py OUT_DIR/NAME.tsv BEGINS_S ENDS_S [BEGINS_S ENDS_S ...]
//!
//! IN_DIR/NAME.mic: the microphone before anything was taken out, 16 kHz S16LE mono, raw.
//! IN_DIR/NAME.ref: what the speaker was given beside it, 24 kHz S16LE mono, raw. Both from the same moment.
//! Begin some seconds before the first word: the canceller has to learn the room first (ours had 8 s).
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use sonora_agc2::vad_wrapper::VoiceActivityDetectorWrapper;
use std::io::Write;
fn samples(path: &str) -> Vec<i16> {
    std::fs::read(path)
        .expect("the sound")
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect()
}
fn vad() -> VoiceActivityDetectorWrapper {
    VoiceActivityDetectorWrapper::new(sonora_simd::detect_backend(), 16_000)
}
fn rms(b: &[i16]) -> f64 {
    (b.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / b.len() as f64).sqrt()
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for name in &args[2..] {
        let (mic, played) = (
            samples(&format!("{}/{name}.mic", args[0])),
            samples(&format!("{}/{name}.ref", args[0])),
        );
        let mut echo = EchoProcessor::with_reference(false, Reference::Steady).with_over_voice();
        let (mut of_clean, mut of_over) = (vad(), vad());
        let mut out = std::fs::File::create(format!("{}/{name}.tsv", args[1])).unwrap();
        let (mut clean20, mut over20, mut of): (Vec<i16>, Vec<i16>, Vec<Option<bool>>) =
            Default::default();
        let mut at = 0usize;
        for (heard, render) in mic
            .chunks_exact(CAPTURE_SAMPLES)
            .zip(played.chunks_exact(RENDER_SAMPLES))
        {
            echo.render(render.try_into().unwrap()).unwrap();
            let clean = echo.capture(heard.try_into().unwrap(), 0).unwrap();
            clean20.extend_from_slice(&clean);
            over20.extend(echo.over_voice().copied().unwrap_or(clean));
            of.push(echo.whose());
            if of.len() < 2 {
                continue;
            }
            let own = of[0].filter(|_| of[0] == of[1]);
            for (c, o) in clean20.chunks_exact(160).zip(over20.chunks_exact(160)) {
                let float = |b: &[i16]| -> Vec<f32> { b.iter().map(|s| f32::from(*s)).collect() };
                let (vc, vo) = (of_clean.analyze(&float(c)), of_over.analyze(&float(o)));
                let m = &mic[at * 160..at * 160 + 160];
                let own = match own {
                    Some(true) => '1',
                    Some(false) => '0',
                    None => 'n',
                };
                writeln!(
                    out,
                    "{own}\t{vc:.3}\t{vo:.3}\t{:.1}\t{:.1}\t{:.1}",
                    rms(c),
                    rms(o),
                    rms(m)
                )
                .unwrap();
                at += 1;
            }
            clean20.clear();
            over20.clear();
            of.clear();
        }
    }
}
