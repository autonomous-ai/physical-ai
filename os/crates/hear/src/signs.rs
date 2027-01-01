//! At which word of a line something like the lamp's name sounded, however unsure that was (contract 0.622). Whoever judges a line by
//! its words can't tell which of them is "1100 ms after its start".
use crate::words::Word;
use pai_msgs::{NameHeard, NameInLine};

/// One hearing of something like the name.
struct Sign {
    /// Which ([`NameHeard::hearing`]).
    hearing: u64,
    began_us: u64,
    score: f32,
}

/// Those of the lines that may still be told.
#[derive(Default)]
pub(crate) struct Signs(Vec<Sign>);

/// When a line's sound begins, and when it was last spoken in; none while it is open.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lasted {
    pub began_us: u64,
    pub ended_us: Option<u64>,
}

impl Lasted {
    fn has(self, at_us: u64) -> bool {
        at_us >= self.began_us && self.ended_us.is_none_or(|ended_us| at_us <= ended_us)
    }
}

impl Signs {
    /// A hearing is told from its first sign on, and again as it gets surer: as the mind has it, it is dated from when it began, and once it is
    /// surely the name, from when it became that.
    pub fn heard(&mut self, heard: NameHeard, sent_us: u64) {
        let new = Sign {
            hearing: heard.hearing,
            began_us: heard.began_us(sent_us),
            score: heard.score,
        };
        let known =
            (self.0.iter_mut()).find(|sign| new.hearing != 0 && sign.hearing == new.hearing);
        match known {
            // A closer look has turned it down.
            _ if new.score == 0.0 => {
                self.0
                    .retain(|sign| new.hearing == 0 || sign.hearing != new.hearing);
            }
            Some(sign) if sign.score < NameHeard::ITS_NAME && new.score >= NameHeard::ITS_NAME => {
                *sign = new;
            }
            Some(sign) => sign.score = sign.score.max(new.score),
            None => self.0.push(new),
        }
    }

    /// None of a line whose sound began before `since_us` is asked for any more.
    pub fn only_since(&mut self, since_us: u64) {
        self.0
            .retain(|sign| NameHeard::opens(sign.began_us, since_us));
    }

    /// The word of the line `of`, told with the words `each`, at which its surest hearing was: the first that wasn't over by then. One heard
    /// just before the line is the line's, unless it was in one of `others`.
    pub fn word(&self, of: Lasted, others: &[Lasted], each: &[Word]) -> Option<NameInLine> {
        let its = |sign: &&Sign| {
            let at_us = sign.began_us;
            let before = at_us < of.began_us
                && NameHeard::opens(at_us, of.began_us)
                && !others.iter().any(|other| other.has(at_us));
            before || of.has(at_us)
        };
        let sign = (self.0.iter().filter(its)).reduce(|best, next| {
            if next.score > best.score { next } else { best }
        })?;
        let at = sign.began_us.saturating_sub(of.began_us) as f64 / 1_000_000.0;
        let word = each.iter().position(|word| word.to >= at)?;
        Some(NameInLine {
            word: u16::try_from(word).ok()?,
            before_other: None,
            after_other: None,
            after_words: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    fn heard(hearing: u64, began_us: u64, score: f32) -> (NameHeard, u64) {
        let name = NameHeard {
            hearing,
            score,
            ago_ms: 200,
            rising: false,
            greeted: None,
        };
        (name, began_us + 200_000)
    }

    /// "Helen, turn the light down", a word each half second.
    fn words() -> Vec<Word> {
        let words = "Helen, turn the light down".split_whitespace();
        (words.zip([0.3, 0.8, 1.3, 1.8, 2.3]))
            .map(|(word, from)| Word {
                word: word.to_owned(),
                from,
                to: from + 0.4,
            })
            .collect()
    }

    fn word(signs: &Signs, of: Lasted, others: &[Lasted]) -> Option<u16> {
        signs.word(of, others, &words()).map(|name| name.word)
    }

    #[test]
    fn a_sign_however_weak_has_its_word() {
        let open = Lasted {
            began_us: 10 * S,
            ended_us: None,
        };
        // From before the line's first sound to behind its last word.
        for (at_us, at) in [
            (9 * S, Some(0)),
            (10 * S + 500_000, Some(0)),
            (11 * S, Some(1)),
            (12 * S + 500_000, Some(4)),
            (13 * S, None),
            (8 * S, None),
        ] {
            let mut signs = Signs::default();
            let (name, sent_us) = heard(at_us, at_us, 0.5);
            signs.heard(name, sent_us);
            assert_eq!(word(&signs, open, &[]), at, "{at_us}");
        }
        assert_eq!(word(&Signs::default(), open, &[]), None);
    }

    #[test]
    fn the_surest_counts_and_one_turned_down_does_not() {
        let open = Lasted {
            began_us: 10 * S,
            ended_us: None,
        };
        let mut signs = Signs::default();
        for (hearing, at_us, score, at) in [
            (1, 10 * S + 500_000, 0.5, 0),
            (2, 11 * S + 500_000, 0.7, 2),
            // Told again, it gets surer and stays where it began.
            (1, 11 * S, 0.8, 0),
            // Surely the name now, it is where it became that.
            (1, 11 * S, 0.95, 1),
            (1, 11 * S, 0.0, 2),
        ] {
            let (name, sent_us) = heard(hearing, at_us, score);
            signs.heard(name, sent_us);
            assert_eq!(word(&signs, open, &[]), Some(at), "{hearing} {score}");
        }
    }

    #[test]
    fn one_at_the_end_of_a_line_is_not_the_next_ones() {
        let first = Lasted {
            began_us: 7 * S,
            ended_us: Some(9 * S + 500_000),
        };
        let next = Lasted {
            began_us: 10 * S,
            ended_us: None,
        };
        let mut signs = Signs::default();
        let (name, sent_us) = heard(1, 9 * S, 0.6);
        signs.heard(name, sent_us);
        assert_eq!(word(&signs, first, &[next]), Some(3));
        assert_eq!(word(&signs, next, &[first]), None);
        // Behind the end of the first it is the next one's: nobody spoke yet, by the ear.
        let (name, sent_us) = heard(2, 9 * S + 700_000, 0.7);
        signs.heard(name, sent_us);
        assert_eq!(word(&signs, next, &[first]), Some(0));
        signs.only_since(12 * S);
        assert_eq!(word(&signs, next, &[first]), None);
    }

    /// What a line may carry of it: a word it has, and no voice compared, which belongs to the question whose words are whose.
    #[test]
    fn a_line_carries_a_word_of_its_own_and_no_voices() {
        let mut line: pai_msgs::HearingLine = serde_json::from_value(serde_json::json!({
            "line": "l-1", "final": true, "called": {"open": false}, "start_us": 1, "words": "Helen, turn it down",
        }))
        .unwrap();
        for (word, before_other, fits) in [
            (0, None, true),
            (3, None, true),
            (4, None, false),
            (0, Some(true), false),
        ] {
            line.name_in_line = Some(NameInLine {
                word,
                before_other,
                after_other: None,
                after_words: None,
            });
            assert_eq!(line.check().is_ok(), fits, "{word} {before_other:?}");
        }
    }
}
