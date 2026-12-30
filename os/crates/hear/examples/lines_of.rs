//! Which lines a recording opens: `lines_of FILE.raw [OWN.tsv [SILERO.onnx NAMES]]` (16 kHz, one channel, signed 16-bit little-endian). NAMES: "SAID KNOWN" to a
//! line, in milliseconds, when the lamp's name was said and when the ear knew of it ([`Turn::called`]). Prints
//! each line's begin, last speech and end in milliseconds from the recording's start. No words and no service: with
//! no end-of-turn model beside it, a line ends after 600 ms of quiet.
use pai_hear::{
    speech::Second,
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
            "usage: lines_of FILE.raw [OWN.tsv [SILERO.onnx NAMES]]",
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
    let second = std::env::args().nth(3);
    let second = second.map(|model| Second::open(model.as_ref()));
    let second = second.transpose().map_err(std::io::Error::other)?;
    let names = std::env::args().nth(4).map(std::fs::read_to_string);
    let names = names.transpose()?.unwrap_or_default();
    let names: Vec<(u64, u64)> = (names.lines())
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(said, known)| Some((said.parse().ok()?, known.parse().ok()?)))
        .collect();
    let mut turn = Turn::new(Box::new(NoJudge)).with_second(second);
    let mut began = 0;
    for (n, bytes) in bytes.chunks_exact(BLOCK * 2).enumerate() {
        let mut block = [0; BLOCK];
        for (sample, pair) in block.iter_mut().zip(bytes.chunks_exact(2)) {
            *sample = i16::from_le_bytes([pair[0], pair[1]]);
        }
        let at_us = n as u64 * BLOCK_US;
        for (said_ms, _) in names.iter().filter(|(_, known)| known * 1_000 == at_us) {
            turn.called(said_ms * 1_000);
        }
        match turn.hear(at_us, &block, own.get(n / 2).copied().flatten()) {
            Step::Began { spoke_us, .. } => began = spoke_us,
            Step::Ended { spoke_us } => {
                println!("{} {} {}", began / 1_000, spoke_us / 1_000, at_us / 1_000)
            }
            _ => {}
        }
    }
    Ok(())
}
