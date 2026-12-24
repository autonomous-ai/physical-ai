//! Streamed model text cut into whole sentences, so speech can begin with
//! the first one while the rest is still being written.
//!
//! The voice never says list markup (Queue #6811, lamp-9adf, 17 Nov: a web
//! answer was said "this week: - New CEO… - Analysts…"). A `- `, `* `,
//! `• `, `1. ` or `1) ` at a line's start or at the reply's start is taken
//! out and becomes a pause: the item before it ends as a sentence (a `.` is
//! added when it has no stop or comma of its own). After a sentence's break
//! inside a line (`.`, `!`, `?`, `…`, `:`, `;` and a space) only a `- `,
//! `* ` or `• ` is: a number there is said, as it may be the answer ("The
//! answer is: 2.", "Gate: 12."), and so is a `-` before a number
//! ("Temperature: - 5 degrees"). One marker a break: a second right after
//! it is a word. A hyphen inside a word or a number (`e-mail`, `25-30`,
//! `-5`) and a dash inside a sentence (`too - cold`) are words. Each word is
//! decided once, when the whitespace after it has come, so the text is the
//! same however it is cut into pieces. Always on, every voice; the lamp's
//! words get the same text.

#[cfg(test)]
mod tests {
    use super::*;

    fn all(pieces: &[&str]) -> Vec<String> {
        let mut sentences = Sentences::default();
        let mut out: Vec<String> = pieces.iter().flat_map(|p| sentences.push(p)).collect();
        out.extend(sentences.finish());
        out
    }

    /// `text` pushed whole, and a character a push: the same sentences.
    fn whole_and_by_char(text: &str) -> Vec<String> {
        let whole = all(&[text]);
        let chars: Vec<String> = text.chars().map(String::from).collect();
        let chars: Vec<&str> = chars.iter().map(String::as_str).collect();
        assert_eq!(all(&chars), whole, "{text:?} a character a push");
        whole
    }

    #[test]
    fn a_first_clause_of_four_words_is_cut_at_its_comma() {
        let mut sentences = Sentences::default();
        assert!(sentences.push("Well, ").is_empty());
        assert_eq!(sentences.clause(), None);
        sentences.push("it is about nine million, give or take");
        assert_eq!(
            sentences.clause().as_deref(),
            Some("Well, it is about nine million,")
        );
        assert_eq!(sentences.finish().as_deref(), Some("give or take"));
    }

    /// #1712: the first words go once that many have come whole; the rest
    /// of the sentence follows as a sentence.
    #[test]
    fn the_first_words_are_cut_once_they_have_come_whole() {
        let mut sentences = Sentences::default();
        assert!(sentences.push("Tomorrow will be ").is_empty());
        assert_eq!(sentences.words(5), None);
        assert!(sentences.push("hot, around").is_empty());
        assert_eq!(sentences.words(5), None, "\"around\" may go on");
        assert!(sentences.push(" 35 degrees.").is_empty());
        assert_eq!(
            sentences.words(5).as_deref(),
            Some("Tomorrow will be hot, around")
        );
        assert_eq!(sentences.push(" Stay cool."), ["35 degrees."]);
        assert_eq!(sentences.finish().as_deref(), Some("Stay cool."));
    }

    #[test]
    fn sentences_end_at_a_stop_and_whitespace() {
        assert_eq!(
            all(&["Hello there! How", " are you? I'm", " fine."]),
            ["Hello there!", "How are you?", "I'm fine."]
        );
    }

    #[test]
    fn a_sentence_is_held_until_its_stop_is_followed() {
        let mut sentences = Sentences::default();
        assert!(sentences.push("It is 3.").is_empty());
        assert!(sentences.push("5 degrees.").is_empty());
        assert_eq!(sentences.push(" Cold."), ["It is 3.5 degrees."]);
        assert_eq!(sentences.finish().as_deref(), Some("Cold."));
    }

    #[test]
    fn titles_do_not_end_a_sentence() {
        assert_eq!(
            all(&["Ask Mr. Smith and Dr. Who. Then go."]),
            ["Ask Mr. Smith and Dr. Who.", "Then go."]
        );
    }

