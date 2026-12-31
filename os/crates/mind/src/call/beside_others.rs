//! Whoever called the lamp while others speak on is asked about as often as the reader reports, about once a second, a new word or none
//! ([`crate::for_me::caller_words`]). In an hour among people 113 of 133 such questions were of the very words asked about just before, and
//! somebody who had said "Hey Lamp" and no more waited 29.5 s for the fifteenth answer to them (#13331, 31 December). What hasn't changed
//! isn't asked again here: it has the answer it had. A call and no more is whole once it is all they said the next time as well.
use crate::for_me::{NoAnswer, Theirs};
use pai_msgs::{HearingLine, NameInLine};

/// The newest question of the line that others speak on in. There is one such line at a time.
#[derive(Default)]
pub(super) struct BesideOthers {
    line: String,
    until_us: Option<u64>,
    words: Option<String>,
    name: Option<NameInLine>,
    said: Option<Theirs>,
    /// The call, as the last answer of this line had it, if they had said no more than that.
    called: Option<String>,
}

impl BesideOthers {
    /// The answer to `heard` where it is known: these very words were asked about, with the voices known as they are now. Else it is to
    /// be asked, and [`Self::answered`] says what came of it.
    pub(super) fn known(&mut self, heard: &HearingLine) -> Option<Option<(u16, u16)>> {
        let same =
            self.line == heard.line && self.words == heard.words && self.name == heard.name_in_line;
        if let Some(said) = self.said.clone().filter(|_| same) {
            self.until_us = heard.until_us;
            return Some(self.whole(said));
        }
        let called = (self.called.take()).filter(|_| self.line == heard.line);
        *self = Self {
            line: heard.line.clone(),
            until_us: heard.until_us,
            words: heard.words.clone(),
            name: heard.name_in_line,
            said: None,
            called,
        };
        None
    }

    /// What the model said of `line` as it stood at `until_us`: which words are theirs, once they have finished.
    pub(super) fn answered(
        &mut self,
        line: &str,
        until_us: u64,
        said: Result<Theirs, NoAnswer>,
    ) -> Result<Option<(u16, u16)>, NoAnswer> {
        let said = said?;
        if self.line != line || self.until_us != Some(until_us) {
            return Ok(said.whole);
        }
        self.said = Some(said.clone());
        Ok(self.whole(said))
    }

    fn whole(&mut self, said: Theirs) -> Option<(u16, u16)> {
        let (range, called) = said.called.unzip();
        let again = called.is_some() && self.called == called;
        self.called = called;
        said.whole.or(range.filter(|_| again))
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

    fn called(words: &str) -> Theirs {
        Theirs {
            whole: None,
            called: Some(((0, 2), words.to_owned())),
        }
    }

    /// "Hey Lamp", and others talk on: the first time it may still go on, the next time it is a whole call. Nobody is asked twice.
    #[test]
    fn a_call_and_no_more_is_whole_as_it_comes_once_more() {
        let mut beside = BesideOthers::default();
        let line = heard("l-1", "Hey Lamp.", 7);
        assert_eq!(beside.known(&line), None);
        assert_eq!(beside.answered("l-1", 7, Ok(called("hey lamp"))), Ok(None));
        assert_eq!(beside.known(&line), Some(Some((0, 2))));
        // So too where others' words came behind it: those are new, so it is asked.
        let mut beside = BesideOthers::default();
        assert_eq!(beside.known(&line), None);
        assert_eq!(beside.answered("l-1", 7, Ok(called("hey lamp"))), Ok(None));
        let more = heard("l-1", "Hey Lamp. The blue one, Tom.", 9);
        assert_eq!(beside.known(&more), None);
        let answer = beside.answered("l-1", 9, Ok(called("hey lamp")));
        assert_eq!(answer, Ok(Some((0, 2))));
    }

    /// They go on behind their call, or it is another line's: it isn't the same call once more.
    #[test]
    fn a_call_that_goes_on_is_not_ended() {
        for (line, words, said) in [
            ("l-1", "Hey Lamp, what's", Theirs::default()),
            ("l-2", "Hey Lamp.", called("hey lamp")),
        ] {
            let mut beside = BesideOthers::default();
            assert_eq!(beside.known(&heard("l-1", "Hey Lamp.", 7)), None);
            assert_eq!(beside.answered("l-1", 7, Ok(called("hey lamp"))), Ok(None));
            assert_eq!(beside.known(&heard(line, words, 9)), None);
            assert_eq!(beside.answered(line, 9, Ok(said)), Ok(None), "{words}");
        }
    }

    /// Half a request has the answer it had, however often it comes. A lost answer is none: it is asked again. So is one with the
    /// voices better known.
    #[test]
    fn the_same_words_are_asked_about_once() {
        let mut beside = BesideOthers::default();
        let mut line = heard("l-1", "Hey Lamp, who painted the", 7);
        assert_eq!(beside.known(&line), None);
        let lost = NoAnswer("cut".into());
        assert_eq!(beside.answered("l-1", 7, Err(lost.clone())), Err(lost));
        assert_eq!(beside.known(&line), None);
        assert_eq!(beside.answered("l-1", 7, Ok(Theirs::default())), Ok(None));
        for _ in 0..15 {
            assert_eq!(beside.known(&line), Some(None));
        }
        line.name_in_line.as_mut().unwrap().after_other = Some(true);
        assert_eq!(beside.known(&line), None);
        let whole = Theirs {
            whole: Some((0, 5)),
            called: None,
        };
        assert_eq!(beside.answered("l-1", 7, Ok(whole)), Ok(Some((0, 5))));
        assert_eq!(beside.known(&line), Some(Some((0, 5))));
        // An answer to words from before says nothing of these.
        assert_eq!(beside.answered("l-1", 3, Ok(called("hey lamp"))), Ok(None));
        assert_eq!(beside.known(&line), Some(Some((0, 5))));
    }
}
