//! The sound of the lamp's own few lines, kept for when no voice can be asked: what it says when it has no
//! answer (`pai_msgs::trouble`), and the line with a place to turn (`docs/hear-and-speak.md`).
//!
//! They are made in the lamp's own voice and language while its service answers, part by part as an ask is
//! cut, so a kept part and one made now are the same words. Which lines there are is said by whoever runs
//! this; an ask whose words are kept is said from here, whoever asks it.
use crate::{
    cut::Cut,
    service::Service,
    voices::{begin, whole},
};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::PathBuf,
    sync::{Arc, atomic::AtomicUsize},
};

/// The folder they are kept in, each as S16LE under its words and its voice.
#[derive(Clone, Debug)]
pub struct Keep(PathBuf);

/// The words' own name, whatever stood around them: before more words a part ends with a space, alone it doesn't.
fn of_words(words: &str) -> String {
    short(words.trim())
}

fn short(of: &str) -> String {
    let digest = Sha256::digest(of.as_bytes());
    digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Keep {
    pub fn at(folder: PathBuf) -> Self {
        Self(folder)
    }

    fn file(&self, words: &str, voice: &Service) -> PathBuf {
        self.0.join(format!(
            "{}-{}.s16",
            of_words(words),
            short(&voice.sounds_as())
        ))
    }

    /// The sound of `words` as `voice` says them.
    pub fn sound(&self, words: &str, voice: &Service) -> Option<Vec<i16>> {
        samples(&fs::read(self.file(words, voice)).ok()?)
    }

    /// The sound of `words` in any voice: the lamp's from before another was chosen is better than none.
    pub fn any(&self, words: &str) -> Option<Vec<i16>> {
        let made = self.made(words).into_iter();
        made.filter_map(|file| fs::read(file).ok())
            .find_map(|bytes| samples(&bytes))
    }

    fn made(&self, words: &str) -> Vec<PathBuf> {
        let name = format!("{}-", of_words(words));
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        files
            .filter(|file| {
                let file = file.file_name();
                file.to_str()
                    .is_some_and(|file| file.starts_with(&name) && file.ends_with(".s16"))
            })
            .map(|file| file.path())
            .collect()
    }

    /// Keeps `sound` in place of any other voice's of the same words.
    fn put(&self, words: &str, voice: &Service, sound: &[i16]) -> io::Result<()> {
        let file = self.file(words, voice);
        let bytes: Vec<u8> = sound.iter().flat_map(|one| one.to_le_bytes()).collect();
        let half = file.with_extension("half");
        fs::write(&half, bytes)?;
        fs::rename(&half, &file)?;
        for old in self.made(words) {
            if old != file {
                fs::remove_file(old)?;
            }
        }
        Ok(())
    }

    /// Makes what is missing of `lines` in the first of `voices` that can. It ends at the first part none
    /// of them can make.
    pub async fn make(self, lines: Vec<String>, voices: Arc<Vec<Arc<Service>>>) {
        for words in lines.iter().flat_map(|line| parts(line)) {
            if voices.iter().any(|voice| self.file(&words, voice).exists()) {
                continue;
            }
            let speaks = AtomicUsize::new(0);
            let made = match begin(&voices, &speaks, &words, &|_| ()).await {
                Ok((voice, sound, next)) => match whole((sound, next)).await {
                    Ok(sound) => Ok((voice, sound)),
                    Err(why) => {
                        voice.failed(why);
                        Err(why)
                    }
                },
                Err(why) => Err(why),
            };
            let kept = match made {
                Ok((voice, sound)) if !sound.is_empty() => self
                    .put(&words, &voice, &sound)
                    .map_err(|why| why.to_string()),
                Ok(_) => Err("no sound".to_owned()),
                Err(why) => Err(format!("{why:?}")),
            };
            if let Err(why) = kept {
                eprintln!("pai-speak: a line for a time with no voice isn't kept yet ({why})");
                return;
            }
        }
    }
}

/// `line` as an ask of it is cut.
pub fn parts(line: &str) -> Vec<String> {
    let mut cut = Cut::default();
    let mut parts = cut.words(line);
    parts.extend(cut.rest());
    parts.into_iter().map(|part| part.words).collect()
}

fn samples(bytes: &[u8]) -> Option<Vec<i16>> {
    let whole = !bytes.is_empty() && bytes.len().is_multiple_of(2);
    whole.then(|| {
        let two = bytes.chunks_exact(2);
        two.map(|two| i16::from_le_bytes([two[0], two[1]]))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::{of_words, parts};
    use pai_msgs::{RING_REMINDER_DUE, RING_TIMER_DONE, word_for_word};

    /// A timer that ends with no internet is told by its beginning, which is kept: it is a part of its own, whatever
    /// the person called the timer.
    #[test]
    fn what_a_timer_and_a_reminder_begin_with_is_a_kept_part_in_every_language() {
        for language in ["en", "vi", "ja", "zh", "ko", "fr", "da", "es"] {
            let kept = word_for_word::all(language).flat_map(parts);
            let kept: Vec<String> = kept.map(|part| of_words(&part)).collect();
            for begins in [RING_TIMER_DONE, RING_REMINDER_DUE] {
                for theirs in ["", " pasta", " call Ana about the big table"] {
                    let line = format!("{begins}{theirs}");
                    let said = parts(&word_for_word::in_language(&line, language));
                    assert!(kept.contains(&of_words(&said[0])), "{language}: {said:?}");
                }
            }
        }
    }
}
