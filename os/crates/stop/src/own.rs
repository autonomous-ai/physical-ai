//! The lamp's own words that `pai-stop`'s model may take for a stop. When
//! each of them sounds is worked out in [`pai_name::own`].
use pai_name::own::words_in;

/// Where each word the model may take for a stop lies in `text`, in
/// letters: the words themselves, those that hold them ("stopped",
/// "waiting"), and "sounds like", its commonest mistake in a sentence
/// (`docs/stop-word.md`, "Near misses").
pub fn stop_words(text: &str) -> Vec<(usize, usize)> {
    let words = words_in(text);
    let stop = |at: usize| {
        let (from, to, word) = &words[at];
        if word.starts_with("stop") || word.starts_with("wait") {
            return Some((*from, *to));
        }
        let (_, to, next) = words.get(at + 1)?;
        matches!(
            (word.as_str(), next.as_str()),
            ("hold", "on") | ("sounds", "like")
        )
        .then_some((*from, *to))
    };
    (0..words.len()).filter_map(stop).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::VoiceSentence;
    use pai_name::own::{Own, PACE};

    const S: u64 = 1_000_000;
    /// 60 letters, 4 s at the pace taken before any is learnt.
    const FILL: &str = "The little boat went slowly down the river to the old mill. ";

    /// Sound from `from_us`, `seconds` of it, in the voice's 20 ms pieces.
    fn play(own: &mut Own, request: u64, from_us: u64, seconds: u64) {
        for piece in 0..seconds * 50 {
            let start = from_us + piece * 20_000;
            own.sounds(request, start, start + 20_000);
        }
    }

    #[test]
    fn its_own_wait_is_its_own_only_about_when_it_sounds() {
        let mut own = Own::new(stop_words);
        // Written at once, well before it sounds; "Wait" is at 8 s.
        own.said(7, &FILL.repeat(2));
        own.said(7, "Wait, said the fox. ");
        own.said(7, &FILL.repeat(4));
        assert!(!own.is_saying(100 * S), "nothing has sounded");
        play(&mut own, 7, 100 * S, 25);
        assert!(
            !own.is_saying(102 * S),
            "a person's stop early in the story"
        );
        assert!(own.is_saying(108 * S), "its own");
        assert!(!own.is_saying(115 * S), "a person's stop after it");
        assert!(!own.is_saying(200 * S));
    }

    fn sentence(at: usize, characters: usize, from_ms: u64, to_ms: Option<u64>) -> VoiceSentence {
        VoiceSentence {
            request: 7,
            at: at as u32,
            characters: characters as u32,
            from_ms,
            to_ms,
        }
    }

    #[test]
    fn a_word_far_into_a_story_is_due_where_its_sentence_sounds() {
        let mut own = Own::new(stop_words);
        // Read slowly: 5 s for each 60 letters, 50 s before the word.
        own.said(7, &FILL.repeat(10));
        let last = "The boat stopped at the mill. ";
        own.said(7, last);
        for n in 0..10 {
            let at = n * FILL.len();
            own.sentence(sentence(at, FILL.len(), n as u64 * 5_000, None));
            let ends = Some((n as u64 + 1) * 5_000);
            own.sentence(sentence(at, FILL.len(), n as u64 * 5_000, ends));
        }
        play(&mut own, 7, 100 * S, 53);
        // Its sentence isn't told: no sound of it has come.
        assert!((1_000..1_530).all(|tenth| !own.is_saying(tenth * S / 10)));
        own.sentence(sentence(10 * FILL.len(), last.len(), 50_000, Some(53_000)));
        // "stopped" is letters 9 to 16 of 30, 50.9 to 51.6 s in.
        let due = own.word_at(152 * S).unwrap();
        assert!(due.placed && (due.due_s - 51.6).abs() < 0.01, "{due:?}");
        let taken = (1_000..1_600).filter(|tenth| own.is_saying(tenth * S / 10));
        let taken: Vec<_> = taken.collect();
        assert_eq!((taken[0], taken[taken.len() - 1]), (1_506, 1_525));
        assert_eq!(taken.len(), 20);
    }

    #[test]
    fn a_sentence_still_coming_is_placed_from_its_start() {
        let mut own = Own::new(stop_words);
        own.said(7, &FILL.repeat(4));
        own.said(7, "It stopped. ");
        let at = 4 * FILL.len();
        for n in 0..4 {
            own.sentence(sentence(
                n * FILL.len(),
                FILL.len(),
                n as u64 * 4_000,
                Some((n as u64 + 1) * 4_000),
            ));
        }
        own.sentence(sentence(at, 12, 16_000, None));
        play(&mut own, 7, 100 * S, 17);
        assert!(!own.is_saying(115 * S), "a person's stop before it");
        assert!(own.is_saying(116 * S + S / 2));
    }

    #[test]
    fn the_pace_learnt_narrows_it() {
        let mut own = Own::new(stop_words);
        // 240 letters in 20 s: 12 a second.
        own.said(1, &FILL.repeat(4));
        play(&mut own, 1, 10 * S, 20);
        own.played(1);
        assert_eq!(own.pace().map(f64::round), Some(12.0));
        own.said(2, &FILL.repeat(2));
        own.said(2, "Stop! ");
        own.said(2, &FILL.repeat(2));
        play(&mut own, 2, 100 * S, 22);
        assert!(own.is_saying(110 * S + S / 2), "the word, at 10 s");
        assert!(!own.is_saying(107 * S));
        assert!(!own.is_saying(114 * S));
    }

    #[test]
    fn sound_held_for_someone_stops_the_count() {
        let mut own = Own::new(stop_words);
        own.said(3, FILL);
        own.said(3, "Hold on. ");
        own.said(3, FILL);
        // 2 s of it, a pause of 10 s, then the rest.
        play(&mut own, 3, 100 * S, 2);
        play(&mut own, 3, 112 * S, 7);
        assert!(!own.is_saying(106 * S), "it is quiet: a person's");
        assert!(!own.is_saying(112 * S));
        assert!(own.is_saying(114 * S + S / 2));
    }

    #[test]
    fn it_tells_which_word_was_due_and_when() {
        let mut own = Own::new(stop_words);
        // "Wait" ends 124 letters in, 8.3 s at 15 a second.
        own.said(7, &FILL.repeat(2));
        own.said(7, "Wait, said the fox. ");
        play(&mut own, 7, 100 * S, 9);
        let due = own.word_at(108 * S).unwrap();
        assert_eq!((due.heard_s, due.learnt), (8.0, false));
        assert!((due.due_s - 124.0 / PACE).abs() < 0.01, "{due:?}");
        assert_eq!(own.word_at(102 * S), None);
    }

    #[test]
    fn it_tells_when_its_sound_ends() {
        let mut own = Own::new(stop_words);
        own.said(1, FILL);
        assert_eq!(own.sounds_until_us(), None, "nothing has sounded");
        play(&mut own, 1, 10 * S, 4);
        assert_eq!(own.sounds_until_us(), Some(14 * S));
    }

    #[test]
    fn a_line_said_as_written_counts_from_its_start() {
        let mut own = Own::new(stop_words);
        own.line("Wait, I heard something.", 50 * S);
        assert!(own.is_saying(50 * S + S / 2));
        assert!(!own.is_saying(50 * S + 4 * S));
    }

    #[test]
    fn a_reply_with_no_such_word_is_never_its_own() {
        let mut own = Own::new(stop_words);
        own.said(4, &FILL.repeat(3));
        play(&mut own, 4, 0, 12);
        assert!((0..120).all(|tenth| !own.is_saying(tenth * S / 10)));
        // Nor is a cut or odd reply a pace.
        own.said(5, "Yes. ");
        play(&mut own, 5, 20 * S, 9);
        own.played(5);
        own.played(99);
        assert_eq!(own.pace(), None);
    }

    #[test]
    fn the_words_that_sound_like_a_stop_are_found() {
        let found = |text: &str| stop_words(text);
        assert_eq!(found("Wait."), [(0, 4)]);
        assert_eq!(found("He STOPPED, waiting"), [(3, 10), (12, 19)]);
        assert_eq!(found("hold\u{2014}on, hold it"), [(0, 7)]);
        assert_eq!(found("It sounds like rain"), [(3, 14)]);
        assert_eq!(found("the doorstep, await, hold"), []);
    }
}
