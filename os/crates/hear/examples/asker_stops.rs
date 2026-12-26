//! Where `pai-hear` finds that whoever called the lamp has stopped, on recordings, with the real model of voices:
//!
//! `asker_stops MODEL.onnx LIST.tsv`: each line `id<TAB>file.raw<TAB>name_ms`, 16 kHz S16LE, the name heard to begin then.
//! Prints for each: when a pause of theirs was found, in ms of the recording, by their voice or by the quiet.
use pai_hear::{
    goes_on::{Asker, Voices},
    turn::{BLOCK, BLOCK_US, Step, Turn},
};
use pai_msgs::NameHeard;
use pai_same_voice::{Voice, goes_on::Two};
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

/// The name is told this long after it began.
const TOLD_US: u64 = 700_000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model = Voice::load(args[0].as_ref()).unwrap();
    for row in std::fs::read_to_string(&args[1]).unwrap().lines() {
        let row: Vec<&str> = row.split('\t').collect();
        let bytes = std::fs::read(row[1]).unwrap();
        let sound: Vec<i16> = (bytes.chunks_exact(2))
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        let name_us = row[2].parse::<u64>().unwrap() * 1_000;
        let (mut turn, mut two) = (Turn::new(Box::new(NoJudge)), Two::default());
        let (mut voices, mut line_us, mut told) = (None::<Voices>, None, Vec::new());
        for (n, block) in sound.as_chunks::<BLOCK>().0.iter().enumerate() {
            let at_us = n as u64 * BLOCK_US;
            let step = turn.hear(at_us, block, Some(false));
            match step {
                Step::Began { spoke_us, .. } => line_us = Some(spoke_us),
                Step::Pauses { since_us } if voices.as_ref().is_some_and(|v| !v.is_gone()) => {
                    told.push(format!("quiet:{}", since_us / 1_000));
                }
                Step::Ended { .. } => (voices, line_us) = (None, None),
                _ => {}
            }
            if at_us == name_us + TOLD_US
                && let Some(began) = line_us
            {
                let said_us = name_us.saturating_sub(NameHeard::SAID_BEFORE_US);
                if !NameHeard::opens(began, name_us) {
                    turn.another(said_us);
                    line_us = Some(said_us);
                }
                if let Some((from_us, before)) = turn.before(said_us) {
                    let called = (name_us.saturating_sub(from_us) / BLOCK_US) as usize * BLOCK;
                    voices = Voices::new("l".into(), &before, called);
                }
            }
            let from_us = turn.before(at_us).map(|(from_us, _)| from_us);
            while let Some((ask, piece)) = voices.as_mut().and_then(|v| v.next(turn.spoken())) {
                let piece: Vec<f32> = piece.iter().map(|s| f32::from(*s) / 32_768.0).collect();
                let answer = two.told(&ask, model.embedding(&piece).unwrap()).voice;
                match voices.as_mut().unwrap().answered(answer) {
                    Some(Asker::Gone(until)) => {
                        let until = from_us.unwrap() / 1_000 + until as u64 / 16;
                        told.push(format!("gone:{until}@{}", at_us / 1_000));
                    }
                    Some(Asker::Back) => told.push(format!("back@{}", at_us / 1_000)),
                    None => {}
                }
            }
        }
        println!("{}\t{}", row[0], told.join(" "));
    }
}
