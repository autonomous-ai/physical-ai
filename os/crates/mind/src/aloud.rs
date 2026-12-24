//! A line only the stream could tell was said to the lamp ("for me", `call/verdict`'s `for_me`),
//! answered by the talker (the PM on #12831, 24 Dec, c8030202562). Its yes comes seconds after its
//! words, when the voice has let its turn go, so nobody hands it over: the mind starts on the settled
//! verdict itself, with the words it kept from `hearing/line`. The answer is the one every line gets,
//! with every act a person may ask for. Only its way out differs: there is no turn to say it in, so
//! it goes by `voice/say`, a part at a time.

use crate::clauses::Clauses;
use crate::moment::{LineEnd, WHOLE_WITHIN};
use crate::{BEGINS_WITHIN, Heard, Line, Mind, SPOKEN_CHARS, new_id};
use pai_msgs::{CallKind, CallVerdict, CalledWhy, HearingLine, Went};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// The most bytes one `voice/say` takes (`pai_voice::say::MOST_WORDS_BYTES`).
const MOST_SAY_BYTES: usize = 900;
/// How often a wait for a part's end looks whether a newer line came.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// The line `verdict` leaves to the mind to start on by itself: settled as said to the lamp, on the
/// stream's word alone. Every other called line is the voice's to hand over, and a stop or a pause
/// asks for no answer.
pub fn ours(verdict: &CallVerdict) -> Option<&str> {
    (verdict.settled
        && verdict.called.open
        && verdict.called.why == Some(CalledWhy::ForMe)
        && !matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause)))
    .then_some(verdict.line.as_str())
}

/// A heard line as `mind/hear` would have handed it over; none for one with no words.
pub fn line_of(heard: HearingLine) -> Option<Line> {
    let words = heard.words.filter(|words| !words.trim().is_empty())?;
    Some(Line {
        line: heard.line,
        words,
        why: Some(CalledWhy::ForMe),
        who: heard.who,
        start_us: heard.start_us,
        // `hearing/line` is told once a line is over, so its words are never the early ones.
        early: false,
        cut: None,
        earlier: Vec::new(),
        care: heard.care,
    })
}

/// Reads `call/verdict` until `stop`, and has `mind` answer each line it leaves to it.
pub fn serve(
    bus: &pai_bus::Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let mut verdicts = crate::bus_door::subscribe_calls(bus, "mind_for_me")?;
    while !stop.load(Ordering::SeqCst) {
        let verdict = match verdicts.recv(READ_EVERY) {
            Ok(Some(message)) => message.parse::<CallVerdict>().ok(),
            Ok(None) => None,
            Err(error) => {
                eprintln!("pai-mind: call/verdict: {error}");
                std::thread::sleep(READ_EVERY);
                None
            }
        };
        let Some(verdict) = verdict.filter(|verdict| verdict.check().is_ok()) else {
            continue;
        };
        let Some(id) = ours(&verdict) else { continue };
        // Kept as it was heard, before anyone had judged it. None after a restart, or a forget.
        let Some(line) = mind.senses.heard_line(id).and_then(line_of) else {
            eprintln!("pai-mind: line {id}: the stream's, and its words aren't here");
            continue;
        };
        let mind = Arc::clone(&mind);
        runtime.spawn(async move { mind.hear_aloud(line).await });
    }
    Ok(())
}

/// Words the voice took: the ask, when, and how long they are.
#[derive(Clone)]
pub(crate) struct Said {
    pub ask: String,
    pub at: Instant,
    pub chars: usize,
}

/// Counts an answer being said aloud for as long as it is held.
struct Speaking<'a>(&'a AtomicU64);

impl<'a> Speaking<'a> {
    fn begin(count: &'a AtomicU64) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count)
    }
}

impl Drop for Speaking<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Mind {
    /// Whether an answer is being said by [`Self::hear_aloud`]: the voice has no turn for it, so
    /// `voice/now` doesn't say so, and a remark of the lamp's own would come between its parts.
    pub(crate) fn speaking_aloud(&self) -> bool {
        self.aloud.load(Ordering::SeqCst) > 0
    }

    /// Answers `line` as [`Self::hear`] does, its words said through `voice/say`. None when it has
    /// its answer already, or when a line begun after it was taken meanwhile: that one is what they
    /// say now, and its answer is never cut short for an older line.
    pub async fn hear_aloud(&self, line: Line) -> Option<Heard> {
        if self.has_begun(&line.line) || line.start_us < self.newest_start_us() {
            eprintln!(
                "pai-mind: line {}: the stream's, answered or passed by",
                line.line
            );
            return None;
        }
        let _speaking = Speaking::begin(&self.aloud);
        self.line_is(&line.line, LineEnd::Answering);
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        let id = new_id("d");
        let (out, words) = mpsc::channel(16);
        let (heard, ()) = tokio::join!(
            self.hear_as(turn, id.clone(), line, out, None),
            self.say_aloud(turn, &id, words)
        );
        Some(heard)
    }

