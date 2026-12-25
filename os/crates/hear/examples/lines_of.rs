//! Which lines a recording opens: `lines_of FILE.raw` (16 kHz, one channel, signed 16-bit little-endian). Prints
//! each line's begin, last speech and end in milliseconds from the recording's start. No words and no service: with
//! no end-of-turn model beside it, a line ends after 600 ms of quiet.
use pai_hear::turn::{BLOCK, BLOCK_US, Step, Turn};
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
        return Err(std::io::Error::other("usage: lines_of FILE.raw"));
    };
    let bytes = std::fs::read(file)?;
    let mut turn = Turn::new(Box::new(NoJudge));
    let mut began = 0;
    for (n, bytes) in bytes.chunks_exact(BLOCK * 2).enumerate() {
        let mut block = [0; BLOCK];
        for (sample, pair) in block.iter_mut().zip(bytes.chunks_exact(2)) {
            *sample = i16::from_le_bytes([pair[0], pair[1]]);
        }
        let at_us = n as u64 * BLOCK_US;
        match turn.hear(at_us, &block, None) {
            Step::Began { spoke_us, .. } => began = spoke_us,
            Step::Ended { spoke_us } => {
                println!("{} {} {}", began / 1_000, spoke_us / 1_000, at_us / 1_000)
            }
            _ => {}
        }
    }
    Ok(())
}
