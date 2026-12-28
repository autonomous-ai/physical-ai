//! Off the lamp: how a sound is named by both microphones, two seconds at a time, each second.
//!
//!   cargo run --release -p pai-ears --example names_by_both -- MODEL.onnx BASE.raw HEAD.raw
//!
//! MODEL is CED small as `sherpa-onnx` ships it (`both.rs` has its sum; not in the repository). Both files are 16 kHz, one channel, 16
//! bits, raw, and begin at the same moment. Prints for each piece when it begins and the three likeliest names, each with how likely; and
//! last what a piece took. With HEAD left out, BASE alone, as `both` would hear it from each.
use pai_ears::both::{HEARS, Model, lifted, names};
use std::{path::Path, time::Instant};

fn raw(file: &str) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(file).map_err(|error| format!("{file}: {error}"))?;
    let pairs = bytes.as_chunks::<2>().0.iter();
    Ok(pairs
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32_768.0)
        .collect())
}

fn main() -> Result<(), String> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [model, base, rest @ ..] = &given[..] else {
        return Err("usage: names_by_both MODEL.onnx BASE.raw [HEAD.raw]".into());
    };
    let model = Model::load(Path::new(model))?;
    let base = raw(base)?;
    let head = rest.first().map(|head| raw(head)).transpose()?;
    let long = head
        .as_ref()
        .map_or(base.len(), |head| head.len().min(base.len()));
    let (mut took, mut pieces) = (0.0, 0);
    for from in (0..=long.saturating_sub(HEARS)).step_by(HEARS / 2) {
        let began = Instant::now();
        let piece = |of: &[f32]| {
            let mut piece = of[from..(from + HEARS).min(of.len())].to_vec();
            piece.resize(HEARS, 0.0);
            model.hears(&lifted(&piece))
        };
        let by_base = piece(&base)?;
        let by_head = head
            .as_ref()
            .map_or(Ok(by_base.clone()), |head| piece(head))?;
        took += began.elapsed().as_secs_f64();
        pieces += 1;
        let named = names(&by_base, &by_head);
        let told: Vec<String> = (named.iter().take(3))
            .map(|(name, sure)| format!("{name}\t{sure:.4}"))
            .collect();
        println!("{:.1}\t{}", from as f64 / 16_000.0, told.join("\t"));
    }
    eprintln!(
        "{pieces} pieces, {:.0} ms each",
        took * 1e3 / f64::from(pieces.max(1))
    );
    Ok(())
}