    /// Says an answer's words as they are written: what comes with the first clause, then each part
    /// once the one before it is over, as the voice lets go of words that wait long to begin. A part refused, cut or never begun ends the answer, and so does a newer
    /// line: `words` closes, which stops the model.
    async fn say_aloud(&self, turn: u64, id: &str, mut words: mpsc::Receiver<String>) {
        let current = || self.newest.load(Ordering::SeqCst) == turn;
        let mut clauses = Clauses::default();
        let mut ready = VecDeque::new();
        let mut open = true;
        for n in 1.. {
            // The first part waits out what the lamp is saying of its own, or its time to begin
            // could pass behind a long remark.
            let before = self.last_say.lock().ok().and_then(|last| last.clone());
            if let Some(before) = before {
                // What is written meanwhile is read, or the model would wait for the voice.
                let over = self.said_whole(&before, current);
                tokio::pin!(over);
                let whole = loop {
                    tokio::select! {
                        whole = &mut over => break whole,
                        more = read(&mut words, &mut clauses, &mut ready), if open => open = more,
                    }
                };
                if n > 1 && !whole {
                    return;
                }
            }
            while open && ready.is_empty() {
                open = read(&mut words, &mut clauses, &mut ready).await;
            }
            if n == 1 {
                let whole = async {
                    while open {
                        open = read(&mut words, &mut clauses, &mut ready).await;
                    }
                };
                let _ = tokio::time::timeout(WHOLE_WITHIN, whole).await;
            }
            let Some(text) = part(&mut ready) else { return };
            if !current() {
                return;
            }
            let within = Duration::from_millis(crate::moment::ASK_MS);
            if self.say(id, n, text, &[], true, within).await.is_err() {
                return;
            }
        }
    }

    /// Whether the words `said` were said to their end, once the voice tells it (`robot/outcome`).
    /// No as soon as a newer line comes, and when nothing is told by the time they must be over.
    async fn said_whole(&self, said: &Said, current: impl Fn() -> bool) -> bool {
        let lasts = Duration::from_secs(said.chars as u64 / SPOKEN_CHARS) + BEGINS_WITHIN;
        let by = said.at + lasts;
        while current() && Instant::now() < by {
            let (actors, asked) = (self.actors.clone(), said.ask.clone());
            let look = Instant::now() + LOOK_EVERY;
            let told = tokio::task::spawn_blocking(move || actors.outcome(&asked, look)).await;
            match told {
                Ok(Some(told)) => return told.outcome == Went::Did,
                Ok(None) => {}
                Err(_) => return false,
            }
        }
        false
    }
}

/// Reads one piece of the answer into `ready`, a clause at a time. False once there is no more.
async fn read(
    words: &mut mpsc::Receiver<String>,
    clauses: &mut Clauses,
    ready: &mut VecDeque<String>,
) -> bool {
    let piece = words.recv().await;
    match &piece {
        Some(piece) => ready.extend(clauses.push(piece)),
        None => ready.extend(clauses.finish()),
    }
    piece.is_some()
}

/// As many of the clauses `ready` as one ask holds, on one line; none when there is none. A clause
/// too long for one is parted at a space.
fn part(ready: &mut VecDeque<String>) -> Option<String> {
    let mut text = String::new();
    while let Some(clause) = ready.pop_front() {
        let clause = clause.split_whitespace().collect::<Vec<_>>().join(" ");
        let room = MOST_SAY_BYTES - text.len() - usize::from(!text.is_empty());
        if clause.len() > room {
            if !text.is_empty() {
                ready.push_front(clause);
                break;
            }
            let fits = clause.floor_char_boundary(room);
            let at = clause[..fits].rfind(' ').unwrap_or(fits);
            ready.push_front(clause[at..].to_owned());
            return Some(clause[..at].to_owned());
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&clause);
    }
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_holds_whole_clauses_and_no_word_is_lost() {
        let mut ready: VecDeque<String> = ["One.\nTwo", "", "three."].map(String::from).into();
        assert_eq!(part(&mut ready).as_deref(), Some("One. Two three."));
        assert_eq!(part(&mut ready), None);
        // Two that don't fit together go apart; one too long is parted at a space, never in a word.
        let long = "caf\u{e9} ".repeat(170).trim().to_owned();
        let longer = "caf\u{e9} ".repeat(400).trim().to_owned();
        let mut ready: VecDeque<String> = [&long, &long, &longer].map(String::clone).into();
        let mut parts = Vec::new();
        while let Some(text) = part(&mut ready) {
            assert!(text.len() <= MOST_SAY_BYTES, "{}", text.len());
            parts.push(text);
        }
        assert_eq!(parts[..2], [long.clone(), long.clone()]);
        let all = parts.join(" ");
        assert_eq!(all.split_whitespace().count(), 170 + 170 + 400);
        assert!(all.split_whitespace().all(|word| word == "caf\u{e9}"));
    }

    #[test]
    fn only_a_line_settled_on_the_streams_word_is_started_on() {
        let verdict = |why: &str, settled: bool, kind: Option<&str>| -> CallVerdict {
            serde_json::from_value(serde_json::json!({"line": "h-1.2-3",
                "called": {"open": true, "why": why}, "waited_ms": 9, "at_us": 9,
                "settled": settled, "kind": kind}))
            .unwrap()
        };
        assert_eq!(ours(&verdict("for_me", true, None)), Some("h-1.2-3"));
        assert_eq!(ours(&verdict("for_me", false, None)), None);
        assert_eq!(ours(&verdict("for_me", true, Some("stop"))), None);
        for why in ["name", "window", "touch"] {
            assert_eq!(ours(&verdict(why, true, None)), None, "{why}");
        }
    }
}