    /// Queue #6811 (lamp-9adf, 17 Nov): a web answer's list was said with
    /// its "- " markers. A marker at a line's start, or a bullet after a
    /// sentence's break, is a pause, never a word.
    #[test]
    fn list_markers_are_pauses_not_words() {
        assert_eq!(
            all(&[
                "A few threads around Apple this week:\n- New CEO John Ternus reportedly pushed",
                " a reorg\n- Analysts are debating",
                " the iPhone.\n"
            ]),
            [
                "A few threads around Apple this week: New CEO John Ternus reportedly pushed a reorg.",
                "Analysts are debating the iPhone."
            ]
        );
        assert_eq!(
            whole_and_by_char("* One\n* Two.\n• Three\n1. Four\n2) Five"),
            ["One.", "Two.", "Three.", "Four.", "Five"]
        );
        assert_eq!(whole_and_by_char("1. foo\n2. bar"), ["foo.", "bar"]);
        assert_eq!(
            whole_and_by_char("Two things: - tea. * Cake. • Bread"),
            ["Two things: tea.", "Cake.", "Bread"]
        );
    }

    /// El's hold on #7564: a number after a break inside a line is said,
    /// as it may be the answer; only a line's or the reply's start makes
    /// it a list marker. A minus after a break is said too (Heron).
    #[test]
    fn a_number_after_a_break_in_a_line_is_said() {
        assert_eq!(
            whole_and_by_char("The answer is: 2."),
            ["The answer is: 2."]
        );
        assert_eq!(
            whole_and_by_char("Today's high: 25. Humidity: 60."),
            ["Today's high: 25.", "Humidity: 60."]
        );
        assert_eq!(
            whole_and_by_char("Gate: 12. Boarding at nine."),
            ["Gate: 12.", "Boarding at nine."]
        );
        assert_eq!(
            whole_and_by_char("Score: Arsenal 2, Chelsea 1. Final: 3."),
            ["Score: Arsenal 2, Chelsea 1.", "Final: 3."]
        );
        assert_eq!(
            whole_and_by_char("Steps: 1) open it."),
            ["Steps: 1) open it."]
        );
        assert_eq!(
            whole_and_by_char("I'd pick option 1."),
            ["I'd pick option 1."]
        );
        assert_eq!(
            whole_and_by_char("Temperature: - 5 degrees. Cold."),
            ["Temperature: - 5 degrees.", "Cold."]
        );
    }

    /// El's P3 on #7564: each word is decided once, so a marker's removal
    /// does not go on with each push ("Note: - - x" lost a `-` a push).
    #[test]
    fn markers_are_taken_once_however_the_text_comes() {
        assert_eq!(whole_and_by_char("Note: - - x more."), ["Note: - x more."]);
        assert_eq!(
            all(&["Note: - - x", " and", " more", "."]),
            ["Note: - x and more."]
        );
    }

    /// A marker cut across pieces is still known: "1." is never said as
    /// a sentence of its own, and a "-" alone at a line's end waits.
    #[test]
    fn a_list_marker_cut_across_pieces_is_still_a_pause() {
        assert_eq!(
            all(&["Here:\n1", ". Milk\n", "2", ".", " Eggs\n-", " Bread"]),
            ["Here: Milk.", "Eggs.", "Bread"]
        );
        let mut sentences = Sentences::default();
        assert!(sentences.push("Here:\n1.").is_empty());
        assert_eq!(sentences.push(" Milk. Then"), ["Here: Milk."]);
        assert_eq!(all(&["1", ". Milk\n", "2", ") Eggs"]), ["Milk.", "Eggs"]);
        assert_eq!(all(&["Done.\n", "1", ".", " Milk"]), ["Done.", "Milk"]);
    }

