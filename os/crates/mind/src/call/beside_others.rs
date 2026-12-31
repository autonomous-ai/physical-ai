//! Whose words they are in a line that others speak on in is asked as often as the reader reports, about once a second, a new word or none
//! ([`crate::for_me::caller_words`]). That nobody there called the lamp holds for as long as the words and the voices are the same, and
//! isn't asked again: in an hour among people 90 of 133 such questions were that one once more, and none had another answer
//! (#13331, 31 December). Somebody who called and may go on is asked about each time, as they may have finished meanwhile: three times in
//! three days the very same words were a whole call the next time.
use crate::for_me::Theirs;
use pai_msgs::{HearingLine, NameInLine};

/// The words of the newest question, and whether it is known that nobody called in them. Others speak on in one line at a time.
#[derive(Default)]
pub(super) struct BesideOthers {
    asked: Option<(String, Option<String>, Option<NameInLine>)>,
    until_us: Option<u64>,
    nobody: bool,
}

impl BesideOthers {
    /// Whether it is known that nobody called in `heard`: just these words, with these voices, had that answer. Else it is to be
    /// asked, and [`Self::answered`] is told what came of it.
    pub(super) fn nobody_called(&mut self, heard: &HearingLine) -> bool {
        let ask = (heard.line.clone(), heard.words.clone(), heard.name_in_line);
        if self.asked.as_ref() != Some(&ask) {
            self.nobody = false;
        }
        self.asked = Some(ask);
        self.until_us = heard.until_us;
        self.nobody
    }

    /// What the model said of `line` as it stood at `until_us`. A lost answer is none.
    pub(super) fn answered(&mut self, line: &str, until_us: u64, said: Option<&Theirs>) {
        let of_it = self.asked.as_ref().is_some_and(|(asked, ..)| asked == line)
            && self.until_us == Some(until_us);
        self.nobody = of_it && said == Some(&Theirs::Nobodys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(line: &str, words: &str, until_us: u64) -> HearingLine {
        let line = serde_json::json!({"line": line, "final": false, "called": {"open": false}, "start_us": 1,
            "until_us": until_us, "since_name": true, "words": words, "name_in_line": {"word": 1}});
        serde_json::from_value(line).unwrap()
    }

    #[test]
    fn that_nobody_called_is_asked_once_of_the_same_words() {
        let mut beside = BesideOthers::default();
        let line = heard("l-1", "the lamp by the door", 7);
        assert!(!beside.nobody_called(&line));
        beside.answered("l-1", 7, Some(&Theirs::Nobodys));
        for _ in 0..60 {
            assert!(beside.nobody_called(&line));
        }
        // A new word, a voice known better, another line: each is news.
        let mut known = line.clone();
        known.name_in_line.as_mut().unwrap().after_other = Some(true);
        for news in [
            heard("l-1", "the lamp by the door is", 9),
            known,
            heard("l-2", "the lamp by the door", 7),
        ] {
            assert!(!beside.nobody_called(&news));
            assert!(!beside.nobody_called(&news), "no answer yet");
            assert!(!beside.nobody_called(&line));
            beside.answered("l-1", 7, Some(&Theirs::Nobodys));
            assert!(beside.nobody_called(&line));
        }
    }

    /// Whoever called may have finished by the next time, and a lost answer or one to older words says nothing of these.
    #[test]
    fn whoever_may_go_on_is_asked_about_again() {
        let mut beside = BesideOthers::default();
        let line = heard("l-1", "Hey Lamp, who painted the", 7);
        for (until_us, said) in [
            (7, Some(Theirs::MayGoOn)),
            (7, Some(Theirs::Whole(0, 5))),
            (7, None),
            (3, Some(Theirs::Nobodys)),
        ] {
            assert!(!beside.nobody_called(&line));
            beside.answered("l-1", until_us, said.as_ref());
            assert!(!beside.nobody_called(&line), "{said:?}");
        }
    }
}
