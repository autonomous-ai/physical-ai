//! Replay 16 kHz mono little-endian i16 synthetic phrases in the production Turn.
//! Wall time is the sample clock. Smart Turn and the words' decision are scripted.
use pai_hear::turn::{BLOCK, BLOCK_US, Step, Turn};
use pai_msgs::Finished;
use pai_turn_end_wire::{Availability, Classifier, Outcome, Submit, Token, Verdict};

struct Sound(Option<f32>, Option<Token>);
impl Classifier for Sound {
    fn submit(&mut self, token: Token, _: &[i16]) -> Submit {
        if self.0.is_none() {
            return Submit::Unavailable;
        }
        self.1 = Some(token);
        Submit::Accepted
    }
    fn poll(&mut self) -> Option<Outcome> {
        Some(Outcome {
            token: self.1.take()?,
            worker: 1,
            request: 1,
            result: Ok(Verdict {
                probability: self.0?,
                ..Verdict::default()
            }),
        })
    }
    fn availability(&self) -> Availability {
        Availability::Ready
    }
    fn cancel(&mut self) {
        self.1 = None;
    }
}
fn read(file: &str) -> Vec<i16> {
    let raw = std::fs::read(file).unwrap();
    let mut pcm: Vec<_> = raw
        .chunks_exact(2)
        .map(|p| i16::from_le_bytes([p[0], p[1]]))
        .collect();
    assert!(!pcm.is_empty());
    pcm.resize(pcm.len().next_multiple_of(BLOCK), 0);
    pcm
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mut sound = read(&args[1]);
    let second = args.len() > 5;
    let gap_ms = args[4].parse::<usize>().unwrap();
    if second {
        sound.resize(sound.len() + gap_ms * 16, 0);
        sound.extend(read(&args[5]));
    }
    sound.resize(sound.len() + 3 * 16000, 0);
    let mut turn = Turn::new(Box::new(Sound(args[2].parse().ok(), None)));
    let mode = &args[3];
    let delay = mode.parse::<u64>().ok();
    let mut pending = Vec::<(u64, u64)>::new();
    let mut pauses = 0;
    let mut resumes = 0;
    let mut ends = 0;
    let mut last = 0;
    let mut first_pause = 0;
    let mut first_gap = 0;
    for (i, block) in sound.chunks_exact(BLOCK).enumerate() {
        let t = i as u64 * BLOCK_US;
        for &(_, since) in pending.iter().filter(|(when, _)| *when == t) {
            turn.judged(since, Finished::Yes);
        }
        match turn.hear(t, block.try_into().unwrap(), Some(false)) {
            Step::Pauses { since_us } => {
                pauses += 1;
                if pauses == 1 {
                    first_pause = t + BLOCK_US - since_us;
                }
                if mode != "sound" {
                    turn.ask(since_us);
                    if mode == "unknown" {
                        turn.judged(since_us, Finished::NotKnown);
                    }
                    if mode == "wait" {
                        turn.judged(since_us, Finished::Asked);
                    }
                    if mode == "hold" {
                        turn.judged(since_us, Finished::No);
                    }
                    if mode == "join" {
                        turn.judged(
                            since_us,
                            if pauses == 1 {
                                Finished::No
                            } else {
                                Finished::Yes
                            },
                        );
                    }
                    if let Some(ms) = delay {
                        pending.push((t + BLOCK_US + ms * 1000, since_us));
                    }
                }
            }
            Step::Resumed => resumes += 1,
            Step::Ended { spoke_us } => {
                ends += 1;
                last = t + BLOCK_US - spoke_us;
                if ends == 1 {
                    first_gap = last;
                }
            }
            _ => {}
        }
    }
    println!(
        "{} {} {} {} {} {} {}",
        pauses,
        resumes,
        ends,
        first_pause / 1000,
        first_gap / 1000,
        last / 1000,
        turn.open() as u8
    );
}