    /// A hyphen inside a word or a number, a minus, or a dash in a
    /// sentence is no list marker.
    #[test]
    fn hyphens_in_words_and_numbers_are_kept() {
        assert_eq!(
            whole_and_by_char(
                "Send an e-mail by 25-30 May. -5 degrees, \u{2212}5 too - cold.\n-3 at night."
            ),
            [
                "Send an e-mail by 25-30 May.",
                "-5 degrees, \u{2212}5 too - cold.",
                "-3 at night."
            ]
        );
    }

    /// An answer's first piece may end at its `!` or `?` before the next
    /// piece's whitespace comes; the text said is the same.
    #[test]
    fn a_first_piece_goes_at_its_mark_and_the_text_is_unchanged() {
        let mut sentences = Sentences::default();
        assert!(sentences.push("Hey").is_empty());
        assert_eq!(sentences.at_mark(), None);
        assert!(sentences.push("!").is_empty());
        assert_eq!(sentences.at_mark().as_deref(), Some("Hey!"));
        assert!(sentences.push(" It").is_empty());
        assert_eq!(sentences.push("'s bright. Is"), ["It's bright."]);
        assert_eq!(sentences.finish().as_deref(), Some("Is"));

        let mut asked = Sentences::default();
        asked.push("Shall I dim it?");
        assert_eq!(asked.at_mark().as_deref(), Some("Shall I dim it?"));
        assert_eq!(asked.finish(), None);
    }

    /// A `.`, a mark alone, a mark already followed by whitespace and a
    /// list marker still waiting are not cut at a mark.
    #[test]
    fn only_a_closing_bang_or_question_is_a_mark() {
        for (text, cut) in [
            ("It is 3.", None),
            ("?", None),
            ("!!", None),
            ("Hey! ", None),
            ("Done!\n-", None),
            ("Really?", Some("Really?")),
            ("Oh wow!", Some("Oh wow!")),
        ] {
            let mut sentences = Sentences::default();
            let said = sentences.push(text);
            assert_eq!(sentences.at_mark().as_deref(), cut, "{text:?} {said:?}");
        }
    }

    /// Replay (#9658): recorded chat pieces and their ms offsets, one JSON
    /// object a line (`pieces`, `offsets`), through the second route's first
    /// cut (a sentence, else the switch's mark, else a clause, else four
    /// words); prints when the first piece goes with the switch off and on.
    #[test]
    #[ignore = "needs PAI_FIRST_AT_MARK_REPLAY, recorded token timing"]
    fn first_piece_at_mark_replay() {
        let data =
            std::fs::read_to_string(pai_env::var("PAI_FIRST_AT_MARK_REPLAY").unwrap()).unwrap();
        for line in data.lines() {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            let pieces: Vec<String> = serde_json::from_value(row["pieces"].clone()).unwrap();
            let offsets: Vec<u64> = serde_json::from_value(row["offsets"].clone()).unwrap();
            let first = |on: bool| -> Option<(u64, String)> {
                let mut split = Sentences::default();
                for (piece, at) in pieces.iter().zip(&offsets) {
                    let mut said = split.push(piece);
                    if said.is_empty() {
                        let marked = if on { split.at_mark() } else { None };
                        said.extend(marked.or_else(|| split.clause()).or_else(|| split.words(4)));
                    }
                    if let Some(first) = said.into_iter().next() {
                        return Some((*at, first));
                    }
                }
                split
                    .finish()
                    .map(|rest| (*offsets.last().unwrap_or(&0), rest))
            };
            let (off, on) = (first(false), first(true));
            println!(
                "FIRST_AT_MARK {}",
                serde_json::json!({"play": row["play"], "voice": row["voice"], "order": row["order"],
                    "off_ms": off.as_ref().map(|f| f.0), "on_ms": on.as_ref().map(|f| f.0),
                    "off_words": off.map(|f| f.1.split_whitespace().count()),
                    "on_words": on.map(|f| f.1.split_whitespace().count())})
            );
        }
    }

    #[test]
    fn nothing_left_is_nothing() {
        let mut sentences = Sentences::default();
        assert_eq!(sentences.push("Done.\n"), ["Done."]);
        assert_eq!(sentences.finish(), None);
    }
}
