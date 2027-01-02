//! Which lines a recording opens, by the older detector alone or with Silero beside it: `lines_of FILE.raw [OWN.tsv [SILERO.onnx [scores]]]` (16 kHz, one channel, signed 16-bit little-endian). Prints
//! each line's begin, last speech and end in milliseconds from the recording's start. No words and no service: with
//! no end-of-turn model beside it, a line ends after 600 ms of quiet. With `LAMP`, a file of when the lamp was audible, also when
//! the line was faint no more: 0 for one that never was, - for one that stayed so to its end.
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
    // With `scores`, how sure Silero is of each 10 ms and no lines.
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
    // Whether the lamp itself sounded, 20 ms to a row, where `LAMP` names a file of it.
    let lamp = std::env::var("LAMP")
        .ok()
        .map(std::fs::read_to_string)
        .transpose()?;
    let lamp: Option<Vec<bool>> = lamp.map(|rows| rows.lines().map(|row| row == "1").collect());
    let mut turn = Turn::new(Box::new(NoJudge), speech);
    let (mut began, mut open, mut lifted) = (0, false, None);
    for (n, bytes) in bytes.chunks_exact(BLOCK * 2).enumerate() {
        let mut block = [0; BLOCK];
        for (sample, pair) in block.iter_mut().zip(bytes.chunks_exact(2)) {
            *sample = i16::from_le_bytes([pair[0], pair[1]]);
        }
        let at_us = n as u64 * BLOCK_US;
        if let Some(lamp) = &lamp {
            turn.lamp_audible(lamp.get(n / 2).copied().unwrap_or(false));
        }
        match turn.hear(at_us, &block, own.get(n / 2).copied().flatten()) {
            Step::Began { spoke_us, .. } => {
                (began, open) = (spoke_us, true);
                lifted = (!turn.faint()).then_some(0);
            }
            Step::Ended { spoke_us } => {
                open = false;
                let told = lifted.map_or("-".to_owned(), |ms: u64| ms.to_string());
                let faint = lamp.as_ref().map_or(String::new(), |_| format!(" {told}"));
                println!(
                    "{} {} {}{faint}",
                    began / 1_000,
                    spoke_us / 1_000,
                    at_us / 1_000
                )
            }
            _ if open && lifted.is_none() && !turn.faint() => lifted = Some(at_us / 1_000),
            _ => {}
        }
    }
    Ok(())
}
