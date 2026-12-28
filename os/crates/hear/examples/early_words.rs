//! At a pause, are the last words here before they are asked for, and are they the ones the reader then settles? The product's own detector
//! and live readers over recordings, in the time they take; `tools/brain-counts/told_as_finished/early.py` makes the recordings and reads this.
//!
//! `early_words FOLDER SETTINGS KEY`: `FOLDER/*.raw`, 16 kHz mono. One line for each recording and reader, never a word of it but whether it is right.
use pai_hear::{
    settings,
    stream::{Said, Service, Stream},
    turn::{BLOCK, BLOCK_US, Step, Turn},
    words::{COVERED, Words, heard},
};
use pai_turn_end_wire::{Availability, Classifier, Outcome, Submit, Token};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::{sync::Semaphore, time::Instant};

/// How many play at once, for each reader.
const AT_ONCE: usize = 6;

/// 600 ms of quiet end a line.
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

fn plain(words: &str) -> String {
    let kept = words.chars().filter(|one| one.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

/// The last pause of a line.
struct Pause {
    at: Instant,
    spoke: f64,
    /// What there was at the moment of the pause, and whether the reader had listened to all of their speech by then.
    had: String,
    listened: bool,
    /// When it first had, after the pause, and its words then.
    early: Option<(u128, String)>,
    settled: Option<(u128, String)>,
}

async fn play(service: &Service, sound: &[i16]) -> Result<Option<Pause>, String> {
    let mut turn = Turn::new(Box::new(NoJudge));
    let mut live = Stream::open(service).await.map_err(|why| why.to_string())?;
    let (mut words, mut pause, mut open) = (Words::default(), None::<Pause>, false);
    let began = Instant::now();
    for (n, block) in sound.chunks_exact(BLOCK).enumerate() {
        let at = began + Duration::from_micros(BLOCK_US * (n as u64 + 1));
        loop {
            tokio::select! {
                () = tokio::time::sleep_until(at) => break,
                said = live.said() => {
                    match said {
                        Some(Said::Heard(said)) => words.add(said),
                        Some(Said::Gone(why)) => return Err(why),
                        None => return Err("gone".into()),
                    };
                    let Some(pause) = &mut pause else { continue };
                    let ms = pause.at.elapsed().as_millis();
                    if pause.early.is_none() && words.listened() + COVERED >= pause.spoke {
                        pause.early = Some((ms, words.all().unwrap_or_default()));
                    }
                    if pause.settled.is_none() && words.covers(pause.spoke) {
                        pause.settled = Some((ms, words.settled().unwrap_or_default().to_owned()));
                    }
                }
            }
        }
        let block: &[i16; BLOCK] = block.try_into().expect("a block");
        let step = turn.hear(n as u64 * BLOCK_US + BLOCK_US, block, Some(false));
        if let Step::Began { sound, .. } = &step {
            open = live.start_with(sound);
        } else if open && !live.hear(block) {
            return Err("it takes no more sound".into());
        }
        match step {
            Step::Pauses { .. } => {
                let (at, spoke, had) = (
                    Instant::now(),
                    turn.spoke(),
                    words.all().unwrap_or_default(),
                );
                let listened = words.listened() + COVERED >= spoke;
                pause = Some(Pause {
                    at,
                    spoke,
                    listened,
                    early: listened.then(|| (0, had.clone())),
                    settled: words.covers(spoke).then(|| (0, had.clone())),
                    had,
                });
                live.ask();
            }
            Step::Resumed => pause = None,
            Step::Ended { .. } => open = false,
            _ => {}
        }
    }
    Ok(pause)
}

#[tokio::main]
async fn main() {
    // The answers are read by the crate's own rules.
    assert!(heard("no answer").is_none());
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [folder, file, key] = &args[..] else {
        panic!("FOLDER SETTINGS KEY");
    };
    let set = settings::read(file, Some(key), None).expect("the settings");
    let mut readers = vec![("the room's", set.live)];
    readers.extend(set.talk.map(|talk| ("a talk's", talk)));
    let mut sounds: Vec<PathBuf> = std::fs::read_dir(folder)
        .expect("the folder")
        .filter_map(|one| Some(one.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|end| end == "raw"))
        .collect();
    sounds.sort();
    let mut plays = tokio::task::JoinSet::new();
    for (name, service) in readers {
        let slots = Arc::new(Semaphore::new(AT_ONCE));
        for path in &sounds {
            let (slots, service, path) = (slots.clone(), service.clone(), path.clone());
            plays.spawn(async move {
                let _slot = slots.acquire().await;
                let bytes = std::fs::read(&path).expect("a recording");
                let sound: Vec<i16> = bytes
                    .chunks_exact(2)
                    .map(|two| i16::from_le_bytes([two[0], two[1]]))
                    .collect();
                let id = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                match play(&service, &sound).await {
                    Err(why) => println!("EARLY\t{name}\t{id}\tfailed\t{why}"),
                    Ok(None) => println!("EARLY\t{name}\t{id}\tno pause\t"),
                    Ok(Some(pause)) => {
                        let last = pause.settled.as_ref().map(|(_, words)| plain(words));
                        let same = |words: &str| last.as_deref() == Some(plain(words).as_str());
                        let ms =
                            |of: Option<u128>| of.map_or("never".to_owned(), |ms| ms.to_string());
                        println!(
                            "EARLY\t{name}\t{id}\tpaused\t{}\t{}\t{}\t{}\t{}",
                            pause.listened,
                            same(&pause.had),
                            ms(pause.early.as_ref().map(|(ms, _)| *ms)),
                            pause.early.as_ref().is_some_and(|(_, words)| same(words)),
                            ms(pause.settled.as_ref().map(|(ms, _)| *ms)),
                        );
                    }
                }
            });
        }
    }
    while let Some(done) = plays.join_next().await {
        done.expect("a play");
    }
}
