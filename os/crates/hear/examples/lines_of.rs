//! Which lines a recording opens, by the older detector alone or with Silero beside it: `lines_of FILE.raw [OWN.tsv [SILERO.onnx [BAR|scores]]]` (16 kHz, one channel, signed 16-bit little-endian). Prints
//! each line's begin, last speech and end in milliseconds from the recording's start. No words and no service: with
//! no end-of-turn model beside it, a line ends after 600 ms of quiet.
use pai_hear::{
    speech::Speech,
    turn::{BLOCK, BLOCK_US, Step, Turn},
};
use pai_turn_end_wire::{Availability, Classifier, Outcome, Submit, Token};

struct NoJudge;

impl Classifier for NoJudge {
    fn submit(&mut self, _: Token, _: &[i16]) -> Submit {
        Submit::Unavailable
    }
    fn poll(&mut self) -> Option<Outcome> {
        None
    }
    fn availability(&self) -> Availability {
        Availability::Closed
    }
    fn cancel(&mut self) {}
}

fn main() -> std::io::Result<()> {
    let Some(file) = std::env::args().nth(1) else {
        return Err(std::io::Error::other(
            "usage: lines_of FILE.raw [OWN.tsv [SILERO.onnx]]",
        ));
    };
    let bytes = std::fs::read(file)?;
    // What `pai-sound`'s example `own` prints of the same recording: 20 ms, two blocks, to a line.
    let own = std::env::args().nth(2).map(std::fs::read_to_string);
    let own = own.transpose()?.unwrap_or_default();
    let own = own.lines().map(|line| match line.split('\t').next() {
        Some("yes") => Some(true),
        Some("no") => Some(false),
        _ => None,
    });
    let own: Vec<Option<bool>> = own.collect();
    let model = std::env::args().nth(3);
    let speech = model.map_or_else(|| Ok(Speech::older()), |model| Speech::both(model.as_ref()));
    let speech = speech.map_err(std::io::Error::other)?;
    // Another bar for who begins; or, with `scores`, how sure Silero is of each 10 ms and no lines.
    let how = std::env::args().nth(4);
    let mut speech = speech;
    if how.as_deref() == Some("scores") {
        for bytes in bytes.chunks_exact(BLOCK * 2) {
            let mut block = [0; BLOCK];
            for (sample, pair) in block.iter_mut().zip(bytes.chunks_exact(2)) {
                *sample = i16::from_le_bytes([pair[0], pair[1]]);
            }
            speech.of(&block);
            println!("{:.2}", speech.sure());
        }
        return Ok(());
    }
    if let Some(bar) = how.and_then(|bar| bar.parse().ok()) {
        speech = speech.begins_at(bar);
    }
    // With a fifth file, "SAID KNOWN" in milliseconds to a line: when the lamp's name was said, and when the ear knew of it. Else both detectors from the first block on.
    let names = std::env::args().nth(5).map(std::fs::read_to_string);
    let names = names.transpose()?.unwrap_or_default();
    let names: Vec<(u64, u64)> = (names.lines())
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(said, known)| Some((said.parse().ok()?, known.parse().ok()?)))
        .collect();
    let mut beside = 0;
    let mut turn = Turn::new(Box::new(NoJudge), speech);
    let mut began = 0;
    for (n, bytes) in bytes.chunks_exact(BLOCK * 2).enumerate() {
        let mut block = [0; BLOCK];
        for (sample, pair) in block.iter_mut().zip(bytes.chunks_exact(2)) {
            *sample = i16::from_le_bytes([pair[0], pair[1]]);
        }
        let at_us = n as u64 * BLOCK_US;
        for (said, _) in names.iter().filter(|(_, known)| known * 1_000 == at_us) {
            beside += u32::from(turn.called(said * 1_000));
        }
        match turn.hear(at_us, &block, own.get(n / 2).copied().flatten()) {
            Step::Began { spoke_us, .. } => began = spoke_us,
            Step::Ended { spoke_us } => {
                println!("{} {} {}", began / 1_000, spoke_us / 1_000, at_us / 1_000)
            }
            _ => {}
        }
    }
    eprintln!("{beside}");
    Ok(())
}
