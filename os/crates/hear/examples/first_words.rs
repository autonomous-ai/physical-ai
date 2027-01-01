//! How far back the sound of a line reaches that begins beside the lamp's own voice, today and from where speech began there (`word::Speaks`).
//! Numbers only come out: no sound, no words.
//!
//!     first_words MIC.raw PLAYED.raw [SILERO.onnx]
//!     first_words told CLEAN.raw OVER.raw OWN.tsv [SILERO.onnx]
//!
//! `told`: as the lamp told them, `mic2/audio` and `mic2/over_voice`, both 16 kHz S16LE from the same moment, and for each 20 ms of them a row
//! `own<TAB>lamp`: `yes`, `no` or `-` for whose it was, and `1` where `speaker/played` has the lamp sounding, else `0`.
//! MIC.raw: the microphone before anything was taken out, 16 kHz S16LE, one channel. PLAYED.raw: what the speaker was given beside it, 24 kHz
//! S16LE, one channel; both from the same moment. The canceller has to learn the room first: begin some seconds before the first sentence.
//! A row for each line, in ms from the beginning: `line<TAB>its sound today<TAB>its sound so<TAB>its end`; and for every second in which the
//! lamp sounded `lamp<TAB>ms`. `os/tools/brain-counts/hear/first_words.py` holds them against what was said.
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES, Reference};
use pai_hear::{
    speech::Speech,
    turn::{BLOCK, BLOCK_US, Step, Turn},
    word::Speaks,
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

fn samples(path: &str) -> std::io::Result<Vec<i16>> {
    let bytes = std::fs::read(path)?;
    Ok(bytes
        .as_chunks()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect())
}

/// 20 ms as the ear is told them: cleaned, with the person over the lamp kept, whose it is, and whether the lamp sounds.
struct Told {
    clean: Vec<i16>,
    over: Vec<i16>,
    own: Option<bool>,
    lamp: bool,
}

fn from_the_pair(mic: &[i16], played: &[i16]) -> Result<Vec<Told>, Box<dyn std::error::Error>> {
    let mut echo = EchoProcessor::with_reference(false, Reference::Steady).with_over_voice();
    let mut all = Vec::new();
    let (mut clean, mut over, mut whose, mut lamp) = (Vec::new(), Vec::new(), Vec::new(), false);
    let pieces = mic
        .chunks_exact(CAPTURE_SAMPLES)
        .zip(played.chunks_exact(RENDER_SAMPLES));
    for (heard, render) in pieces {
        echo.render(render.try_into()?)
            .map_err(|error| error.to_string())?;
        let block = echo
            .capture(heard.try_into()?, 0)
            .map_err(|error| error.to_string())?;
        clean.extend_from_slice(&block);
        over.extend(echo.over_voice().copied().unwrap_or(block));
        whose.push(echo.whose());
        // As `pai-sound` has it: the lamp sounds where what it was given isn't silence.
        lamp |= render.iter().any(|sample| sample.unsigned_abs() > 100);
        if whose.len() == 2 {
            all.push(Told {
                clean: std::mem::take(&mut clean),
                over: std::mem::take(&mut over),
                own: whose[0].filter(|_| whose[0] == whose[1]),
                lamp: std::mem::take(&mut lamp),
            });
            whose.clear();
        }
    }
    Ok(all)
}

fn as_told(clean: &[i16], over: &[i16], own: &str) -> Vec<Told> {
    let pieces = clean
        .chunks_exact(2 * BLOCK)
        .zip(over.chunks_exact(2 * BLOCK));
    pieces
        .zip(own.lines())
        .map(|((clean, over), row)| {
            let (own, lamp) = row.split_once('\t').unwrap_or((row, "0"));
            Told {
                clean: clean.to_vec(),
                over: over.to_vec(),
                own: match own {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                },
                lamp: lamp == "1",
            }
        })
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (told, model) = match args.as_slice() {
        [how, clean, over, own, model @ ..] if how == "told" => {
            let own = std::fs::read_to_string(own)?;
            (as_told(&samples(clean)?, &samples(over)?, &own), model)
        }
        [mic, played, model @ ..] => (from_the_pair(&samples(mic)?, &samples(played)?)?, model),
        _ => return Err("usage: first_words MIC.raw PLAYED.raw [SILERO.onnx]".into()),
    };
    let speech = || -> Result<Speech, String> {
        match model.first() {
            Some(model) => Speech::both(model.as_ref()),
            None => Ok(Speech::older()),
        }
    };
    let mut today = Turn::new(Box::new(NoJudge), speech()?);
    let mut so = Turn::new(Box::new(NoJudge), speech()?);
    let mut speaks = Speaks::default();
    let (mut at_us, mut lamp_us, mut began, mut second) = (0, 0, None, None);
    for Told {
        clean,
        over,
        own,
        lamp,
    } in told
    {
        if lamp {
            lamp_us = at_us + 2 * BLOCK_US;
            if second != Some(lamp_us / 1_000_000) {
                second = Some(lamp_us / 1_000_000);
                println!("lamp\t{}", lamp_us / 1_000);
            }
        }
        let blocks = clean.as_chunks::<BLOCK>().0.iter();
        for (block, beside) in blocks.zip(over.as_chunks::<BLOCK>().0) {
            speaks.hears(at_us, beside);
            so.speaks_since(speaks.beside_the_lamp(lamp_us));
            let steps = (today.hear(at_us, block, own), so.hear(at_us, block, own));
            match steps {
                (Step::Began { at_us: today, .. }, Step::Began { at_us: so, .. }) => {
                    began = Some((today, so));
                }
                (Step::Ended { spoke_us }, Step::Ended { .. }) => {
                    if let Some((today, so)) = began.take() {
                        let ms = [today, so, spoke_us].map(|us| (us / 1_000).to_string());
                        println!("line\t{}", ms.join("\t"));
                    }
                }
                _ => {}
            }
            at_us += BLOCK_US;
        }
    }
    Ok(())
}
