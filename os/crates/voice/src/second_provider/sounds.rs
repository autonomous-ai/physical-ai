//! How the voice says a marked phrase (`WordMark::voice`, contract 0.221): the act's own words, such
//! as `whispers`, stand in square brackets before the phrase in what the speech service is asked for,
//! and nowhere else. The words the lamp tells, keeps and compares stay clean. A sentence is asked for
//! by itself, so a sound ends with its own; a voice that takes no such words leaves them out
//! (`net::tts::told`).
use super::agent_reply::Pieces;
use crate::say::tts_cache::{as_written, pieces};
use pai_msgs::WordMark;

/// The sounds of one answer, whose pieces are cut one after another.
#[derive(Default)]
pub(super) struct Sounds {
    /// Each with how many of the answer's characters come before its phrase.
    marks: Vec<(usize, String)>,
    /// How many characters the pieces so far had.
    cut: usize,
}

impl Sounds {
    /// A mark, told before the words it stands in.
    pub(super) fn mark(&mut self, mark: &WordMark) {
        if mark.check().is_ok()
            && let Some(voice) = &mark.voice
        {
            self.marks.push((mark.at as usize, voice.clone()));
        }
    }

    /// `piece`, the answer's next, as the voice is asked for it.
    pub(super) fn asked(&mut self, piece: &str) -> String {
        let begins = self.cut;
        self.cut += piece.chars().count();
        let mut asked = String::with_capacity(piece.len());
        for (nth, c) in piece.chars().enumerate() {
            for (_, voice) in self.marks.iter().filter(|(at, _)| *at == begins + nth) {
                asked.push_str(&format!("[{voice}] "));
            }
            asked.push(c);
        }
        asked
    }
}

/// A part of an exact line: the line's own words, and those the voice is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub words: String,
    pub asked: String,
}

/// An exact line's `text` in the parts the voice is asked for, one after another: each sentence with a
/// sound apart, what stands between them together, and either cut where a long line is. None when none
/// of its `marks` has a sound.
pub(crate) fn parts(text: &str, marks: &[WordMark]) -> Option<Vec<Part>> {
    let mut sounds = Sounds::default();
    marks.iter().for_each(|mark| sounds.mark(mark));
    if sounds.marks.is_empty() {
        return None;
    }
    let mut cutter = Pieces::default();
    let cut = text.chars().map(Some).chain([None]);
    let mut parts: Vec<(bool, String)> = Vec::new();
    for sentence in cut.filter_map(|next| cutter.push(next).ok().flatten()) {
        let voiced = sounds.asked(&sentence) != sentence;
        match parts.last_mut() {
            Some((false, last)) if !voiced => last.push_str(&sentence),
            _ => parts.push((voiced, sentence)),
        }
    }
    if !parts.iter().any(|(voiced, _)| *voiced) {
        return None;
    }
    sounds.cut = 0;
    let cut = (parts.iter()).flat_map(|(_, part)| as_written(part, &pieces(part)));
    let told = cut.map(|words| Part {
        asked: sounds.asked(&words),
        words,
    });
    Some(told.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(at: u32, voice: Option<&str>) -> WordMark {
        WordMark {
            id: format!("m{at}"),
            at,
            voice: voice.map(str::to_owned),
            holds: false,
        }
    }

    /// The sound stands before its phrase, in its own sentence alone, wherever the pieces are cut.
    #[test]
    fn a_sound_stands_before_its_phrase_and_ends_with_its_sentence() {
        let mut sounds = Sounds::default();
        sounds.mark(&mark(0, None));
        sounds.mark(&mark(9, Some("whispers")));
        // Its mark comes before its words, not before the answer.
        assert_eq!(sounds.asked("Lean in. "), "Lean in. ");
        sounds.mark(&mark(34, Some("yawning, sleepy")));
        assert_eq!(
            sounds.asked("Well, é a secret. "),
            "[whispers] Well, é a secret. "
        );
        assert_eq!(
            sounds.asked("Oh, so late."),
            "Oh, so [yawning, sleepy] late."
        );
    }

    #[test]
    fn an_exact_lines_sentence_with_a_sound_is_asked_apart() {
        let text = "Hi! Come here. I have a secret. Your cat sleeps. All day.";
        let parts = |marks: &[WordMark]| {
            let parts = super::parts(text, marks)?;
            let words: String = parts.iter().map(|part| part.words.as_str()).collect();
            assert_eq!(words, text);
            Some(parts.into_iter().map(|part| part.asked).collect::<Vec<_>>())
        };
        assert_eq!(parts(&[]), None);
        assert_eq!(parts(&[mark(0, None)]), None);
        assert_eq!(parts(&[mark(900, Some("whispers"))]), None);
        assert_eq!(
            parts(&[mark(15, Some("whispers"))]).unwrap(),
            [
                "Hi! Come here. ",
                "[whispers] I have a secret. ",
                "Your cat sleeps. All day."
            ]
        );
        // Words nobody may put in brackets are no sound.
        assert_eq!(parts(&[mark(0, Some("a] b"))]), None);
    }
}
