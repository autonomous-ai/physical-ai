//! The list kept on the lamp (contract 0.100): when nobody is talking and there's something new,
//! the talk `pai-memory` journalled since the last list and today's notes go to the engine
//! ([`crate::list`]) with the list as it is, and the new list replaces the `learned` page. This
//! module is the part with no bus and no model: when to learn ([`due`]), what's new, and the
//! pages read back ([`listed`], [`noted`]).
use serde_json::{Value, json};
use std::collections::VecDeque;

/// Nobody has spoken for this long, by any line heard: the list is made only then, so it never
/// holds up a reply.
pub const QUIET_US: u64 = 60_000_000;
/// The least time between two lists.
pub const EVERY_US: u64 = 300_000_000;
/// Exchanges asked of memory at once (`exchanges_after`'s most).
pub const PAGE_LIMIT: u64 = 100;
/// The most asks for exchanges in one list.
pub const MOST_PAGES: usize = 64;
/// The most lines of talk one list reads after the first: all that's new, a conversation
/// at a time ([`Talk::batches`]), each asked with the list the one before made (Reviewer 4 on
/// #12783: a busy day must not lose its oldest lines).
pub const MOST_LINES: usize = MOST_PAGES * PAGE_LIMIT as usize;
/// The most lines of talk the first list after a start reads: the newest. What came before was
/// read by the lists made before the start, which the `learned` page holds.
pub const FIRST_LINES: usize = crate::list::MOST_NEW;
/// Two lines further apart than this are two conversations.
pub const TALK_GAP_MS: u64 = 300_000;
/// The most lines of one batch: a longer conversation goes in several. Small ones are learned
/// better: in batches of about 60 lines the same evening gave 15 to 16 right answers of 23,
/// against 19 to 20 with one conversation each (core-loop-m2 on #12464, 24 Dec, 01:0x).
pub const MOST_BATCH: usize = 40;

/// Whether to make the list now: quiet for [`QUIET_US`] since the last line heard (or none heard
/// since the start), and [`EVERY_US`] since the last try (or none yet).
pub fn due(now_us: u64, last_line_us: Option<u64>, last_try_us: Option<u64>) -> bool {
    last_line_us.is_none_or(|at| now_us.saturating_sub(at) >= QUIET_US)
        && last_try_us.is_none_or(|at| now_us.saturating_sub(at) >= EVERY_US)
}

/// The list on the `learned` page as memory wrote it: each `- ` line's text.
pub fn listed(page: &str) -> Vec<String> {
    page.lines()
        .filter_map(|line| line.strip_prefix("- "))
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Today's page's notes, oldest first, as memory wrote them (`- HH:MM what`): each as a note for
/// the engine, `{at: "DAY HH:MM", text}`.
pub fn noted(day: &str, page: &str) -> Vec<Value> {
    page.lines()
        .filter_map(|line| line.strip_prefix("- "))
        .filter_map(|line| {
            let (time, text) = line.split_once(' ')?;
            let text = text.trim();
            let timed = time.len() == 5 && time.as_bytes()[2] == b':';
            (timed && !text.is_empty())
                .then(|| json!({"at": format!("{day} {time}"), "text": text}))
        })
        .collect()
}

/// Where the last list left off: the last exchange read, and how many of which day's notes.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The id of the newest exchange the last list read; 0 before the first.
    pub after: u64,
    /// The day of the notes read, as memory's page names it.
    pub day: Option<String>,
    /// How many of that day's notes were read.
    pub notes: usize,
}

impl Seen {
    /// The notes of `day`'s page not read yet: all of a new day's.
    pub fn new_notes(&self, day: &str, notes: Vec<Value>) -> Vec<Value> {
        let from = if self.day.as_deref() == Some(day) {
            self.notes.min(notes.len())
        } else {
            0
        };
        notes.into_iter().skip(from).collect()
    }
}

