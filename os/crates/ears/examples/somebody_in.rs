//! Off the lamp: what `ears/somebody` answers for a file of sound, one line a file.
//!
//!   cargo run --release -p pai-ears --example somebody_in -- MODEL.onnx FILE...
//!
//! MODEL is the pinned `yamnet.onnx` with `yamnet.data` beside it (neither is in the repository).
//! Each FILE is 16 kHz, one channel, 16 bits, raw.
use pai_ears::{
    classes::{Frontend, Model},
    somebody::surest,
};
use std::path::Path;

fn main() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let model = arguments.next().ok_or("usage: somebody_in MODEL FILE...")?;
    let model = Model::load(Path::new(&model))?;
    let frontend = Frontend::new();
    for file in arguments {
        let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
        let sound: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let most = surest(&frontend, &sound, |features| model.somebody(features))?;
        // Turned up, as it is, and both, which is what it answers.
        println!(
            "{file}\t{:.4}\t{:.4}\t{:.4}",
            most.lifted,
            most.as_it_is,
            most.sure()
        );
    }
    Ok(())
}
