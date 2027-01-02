//! What the lamp itself was saying as something was heard: its own words by when they sounded, from what `pai-speak` tells of
//! them (`voice/saying`) and what the speaker played of it (`speaker/played`). Its last line is told of only once it is over
//! (`voice/line`), so whoever judges what was heard over its voice wouldn't know that voice was its own.
use super::{LINE_LONGEST_US, SUBSCRIBER, run::MOST_AT_ONCE};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{SpeakerPlayed, VoiceSaying, WorldHappened};
use std::collections::VecDeque;
use std::time::Duration;

/// How many pieces of its words are kept, each most often a sentence: more than sound in the longest line.
const PIECES_KEPT: usize = 128;

pub(super) struct Saying {
    says: Subscriber,
    played: Subscriber,
    own: Own,
}

impl Saying {
    pub(super) fn on(bus: &Bus) -> std::io::Result<Self> {
        Ok(Self {
            says: bus.subscribe_typed(VoiceSaying::TOPIC, SUBSCRIBER, VoiceSaying::TYPE)?,
            played: bus.subscribe_typed(SpeakerPlayed::TOPIC, SUBSCRIBER, SpeakerPlayed::TYPE)?,
            own: Own::default(),
        })
    }

    /// Takes in what was told since.
    pub(super) fn read(&mut self) {
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.says.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(piece) = message.parse::<VoiceSaying>()
                && piece.check().is_ok()
            {
                self.own.says(piece);
            }
        }
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.played.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(played) = message.parse::<SpeakerPlayed>()
                && played.check().is_ok()
            {
                self.own.sounded(&played);
            }
        }
    }

    /// Its words that sounded between then; none when none did.
    pub(super) fn between(&self, from_us: u64, until_us: u64) -> Option<String> {
        self.own.between(from_us, until_us)
    }

    /// Its words that sounded in a line from where that was read (`from_us`) to its end, `until_us`. Where somebody's words had
    /// been read (`read_us`) and had ended (`spoke_us`) before the lamp said anything since they began (`began_us`), what it says
    /// behind them isn't in them: then to their last sound alone.
    pub(super) fn in_its_sound(
        &self,
        (from_us, began_us): (u64, u64),
        spoke_us: u64,
        read_us: Option<u64>,
        until_us: u64,
    ) -> Option<String> {
        (self.own).in_its_sound((from_us, began_us), spoke_us, read_us, until_us)
    }

    /// Whether the last of them stand in a question, also when the rest of it wasn't said yet.
    pub(super) fn asks_between(&self, from_us: u64, until_us: u64) -> bool {
        self.own.asks_between(from_us, until_us)
    }

    /// Its words that sounded before `until_us` and that `told`, the room's list, didn't have yet at `now_us`.
    pub(super) fn so_far(
        &self,
        told: Option<&WorldHappened>,
        now_us: u64,
        until_us: u64,
    ) -> Option<String> {
        self.own.so_far(told, now_us, until_us)
    }
}

#[derive(Default)]
struct Own {
    pieces: VecDeque<VoiceSaying>,
    played: VecDeque<Played>,
}

/// The samples `from` to `to` of an ask's sound, and when they sounded.
struct Played {
    of: String,
    from: u64,
    to: u64,
    start_us: u64,
    end_us: u64,
}

impl Own {
    /// A piece is told as its sound begins to come, and once more with its end.
    fn says(&mut self, mut piece: VoiceSaying) {
        // Only the on-device echo detectors need these words. Drop them before keeping any history.
        if piece.private_read {
            piece.words.clear();
        }
        let known =
            (self.pieces.iter_mut()).find(|known| known.of == piece.of && known.at == piece.at);
        if let Some(known) = known {
            *known = piece;
            return;
        }
        self.pieces.push_back(piece);
        if self.pieces.len() > PIECES_KEPT {
            self.pieces.pop_front();
        }
    }

    fn sounded(&mut self, played: &SpeakerPlayed) {
        let Some(of) = played.of.clone() else { return };
        if played.to <= played.from || played.end_us <= played.start_us {
            return;
        }
        self.played.push_back(Played {
            of,
            from: played.from,
            to: played.to,
            start_us: played.start_us,
            end_us: played.end_us,
        });
        // No line, open or just over, began longer ago than two of the longest.
        let old_us = played.end_us.saturating_sub(2 * LINE_LONGEST_US);
        while self
            .played
            .front()
            .is_some_and(|first| first.end_us < old_us)
        {
            self.played.pop_front();
        }
    }

