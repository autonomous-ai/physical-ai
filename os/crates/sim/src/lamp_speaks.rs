//! `--lamp-speaks`: on a scene, the lamp's own `pai-speak` says its lines, in place of the stand-in voice. What waits for a break,
//! what goes between two sentences and what a stop ends is then decided by the lamp's own program. What stands in is what lies
//! around it: a speech service on this computer that hums for as long as the words take, and a speaker that plays on the
//! scene's clock, by `pai-sound`'s own [`Player`].
//!
//! A line on the say socket (a computer's, through `pai-control`) is still the stand-in's.
use crate::speech::{self, Engine};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{Audio, SpeakerPlay, SpeakerPlayed};
use pai_sound::player::Player;
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

pub const FLAG: &str = "--lamp-speaks";
pub const PROGRAM: &str = "pai-speak";
const RATE: u64 = Audio::SPEAKER_SAMPLE_RATE as u64;
/// How long a letter lasts, as the stand-in voice's.
const LETTER_US: u64 = 70_000;
/// What the speaker takes at once, 10 ms, and what it holds ahead, as `pai-sound`'s card.
const BLOCK_US: u64 = 10_000;
const BLOCK: usize = (RATE * BLOCK_US / 1_000_000) as usize;
const AHEAD_US: u64 = 2 * BLOCK_US;
/// A clock that went further than this at once was set, and nothing sounded meanwhile.
const SET_US: u64 = 1_000_000;

pub fn wanted(args: &[String]) -> bool {
    args.iter().any(|arg| arg == FLAG)
}

/// Why it can't: it is for a scene, and needs the program.
pub fn check(bin: &Path, on_a_scene: bool) -> Result<(), String> {
    if !on_a_scene {
        return Err(format!("{FLAG} needs --brain on a scene's clock"));
    }
    if !bin.join(PROGRAM).is_file() {
        return Err(format!("{FLAG} needs {PROGRAM} in {}", bin.display()));
    }
    Ok(())
}

/// The speech service: a low hum for each line, at once.
struct Hum;

impl Engine for Hum {
    fn speak(&self, text: &str, out: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        // As long as the lamp's service takes to its first sound (0.4 s in the middle, 27 Dec).
        thread::sleep(Duration::from_millis(400));
        let samples = text.chars().count() as u64 * LETTER_US * RATE / 1_000_000;
        // 200 Hz, a square wave that is quiet.
        let sound = (0..samples).map(|at| if at / 60 % 2 == 0 { 800_i16 } else { -800 });
        let bytes: Vec<u8> = sound.flat_map(i16::to_le_bytes).collect();
        bytes.chunks(4_800).try_for_each(out)
    }
}

/// Serves [`Hum`] to whoever has `token`, which is in `file`, and leaves in `dir` the settings that name it.
pub fn service(dir: &Path, token: String, file: &Path) -> io::Result<PathBuf> {
    let listener = speech::bind(([127, 0, 0, 1], 0).into())?;
    let url = format!("http://{}", listener.local_addr()?);
    let settings = serde_json::json!({
        "llm_base_url": url,
        "llm_credential_file": file,
        "tts_provider": "openai",
        "tts_base_url": url,
        "tts_credential_file": file,
    });
    let path = dir.join("lamp-speaks.json");
    std::fs::write(&path, settings.to_string())?;
    thread::spawn(move || speech::serve(listener, token, Arc::new(Hum)));
    Ok(path)
}

/// What `pai-speak` is started with; the scene's clock comes with the rest (`brain::on_scene_clock`).
pub fn args(bus_root: &Path, dir: &Path, settings: &Path) -> Vec<String> {
    let of = |path: &Path| path.display().to_string();
    [
        "--config",
        &of(settings),
        "--recordings",
        &of(&dir.join("skills")),
        "--recordings",
        &of(&dir.join("state/sounds")),
        "--bus-root",
        &of(bus_root),
    ]
    .map(str::to_owned)
    .to_vec()
}

/// The speaker, forever: plays `speaker/play` on `bus`'s clock and tells what sounded.
pub fn speaker(bus: &Bus) -> io::Result<()> {
    // On Linux from the voice alone, as `pai-sound` takes it.
    let mut plays = if pai_bus::sim_units::SIM_PATHS {
        let writers = SpeakerPlay::WRITERS;
        bus.subscribe_from(
            SpeakerPlay::TOPIC,
            "sim_speaker",
            SpeakerPlay::TYPE,
            writers,
        )?
    } else {
        bus.subscribe_typed(SpeakerPlay::TOPIC, "sim_speaker", SpeakerPlay::TYPE)?
    };
    let mut tells =
        bus.publisher_declared(SpeakerPlayed::TOPIC, &SpeakerPlayed::declaration(), "sound")?;
    tells.stamp_monotonic_clock();
    let mut speaker = Speaker::default();
    loop {
        take(&mut plays, &mut speaker.player)?;
        let now_us = bus.now().monotonic_us;
        for stretch in speaker.step(now_us) {
            tells.publish_json(now_us, &stretch)?;
        }
    }
}

