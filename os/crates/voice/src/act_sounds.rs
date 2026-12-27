//! What the acts of the library say themselves (contract 0.256), rendered before an act is asked for, so
//! that a sound begins with its move. `act/library` has the words of every act's file; a thread of the
//! voice's own ([`spawn`]) keeps one clip for each ([`DIR`]), in the voice the lamp speaks in, as the
//! reminders' are kept ([`crate::ring_clips`]). One whose act is gone, or that another voice said, goes
//! with it.
//!
//! An act's sound is asked on `voice/say` with `act` ([`ActSound`]): it begins at once or not at all.
//! The words go to the voice as the file has them, tags and all, and are told without them.
use crate::ring_clips::{Ahead, Clips};
use pai_msgs::{ActLibrary, ActNow};
use std::{io, time::Instant};

/// Where the clips are kept: the voice's own state (root's, 0700), under the folder a factory reset wipes,
/// as the reminders' are ([`crate::ring_clips::DIR`]): an act of the person's own may have their words.
pub const DIR: &str = "/var/lib/pai/voice/schedule-delivery/act-sounds";

/// How an act's sound is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActSound {
    /// It begins with a move, so it is said only if its clip is there already.
    pub made_only: bool,
}

/// The words every act says, each once.
fn words(library: &ActLibrary) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for said in library.acts.iter().flat_map(|act| &act.says) {
        let said = said.trim();
        if !words.iter().any(|have| have == said) {
            words.push(said.to_owned());
        }
    }
    words
}

/// Keeps the clips on a thread of its own while the voice runs; with no speech service, none.
pub fn spawn(bus: &pai_bus::Bus) -> io::Result<()> {
    let Some(cache) = crate::say::tts_cache::built_from_environment() else {
        return Ok(());
    };
    let mut told = crate::second_provider::net::key_terms::subscribe(bus, "voice_act_sounds")?;
    let mut ahead = Ahead::new(Clips::of_acts(), cache, "what an act says");
    std::thread::Builder::new()
        .name("act-sounds".into())
        .spawn(move || {
            let (mut done, mut retry_at) = (None, Instant::now());
            loop {
                let library = match told.recv(ActNow::EVERY) {
                    Ok(Some(message)) => message.parse::<ActLibrary>().ok(),
                    Ok(None) => continue,
                    Err(_) => {
                        std::thread::sleep(ActNow::EVERY);
                        continue;
                    }
                };
                let Some(library) = library.filter(|library| library.check().is_ok()) else {
                    continue;
                };
                let now = Some(words(&library));
                if done == now || Instant::now() < retry_at {
                    continue;
                }
                match ahead.pass(now.as_deref().unwrap_or_default()) {
                    Some(wait) => retry_at = Instant::now() + wait,
                    None => done = now,
                }
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::say::tts_cache::{Render, TtsCache};
    use std::sync::{Arc, Mutex};

    /// Each act's words are rendered once, as its file has them, and kept while an act has them; words
    /// the voice can't say hold up no others.
    #[test]
    fn what_the_acts_say_is_made_once_and_kept() {
        let dir = std::env::temp_dir().join(format!("lamp-act-sounds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let act = |name: &str, says: &[&str]| pai_msgs::NamedAct {
            needs: Vec::new(),
            name: name.into(),
            line: "It does.".into(),
            digest: "0a".repeat(32),
            open: false,
            voice: None,
            voice_only: false,
            says: says.iter().map(|&said| said.to_owned()).collect(),
            reflex: false,
        };
        let library = ActLibrary {
            available: None,
            acts: vec![
                act("sigh", &["[sighs]"]),
                act("cat", &["[sleepy, soft] Mrrrow?", "[purring] Prrrr."]),
                act("kitten", &["[sleepy, soft] Mrrrow?"]),
            ],
        };
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        let render: Render = Box::new(move |text: &str| {
            seen.lock().unwrap().push(text.to_owned());
            match text {
                "[sighs]" => Err("nothing to say".into()),
                _ => Ok(vec![7; 480]),
            }
        });
        let cache = || {
            TtsCache::new(
                dir.join("unused"),
                "Rachel",
                "m",
                "en",
                Box::new(|_| Err("off".into())),
            )
        };
        let made = TtsCache::new(dir.join("unused"), "Rachel", "m", "en", render);
        let mut ahead = Ahead::new(Clips::new(&dir), made, "what an act says");
        let words = words(&library);
        assert_eq!(
            words,
            ["[sighs]", "[sleepy, soft] Mrrrow?", "[purring] Prrrr."]
        );
        assert!(ahead.pass(&words).is_some());
        // The one that failed goes last now, and what is there is made no second time.
        assert!(ahead.pass(&words).is_some());
        assert!(ahead.pass(&words).is_some());
        assert_eq!(
            *asked.lock().unwrap(),
            [
                "[sighs]",
                "[sleepy, soft] Mrrrow?",
                "[purring] Prrrr.",
                "[sighs]",
                "[sighs]"
            ]
        );
        let kept = |words: &str| Clips::new(&dir).kept(&cache(), words).is_some();
        assert!(kept("[sleepy, soft] Mrrrow?") && kept("[purring] Prrrr.") && !kept("[sighs]"));
        // The act is gone, and its sound with it.
        assert_eq!(ahead.pass(&words[1..2]), None);
        assert!(kept("[sleepy, soft] Mrrrow?") && !kept("[purring] Prrrr."));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