/// The exchanges read from memory's pages of `exchanges_after`, the newest `keep` of them kept,
/// and the newest id read.
#[derive(Debug)]
pub struct Talk {
    pub lines: VecDeque<Value>,
    pub newest: u64,
    keep: usize,
}

impl Talk {
    /// The talk after exchange `after`, its newest `keep` lines kept.
    pub fn after(after: u64, keep: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            newest: after,
            keep: keep.max(1),
        }
    }

    /// The lines in batches, oldest first: one conversation each ([`TALK_GAP_MS`]), of at most
    /// [`MOST_BATCH`] lines.
    pub fn batches(&self) -> Vec<Vec<Value>> {
        let mut batches: Vec<Vec<Value>> = Vec::new();
        let mut before = None;
        for line in &self.lines {
            let at = line["at_unix_ms"].as_u64();
            let apart =
                matches!((before, at), (Some(before), Some(at)) if at > before + TALK_GAP_MS);
            before = at.or(before);
            match batches.last_mut() {
                Some(batch) if !apart && batch.len() < MOST_BATCH => batch.push(line.clone()),
                _ => batches.push(vec![line.clone()]),
            }
        }
        batches
    }

    /// Takes one answer of `exchanges_after`: its exchanges, and whether there are more.
    pub fn take(&mut self, answer: &Value) -> Result<bool, String> {
        let exchanges = answer["exchanges"]
            .as_array()
            .ok_or("memory's answer has no exchanges")?;
        for exchange in exchanges {
            let id = exchange["id"].as_u64().ok_or("an exchange has no id")?;
            self.newest = self.newest.max(id);
            if self.lines.len() == self.keep {
                self.lines.pop_front();
            }
            self.lines.push_back(exchange.clone());
        }
        Ok(answer["more"] == true && !exchanges.is_empty())
    }
}

/// Whether the engine's `new` list is taken in place of `old`: not an empty one while there is
/// a list, since one bad answer must never empty it (Reviewer 4 on #12783). A forget that takes
/// the list removes the page in `pai-memory` itself.
pub fn taken(old: &[String], new: &[String]) -> bool {
    !new.is_empty() || old.is_empty()
}

