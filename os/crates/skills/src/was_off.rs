//! What a person had turned off that is no skill any more (U2 of #13330). Some of the lamp's own skills went, and what
//! they did is the thinking's to choose now: it greets who comes back, or answers a hand on its head. It reads no list of
//! skills turned off, so whoever had turned such a one off would get it again, and find no switch for it.
//!
//! So each of them is asked of the lamp from then on, once, as the person would say it: memory keeps it as the room's wish
//! ([`pai_msgs::memory_asked`]), the talk and the thinking are told it, and "you can do that again" takes it back. The list
//! itself stays as it is, for a lamp that goes back to a build with those skills.
use pai_msgs::memory_asked::Keep;
use std::path::Path;

/// The skills that every lamp had and that went into the thinking, each with what its being off asks of the lamp.
const ASKS: [(&str, &str); 5] = [
    ("head-pat", "Don't respond when somebody strokes your head."),
    (
        "head-pat-wiggle",
        "Don't wiggle when a hand lets go of your head.",
    ),
    (
        "music-sway",
        "Don't sway to music that plays in the room, unless somebody asks you to dance.",
    ),
    (
        "watch-you-leave",
        "Don't turn after somebody who gets up and leaves.",
    ),
    (
        "welcome-back",
        "Don't be the first to say hello when somebody comes back to the desk.",
    ),
];

/// The skills whose wish memory has, one a line, beside [`crate::OFF_FILE`]. Only [`carry`] writes it: the engine writes
/// [`crate::CARRIED_FILE`] in the same seconds, and one of two would lose what the other had just added (Reviewer 4 on #13331).
const ASKED_FILE: &str = "asked";

/// The wishes that memory hasn't got yet, by the files in `dir`: the skill's name, and the words.
fn left(dir: &Path) -> std::io::Result<Vec<(&'static str, &'static str)>> {
    let off = crate::read_names(&dir.join(crate::OFF_FILE))?;
    let asked = crate::read_names(&dir.join(ASKED_FILE))?;
    Ok(ASKS
        .into_iter()
        .filter(|(name, _)| off.contains(*name) && !asked.contains(*name))
        .collect())
}

/// Asks memory for each that is left, by `keeps`, and notes the ones it has. The first that fails ends it: the rest
/// is left for the next time, and one whose answer was lost is the same wish to memory when it is asked again.
pub fn carry(
    dir: &Path,
    now_unix_ms: u64,
    mut keeps: impl FnMut(&Keep) -> std::io::Result<()>,
) -> std::io::Result<Vec<&'static str>> {
    let mut asked = Vec::new();
    for (name, words) in left(dir)? {
        let Some(ask) = ask(words, now_unix_ms) else {
            continue;
        };
        keeps(&ask)?;
        kept(dir, name)?;
        asked.push(name);
    }
    Ok(asked)
}

/// `words` as memory is asked to keep them: the room's, as nobody can tell any more who turned the skill off.
fn ask(words: &str, now_unix_ms: u64) -> Option<Keep> {
    Keep::of(None, now_unix_ms, words).ok()
}

/// Memory has the wish of `name`: it is never asked again, so one that is taken back stays so.
fn kept(dir: &Path, name: &str) -> std::io::Result<()> {
    let file = dir.join(ASKED_FILE);
    let mut asked = crate::read_names(&file)?;
    asked.insert(name.to_owned());
    crate::keep_names(&file, &asked)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only what was off, each once: one that memory has isn't asked again, also after it was taken back. What went into
    /// another skill is that one's (`posture`), and the list of what is off stays. Memory away, it is asked the next time.
    #[test]
    fn what_was_off_and_is_no_skill_is_asked_once() {
        let dir = tempfile::tempdir().unwrap();
        assert!(left(dir.path()).unwrap().is_empty());
        let off = "sit-back\nwelcome-back\nhead-pat\n";
        std::fs::write(dir.path().join(crate::OFF_FILE), off).unwrap();
        let away = |_: &Keep| Err(std::io::ErrorKind::TimedOut.into());
        assert!(carry(dir.path(), 1, away).is_err());
        let mut asked = Vec::new();
        let mut only_the_first = |ask: &Keep| {
            asked.push(ask.text.clone());
            match asked.len() {
                1 => Ok(()),
                _ => Err(std::io::ErrorKind::TimedOut.into()),
            }
        };
        assert!(carry(dir.path(), 1, &mut only_the_first).is_err());
        assert_eq!(asked.len(), 2);
        assert_eq!(carry(dir.path(), 1, |_| Ok(())).unwrap(), ["welcome-back"]);
        assert!(carry(dir.path(), 1, |_| Ok(())).unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.path().join(crate::OFF_FILE)).unwrap(),
            off
        );
        assert!(!dir.path().join(crate::CARRIED_FILE).exists());
    }

    /// Each fits memory whole, and none is still a skill of the lamp's.
    #[test]
    fn each_wish_is_one_that_memory_takes_whole() {
        let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
        assert!(skills.join("posture").is_dir());
        for (name, words) in ASKS {
            let ask = ask(words, 1).unwrap();
            assert!(
                ask.check().is_ok() && ask.fits() && ask.person.is_none(),
                "{name}"
            );
            assert_eq!(ask.text, words);
            assert!(!skills.join(name).exists(), "{name}");
        }
    }
}