/// What has come by now, waiting a moment for the first.
fn take(plays: &mut Subscriber, player: &mut Player) -> io::Result<()> {
    let mut wait = Duration::from_millis(2);
    while let Some(message) = plays.recv(wait)? {
        wait = Duration::ZERO;
        match SpeakerPlay::split(&message.payload) {
            Ok((play, sound)) => {
                let samples = sound.chunks_exact(2);
                let samples = samples.map(|two| i16::from_le_bytes([two[0], two[1]]));
                player.take(play, samples.collect());
            }
            Err(why) => eprintln!("pai-sim: {}: not played: {why}", SpeakerPlay::TOPIC),
        }
    }
    Ok(())
}

/// The player, and up to when it has been given sound.
#[derive(Default)]
struct Speaker {
    player: Player,
    given_us: u64,
}

impl Speaker {
    /// Up to `now_us`: what has sounded since the last step.
    fn step(&mut self, now_us: u64) -> Vec<SpeakerPlayed> {
        if now_us.abs_diff(self.given_us) > SET_US {
            self.given_us = now_us;
        }
        let mut block = [0; BLOCK];
        while self.given_us < now_us + AHEAD_US {
            self.player.fill(&mut block);
            self.player.given(BLOCK, self.given_us);
            self.given_us += BLOCK_US;
        }
        let queued = (self.given_us - now_us) * RATE / 1_000_000;
        self.player.sounded(queued as usize, now_us)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::PlayedEnd;

    fn play(of: &str, from: u64, last: bool, before: Option<&str>) -> SpeakerPlay {
        SpeakerPlay {
            of: Some(of.into()),
            from,
            before: before.map(str::to_owned),
            last,
            drop: false,
        }
    }

    /// A story of a second gives way to a call of 200 ms in its middle, and goes on where it stood.
    #[test]
    fn a_call_sounds_between_and_the_story_goes_on() {
        let mut speaker = Speaker::default();
        let (mut now_us, mut told) = (50_000_000, Vec::new());
        speaker
            .player
            .take(play("story", 0, false, None), vec![800; 12_000]);
        for step in 0..150 {
            if step == 50 {
                let call = play("eggs", 0, true, Some("story"));
                speaker.player.take(call, vec![800; 4_800]);
                let rest = play("story", 12_000, true, None);
                speaker.player.take(rest, vec![800; 12_000]);
            }
            told.extend(speaker.step(now_us));
            now_us += 10_000;
        }
        let of = |name: &str| -> Vec<&SpeakerPlayed> {
            let its = told.iter().filter(|one| one.of.as_deref() == Some(name));
            its.collect()
        };
        let (story, eggs) = (of("story"), of("eggs"));
        assert_eq!(story.last().unwrap().ended, Some(PlayedEnd::Whole));
        assert_eq!(eggs.last().unwrap().ended, Some(PlayedEnd::Whole));
        assert_eq!(story.last().unwrap().to, 24_000);
        assert_eq!(eggs.last().unwrap().to, 4_800);
        let sounded = story.iter().filter(|one| one.to > one.from);
        let sounded: Vec<_> = sounded.collect();
        assert!(sounded.windows(2).all(|two| two[0].to == two[1].from));
        let (begins, ends) = (eggs[0].start_us, eggs.last().unwrap().end_us);
        assert!(
            sounded
                .iter()
                .all(|one| one.end_us <= begins || one.start_us >= ends),
            "one at a time"
        );
        assert!(sounded[0].start_us >= 50_000_000 && sounded[0].start_us <= 50_020_000);
    }

    /// The scene's clock stands before its beginning, and may be set far on: nothing piles up.
    #[test]
    fn a_clock_that_is_set_plays_nothing_meanwhile() {
        let mut speaker = Speaker::default();
        assert!(speaker.step(1).is_empty() && speaker.step(1).is_empty());
        assert!(speaker.step(9_000_000_000).is_empty());
        assert_eq!(speaker.given_us, 9_000_020_000);
    }

    #[test]
    fn a_line_hums_as_long_as_its_letters() {
        let mut bytes = 0;
        let mut out = |piece: &[u8]| {
            bytes += piece.len();
            Ok(())
        };
        Hum.speak("Tea is ready", &mut out).unwrap();
        assert_eq!(bytes, 2 * 12 * 1_680);
    }
}