/// The engine's input: `now`, the list, a batch of talk (each line's time told by `told`) and the
/// notes.
pub fn input(
    now: Option<String>,
    list: &[String],
    talk: &[Value],
    told: impl Fn(u64) -> Option<String>,
    notes: Vec<Value>,
) -> Value {
    let talk: Vec<Value> = talk
        .iter()
        .map(|exchange| {
            let mut line = json!({"heard": exchange["heard"], "said": exchange["said"]});
            if let Some(at) = exchange["at_unix_ms"].as_u64().and_then(&told) {
                line["at"] = json!(at);
            }
            line
        })
        .collect();
    let mut input = json!({"list": list, "talk": talk, "notes": notes});
    if let Some(now) = now {
        input["now"] = json!(now);
    }
    input
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_learns_only_in_a_quiet_and_not_too_often() {
        let minute = 60_000_000;
        assert!(due(10 * minute, None, None), "the first, at once");
        assert!(
            !due(10 * minute, Some(10 * minute - 1), None),
            "someone just spoke"
        );
        assert!(due(10 * minute, Some(9 * minute), None));
        assert!(!due(10 * minute, None, Some(6 * minute)), "tried 4 min ago");
        assert!(due(10 * minute, Some(9 * minute), Some(5 * minute)));
    }

    #[test]
    fn the_pages_are_read_back_as_written() {
        let learned =
            "# What the lamp has learned\n\n- The person is called Sam.\n- \n- Has a dog.\n";
        assert_eq!(listed(learned), ["The person is called Sam.", "Has a dog."]);
        let today = "# 2026-12-24\n\n- 00:12 Sam leaned back\n- 0012 not a note\n- 00:40 \n- 01:05 talk: hello\n";
        assert_eq!(
            noted("2026-12-24", today),
            [
                json!({"at": "2026-12-24 00:12", "text": "Sam leaned back"}),
                json!({"at": "2026-12-24 01:05", "text": "talk: hello"}),
            ]
        );
    }

    #[test]
    fn only_the_notes_not_read_yet_are_new_and_a_new_day_starts_over() {
        let notes = |n: usize| (0..n).map(|k| json!({"text": k})).collect::<Vec<_>>();
        let seen = Seen {
            after: 0,
            day: Some("2026-12-23".into()),
            notes: 3,
        };
        assert_eq!(seen.new_notes("2026-12-23", notes(5)).len(), 2);
        assert_eq!(seen.new_notes("2026-12-23", notes(2)).len(), 0);
        assert_eq!(seen.new_notes("2026-12-24", notes(2)).len(), 2);
    }

    #[test]
    fn an_empty_answer_never_empties_a_list() {
        let list = ["The person is called Sam.".to_owned()];
        assert!(!taken(&list, &[]));
        assert!(taken(&list, &["Has a dog.".to_owned()]));
        assert!(taken(&[], &[]));
    }

    #[test]
    fn a_busy_day_goes_in_batches_and_loses_no_line() {
        let mut talk = Talk::after(0, MOST_LINES);
        let page = json!({"more": false, "exchanges": (1..=450)
            .map(|id| json!({"id": id, "heard": format!("h{id}")}))
            .collect::<Vec<_>>()});
        talk.take(&page).unwrap();
        let batches = talk.batches();
        assert_eq!(
            batches.iter().map(Vec::len).collect::<Vec<_>>(),
            [[40; 11].as_slice(), &[10]].concat()
        );
        assert_eq!(batches[0][0]["id"], 1);
        assert_eq!(batches[11][9]["id"], 450);
    }

    #[test]
    fn each_conversation_is_a_batch_of_its_own() {
        let mut talk = Talk::after(0, MOST_LINES);
        // Three lines, a pause of exactly the gap, one more; then two over a minute past it.
        let minutes = [0, 1, 2, 7, 13, 14];
        let page = json!({"more": false, "exchanges": minutes.iter().enumerate()
            .map(|(n, at)| json!({"id": n + 1, "at_unix_ms": at * 60_000, "heard": "h"}))
            .collect::<Vec<_>>()});
        talk.take(&page).unwrap();
        let sizes: Vec<usize> = talk.batches().iter().map(Vec::len).collect();
        assert_eq!(sizes, [4, 2]);
    }

    #[test]
    fn the_talk_keeps_its_newest_lines_and_the_newest_id() {
        let mut talk = Talk::after(0, FIRST_LINES);
        let page = |from: u64, n: u64, more: bool| {
            json!({"ok": true, "more": more, "exchanges": (from..from + n)
                .map(|id| json!({"id": id, "at_unix_ms": id, "heard": format!("h{id}"), "said": ""}))
                .collect::<Vec<_>>()})
        };
        assert!(talk.take(&page(1, 150, true)).unwrap());
        assert!(!talk.take(&page(151, 100, false)).unwrap());
        assert_eq!(talk.lines.len(), crate::list::MOST_NEW);
        assert_eq!(talk.lines[0]["id"], 51);
        assert_eq!(talk.newest, 250);
        assert!(!talk.take(&json!({"exchanges": [], "more": true})).unwrap());
        assert!(talk.take(&json!({"ok": true})).is_err());
        let input = input(
            Some("now".into()),
            &["The person is called Sam.".to_owned()],
            &talk.batches()[4],
            |at| (at == 250).then(|| "late".to_owned()),
            vec![json!({"text": "a note"})],
        );
        assert_eq!(input["now"], "now");
        assert_eq!(input["list"][0], "The person is called Sam.");
        assert_eq!(
            input["talk"][39],
            json!({"heard": "h250", "said": "", "at": "late"})
        );
        assert_eq!(input["talk"][0], json!({"heard": "h211", "said": ""}));
        assert_eq!(input["notes"][0]["text"], "a note");
        // What it makes is what the engine takes.
        assert!(crate::list::ask(&input).is_ok());
    }
}