    fn in_its_sound(
        &self,
        (from_us, began_us): (u64, u64),
        spoke_us: u64,
        read_us: Option<u64>,
        until_us: u64,
    ) -> Option<String> {
        let theirs_us = read_us.map(|read_us| read_us.max(spoke_us));
        if theirs_us.is_some_and(|theirs_us| self.between(began_us, theirs_us).is_none()) {
            return self.between(from_us, spoke_us);
        }
        self.between(from_us, until_us)
    }

    /// Behind the last of its words that the list has, and behind what somebody had it forget. What is older than all the
    /// list has may have been in it. An ask that is in the list is told there, also when its end was told a moment before
    /// its last sound. A line asked about once more is told of the room as it was at its end, `now_us`: an answer that was
    /// over later isn't among what was said before there.
    fn so_far(&self, told: Option<&WorldHappened>, now_us: u64, until_us: u64) -> Option<String> {
        let said = || {
            let entries = told.into_iter().flat_map(|list| &list.entries);
            entries.filter(move |entry| entry.said.is_some() && entry.at_us <= now_us)
        };
        let forgot_us = told.and_then(|list| list.forgot_us);
        let oldest_us = told
            .and_then(|list| list.reaches_back_to())
            .map(|entry| entry.at_us);
        let last_us = said()
            .map(|entry| entry.at_us)
            .chain(forgot_us)
            .chain(oldest_us);
        let from_us = last_us.max();
        self.sounded_of(from_us.unwrap_or(0), until_us, |of| {
            !said().any(|entry| entry.r#ref.as_deref() == Some(of))
        })
    }

    fn between(&self, from_us: u64, until_us: u64) -> Option<String> {
        self.sounded_of(from_us, until_us, |_| true)
    }

    /// The sentence goes on in the pieces that follow: a piece the writer said was whole for now may end inside one. It
    /// ends as it does there, at a mark with a space or nothing behind it, so that "3.5" ends none. A private read ends it
    /// too: its words aren't kept, and what comes after it isn't being asked yet.
    fn asks_between(&self, from_us: u64, until_us: u64) -> bool {
        let words = self.words_of(from_us, until_us, |_| true);
        let Some((_, piece, at)) = words.last() else {
            return false;
        };
        if piece.private_read {
            return false;
        }
        let next = (self.pieces.iter())
            .filter(|next| next.of == piece.of && next.at > piece.at)
            .take_while(|next| !next.private_read);
        let mut on = piece.words[*at..]
            .chars()
            .chain(next.flat_map(|next| next.words.chars()))
            .peekable();
        while let Some(c) = on.next() {
            if matches!(c, '.' | '!' | '?') && on.peek().is_none_or(|next| next.is_whitespace()) {
                return c == '?';
            }
        }
        false
    }

    fn sounded_of(&self, from_us: u64, until_us: u64, of: impl Fn(&str) -> bool) -> Option<String> {
        let words = self.words_of(from_us, until_us, of);
        let heard: Vec<&str> = words.iter().map(|(word, ..)| *word).collect();
        (!heard.is_empty()).then(|| heard.join(" "))
    }

    /// Each word that sounded then, with its piece and where in that it begins.
    fn words_of(
        &self,
        from_us: u64,
        until_us: u64,
        of: impl Fn(&str) -> bool,
    ) -> Vec<(&str, &VoiceSaying, usize)> {
        let sounded: Vec<(&str, u64, u64)> = (self.played.iter())
            .filter(|played| played.start_us < until_us && played.end_us > from_us)
            .filter(|played| of(&played.of))
            .map(|played| {
                let at = |us: u64| {
                    let into_us = us.clamp(played.start_us, played.end_us) - played.start_us;
                    let lasts_us = played.end_us - played.start_us;
                    played.from + (played.to - played.from) * into_us / lasts_us
                };
                (played.of.as_str(), at(from_us), at(until_us))
            })
            .collect();
        let mut heard: Vec<(&str, &VoiceSaying, usize)> = Vec::new();
        for piece in &self.pieces {
            if piece.private_read {
                const READING: &str = "[reading from a private account]";
                if sounded.iter().any(|(of, from, to)| {
                    *of == piece.of && *to > piece.from && piece.to.is_none_or(|end| *from < end)
                }) && heard.last().is_none_or(|(word, ..)| *word != READING)
                {
                    heard.push((READING, piece, 0));
                }
                continue;
            }
            let letters = piece.words.len() as u64;
            let mut at = 0;
            for word in piece.words.split_inclusive(char::is_whitespace) {
                let (word_at, begins) = (at, at as u64);
                at += word.len();
                let ends = at as u64;
                // Each letter as long as the next. While its sound still comes nobody knows its end: all of it then.
                let lies = |letter: u64| {
                    let to = piece.to?;
                    Some(piece.from + (to - piece.from) * letter / letters)
                };
                let begins = lies(begins).unwrap_or(piece.from);
                let ends = lies(ends).unwrap_or(u64::MAX);
                let sounds = |(of, from, to): &(&str, u64, u64)| {
                    *of == piece.of && *from < ends && *to > begins
                };
                if sounded.iter().any(sounds) {
                    heard.push((word.trim(), piece, word_at));
                }
            }
        }
        heard.retain(|(word, ..)| !word.is_empty());
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    fn piece(at: u32, words: &str, from: u64, to: Option<u64>) -> VoiceSaying {
        VoiceSaying {
            private_read: false,
            of: "say-1".into(),
            at,
            words: words.into(),
            from,
            to,
        }
    }

    /// The sound of `say-1` from its second `from_s` on, for `lasts_s`, heard from `at_us` on.
    fn sounds(own: &mut Own, from_s: u64, lasts_s: u64, at_us: u64) {
        own.sounded(&SpeakerPlayed {
            of: Some("say-1".into()),
            from: from_s * 24_000,
            to: (from_s + lasts_s) * 24_000,
            start_us: at_us,
            end_us: at_us + lasts_s * S,
            level: 0.5,
            coming: Vec::new(),
            ended: None,
        });
    }

    #[test]
    fn the_call_judge_gets_the_fact_of_a_private_read_and_none_of_its_words() {
        let mut own = Own::default();
        for to in [None, Some(48_000)] {
            let mut line = piece(0, "Tea with Sam.", 0, to);
            line.private_read = true;
            own.says(line);
            assert!(own.pieces.iter().all(|p| p.words.is_empty()));
        }
        sounds(&mut own, 0, 2, 100 * S);
        assert_eq!(own.between(99 * S, 100 * S), None);
        assert_eq!(
            own.between(100 * S, 101 * S).as_deref(),
            Some("[reading from a private account]")
        );
        assert_eq!(
            own.so_far(None, 104 * S, 103 * S).as_deref(),
            Some("[reading from a private account]")
        );
        assert_eq!(own.between(102 * S, 103 * S), None);
    }

    /// "Good night." and the lamp says it back while the line is still open: the first was read before, so nobody asks whether it
    /// is the lamp's. Where nothing had been read, or its voice was there already, it may be.
    #[test]
    fn what_was_read_before_its_voice_is_not_its_own() {
        let mut own = Own::default();
        own.says(piece(0, "Good night!", 0, Some(24_000)));
        sounds(&mut own, 0, 1, 102 * S);
        let own_in =
            |spoke_us, read_us| own.in_its_sound((100 * S, 100 * S), spoke_us, read_us, 103 * S);
        assert_eq!(own_in(101 * S, Some(101 * S + S / 2)), None);
        // Nothing read, read with its voice in it, or somebody spoke on over its voice.
        for (spoke_us, read_us) in [
            (101 * S, None),
            (101 * S, Some(102 * S + S / 2)),
            (102 * S + S / 2, Some(101 * S + S / 2)),
        ] {
            assert_eq!(own_in(spoke_us, read_us).as_deref(), Some("Good night!"));
        }
        assert_eq!(
            own.in_its_sound((100 * S, 100 * S), 101 * S, None, 102 * S),
            None
        );
    }

    /// "Once there was a fox" was read from before the line began, as its ear says: whether that is the lamp's own is asked with all
    /// of it, also where its voice was over as the line began. What it says back behind somebody's words, read by then, isn't.
    #[test]
    fn a_line_read_from_before_its_start_is_held_against_what_was_said_from_there() {
        let mut own = Own::default();
        own.says(piece(0, "Once there was a fox", 0, Some(4 * 24_000)));
        own.says(piece(1, "Good night!", 5 * 24_000, Some(6 * 24_000)));
        sounds(&mut own, 0, 4, 100 * S);
        sounds(&mut own, 5, 1, 107 * S);
        let fox = Some("Once there was a fox");
        // Begun within its last words, and behind them.
        for (began_us, without) in [(103 * S, Some("a fox")), (104 * S, None)] {
            let read_us = Some(106 * S + S / 2);
            let held = |from_us| own.in_its_sound((from_us, began_us), 106 * S, read_us, 106 * S);
            assert_eq!(held(began_us).as_deref(), without);
            assert_eq!(held(100 * S).as_deref(), fox);
        }
        let back = own.in_its_sound((100 * S, 104 * S), 106 * S, Some(106 * S), 108 * S);
        assert_eq!(back.as_deref(), fox, "its own good night isn't in theirs");
    }

    /// "Your mail:", the mail, "Shall I answer it?": the lamp asks nothing before its question, and is told of the mail
    /// that it was read, once.
    #[test]
    fn a_private_read_before_a_question_asks_nothing() {
        let mut own = Own::default();
        let read = |at| VoiceSaying {
            private_read: true,
            ..piece(
                at,
                "Tea with Sam?",
                u64::from(at) * 24_000,
                Some(u64::from(at + 2) * 24_000),
            )
        };
        own.says(piece(0, "Your mail: ", 0, Some(2 * 24_000)));
        own.says(read(2));
        own.says(read(4));
        own.says(piece(6, "Shall I answer it?", 6 * 24_000, Some(8 * 24_000)));
        sounds(&mut own, 0, 8, 100 * S);
        let at = |from: u64, to: u64| {
            let (from, to) = ((100 + from) * S, (100 + to) * S);
            (own.between(from, to), own.asks_between(from, to))
        };
        assert_eq!(at(0, 2), (Some("Your mail:".into()), false));
        let marker = "[reading from a private account]";
        assert_eq!(at(2, 6), (Some(marker.into()), false));
        assert_eq!(at(6, 8), (Some("Shall I answer it?".into()), true));
    }

    #[test]
    fn its_words_are_told_by_when_they_sounded() {
        let mut own = Own::default();
        // Eight words of four letters and a space, one every half second.
        let words = "once upon that time some tiny owls flew";
        own.says(piece(0, words, 0, None));
        own.says(piece(0, words, 0, Some(4 * 24_000)));
        own.says(piece(40, "Then came rain", 4 * 24_000, Some(6 * 24_000)));
        sounds(&mut own, 0, 3, 100 * S);
        // The lamp was still for two seconds, and went on.
        sounds(&mut own, 3, 3, 105 * S);
        assert_eq!(own.between(90 * S, 100 * S), None);
        assert_eq!(own.between(103 * S, 105 * S), None, "it was still");
        let first = own.between(100 * S + 600_000, 101 * S + 400_000);
        assert_eq!(first.as_deref(), Some("upon that"));
        let over_the_gap = own.between(102 * S + 600_000, 105 * S + 400_000);
        assert_eq!(over_the_gap.as_deref(), Some("tiny owls"));
        let last = own.between(105 * S + 600_000, 120 * S);
        assert_eq!(last.as_deref(), Some("flew Then came rain"));
    }

    /// "Do you want tea, or" and somebody says "Tea.": it was asking, though the rest of the question never came.
    #[test]
    fn a_question_is_known_before_all_of_it_was_said() {
        let mut own = Own::default();
        let words = "I'm up. Want some tea or milk? Fine by me.";
        own.says(piece(0, words, 0, Some(words.len() as u64 * 24_000)));
        sounds(&mut own, 0, words.len() as u64, 100 * S);
        let at = |from: u64, to: u64| own.asks_between((100 + from) * S, (100 + to) * S);
        assert!(!at(0, 6), "I'm up.");
        assert!(at(9, 16) && at(0, 28), "in the question");
        assert!(!at(9, 40), "it went on");
        assert!(!at(200, 210), "nothing sounded");
    }

    /// Somebody talks into the first words of an answer, and the voice says those as a piece of their own.
    #[test]
    fn a_question_goes_on_in_the_next_piece() {
        for (pieces, asking) in [
            (&["Should I make it ", "brighter?"][..], true),
            (&["Do you want tea ", "or some milk? ", "Fine."], true),
            (&["It is warm and ", "sunny. ", "Shall we go?"], false),
            (&["Is it 3.5 or four?"], true),
            (&["Do you want tea "], false),
        ] {
            let mut own = Own::default();
            let mut from = 0;
            for words in pieces {
                let to = from + words.len() as u64;
                own.says(piece(from as u32, words, from * 24_000, Some(to * 24_000)));
                from = to;
            }
            sounds(&mut own, 0, from, 100 * S);
            assert_eq!(own.asks_between(100 * S, 105 * S), asking, "{pieces:?}");
        }
    }

    /// An answer is in the room's list only once it is over. Until then its words are told from here, and then no more.
    #[test]
    fn its_words_that_the_list_does_not_have_yet_are_told_up_to_the_line() {
        let mut own = Own::default();
        own.says(piece(0, "once upon that time", 0, Some(2 * 24_000)));
        sounds(&mut own, 0, 2, 100 * S);
        let list = |of: &str, at_us: u64, forgot_us: Option<u64>| -> WorldHappened {
            let said = serde_json::json!({"n": 1, "at_us": at_us, "since_us": at_us, "kind": "said", "ref": of,
                "said": {"text": "Hm?", "by": "lamp"}});
            let list = serde_json::json!({"n": 1, "entries": [said], "forgot_us": forgot_us});
            serde_json::from_value(list).unwrap()
        };
        let until = |told: Option<&WorldHappened>, at_us: u64| own.so_far(told, 103 * S, at_us);
        let all = Some("once upon that time".to_owned());
        assert_eq!(until(None, 103 * S), all);
        assert_eq!(until(None, 101 * S).as_deref(), Some("once upon"));
        assert_eq!(until(None, 100 * S), None, "nothing had sounded");
        // Another answer of before is in the list: this one isn't.
        assert_eq!(until(Some(&list("say-0", 90 * S, None)), 103 * S), all);
        // It is, told a moment before its last sound; and somebody had it forget.
        assert_eq!(until(Some(&list("say-1", 101 * S, None)), 103 * S), None);
        assert_eq!(
            until(Some(&list("say-0", 90 * S, Some(102 * S))), 103 * S),
            None
        );
        // Asked once more of a line that was over before it was: the list has it by now, and the room as it was hadn't.
        let mut since = list("say-0", 90 * S, None);
        since.entries.extend(list("say-1", 102 * S, None).entries);
        assert_eq!(
            own.so_far(Some(&since), 101 * S, 101 * S).as_deref(),
            Some("once upon")
        );
        assert_eq!(own.so_far(Some(&since), 103 * S, 101 * S), None);
        // The list goes back to then only: its words may have been in it and are gone.
        let mut later = list("say-0", 102 * S, None);
        later.entries[0].said = None;
        assert_eq!(until(Some(&later), 103 * S), None);
        // Nor does an old find in front, which stays longer than the rest, say that it goes back further.
        let find = serde_json::json!({"n": 1, "at_us": 90 * S, "since_us": 80 * S, "kind": "found",
            "found": {"what": "gone, the cup", "thing": true}});
        let mut behind = later.clone();
        (behind.n, behind.entries[0].n) = (2, 2);
        (behind.entries).insert(0, serde_json::from_value(find).unwrap());
        assert_eq!(until(Some(&behind), 103 * S), None);
        later.entries[0].at_us = 99 * S;
        assert_eq!(until(Some(&later), 103 * S), all);
    }

    /// The speaker tells of it 20 ms at a time: a line's worth of that is kept.
    #[test]
    fn a_minute_of_its_sound_in_small_stretches_is_kept_and_an_old_one_is_not() {
        let mut own = Own::default();
        own.says(piece(0, "once upon", 0, Some(60 * 24_000)));
        for n in 0..3_000 {
            own.sounded(&SpeakerPlayed {
                of: Some("say-1".into()),
                from: n * 480,
                to: (n + 1) * 480,
                start_us: 100 * S + n * 20_000,
                end_us: 100 * S + (n + 1) * 20_000,
                level: 0.5,
                coming: Vec::new(),
                ended: None,
            });
        }
        let first = own.between(100 * S, 101 * S);
        assert_eq!(first.as_deref(), Some("once"));
        let last = own.between(159 * S, 160 * S);
        assert_eq!(last.as_deref(), Some("upon"));
        sounds(&mut own, 0, 1, 100 * S + 3 * LINE_LONGEST_US);
        assert_eq!(own.played.len(), 1);
    }

    #[test]
    fn a_piece_whose_sound_still_comes_is_told_whole_and_another_asks_sound_is_none_of_its() {
        let mut own = Own::default();
        own.says(piece(0, "once upon a time", 0, None));
        own.sounded(&SpeakerPlayed {
            of: Some("hum".into()),
            from: 0,
            to: 24_000,
            start_us: 50 * S,
            end_us: 51 * S,
            level: 0.5,
            coming: Vec::new(),
            ended: None,
        });
        assert_eq!(own.between(50 * S, 51 * S), None);
        sounds(&mut own, 0, 1, 100 * S);
        let all = own.between(100 * S, 101 * S);
        assert_eq!(all.as_deref(), Some("once upon a time"));
    }
}
