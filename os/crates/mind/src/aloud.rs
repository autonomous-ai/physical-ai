//! A line only the model could tell was said to the lamp ("for me", `call/verdict`'s `for_me`),
//! answered by the talker (the PM on #12831, 24 Dec, c8030202562). Its yes comes after its
//! words, when the voice has let its turn go, so nobody hands it over: the mind starts on the settled
//! verdict itself, with the words it kept from `hearing/line`. The answer is the one every line gets,
//! with every act a person may ask for. Only its way out differs: there is no turn to say it in, so
//! it goes by `voice/say`, a part at a time.

use crate::clauses::Clauses;
use crate::moment::{LineEnd, WHOLE_WITHIN};
use crate::{BEGINS_WITHIN, Heard, Line, Mind, SPOKEN_CHARS, clock, new_id};
use pai_msgs::{CallKind, CallVerdict, Called, CalledWhy, EarlierLine, HearingLine, Went};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

/// The most bytes one `voice/say` takes (`pai_voice::say::MOST_WORDS_BYTES`).
const MOST_SAY_BYTES: usize = 900;
/// How often a wait for a part's end looks whether a newer line came.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// The line `verdict` leaves to the mind to start on by itself: settled as said to the lamp, on the
/// model's word alone. Every other called line is the voice's to hand over, and a stop or a pause
/// asks for no answer.
pub fn ours(verdict: &CallVerdict) -> Option<&str> {
    (verdict.settled
        && verdict.called.open
        && verdict.called.why == Some(CalledWhy::ForMe)
        && !matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause)))
    .then_some(verdict.line.as_str())
}

/// A heard line as `mind/hear` would have handed it over, with what its settled `verdict` says of it;
/// none for one with no words.
pub fn line_of(heard: HearingLine, verdict: &CallVerdict) -> Option<Line> {
    let words = heard.words.filter(|words| !words.trim().is_empty())?;
    Some(Line {
        line: heard.line,
        words,
        why: Some(CalledWhy::ForMe),
        who: heard.who,
        start_us: heard.start_us,
        early: heard.sound.is_some_and(|sound| sound.early),
        face: heard.face,
        cut: None,
        earlier: Vec::new(),
        care: heard.care,
        was: Some(verdict.into()),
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
        let Some(id) = ours(&verdict) else {
            if verdict.settled {
                mind.drop_begun(&verdict.line, "not_called");
            }
            continue;
        };
        // Kept as it was heard, before anyone had judged it. None after a restart, or a forget.
        let heard = mind.senses.heard_line(id);
        let Some(line) = heard.and_then(|heard| line_of(heard, &verdict)) else {
            eprintln!("pai-mind: line {id}: for the lamp, and its words aren't here");
            mind.drop_begun(id, "no_words");
            continue;
        };
        let mind = Arc::clone(&mind);
        runtime.spawn(async move {
            let id = line.line.clone();
            mind.hear_aloud(line).await;
            // Ended before it was asked about, by a stop, a forget or an answer it went along with.
            mind.drop_begun(&id, "ended");
        });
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

/// Counts one in `count` for as long as it is held.
pub(crate) struct Counted<'a>(&'a AtomicU64);

impl<'a> Counted<'a> {
    pub(crate) fn begin(count: &'a AtomicU64) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A line of the stream's that nobody has answered yet, and when it came here.
#[derive(Clone)]
pub(crate) struct Waiting {
    line: Line,
    at_us: u64,
    /// The line of the voice's it went along with, and whether that one has been answered: the next
    /// line tells whether anybody heard the answer.
    with: Option<(String, bool)>,
}

/// A line of the voice's being answered, with the lines that went along with it. However that ends,
/// they are answered with it or wait by themselves again.
pub(crate) struct Along<'a> {
    mind: &'a Mind,
    line: String,
    pub(crate) answered: bool,
}

impl Drop for Along<'_> {
    fn drop(&mut self) {
        if let Ok(mut waiting) = self.mind.waiting.lock() {
            for one in waiting.iter_mut() {
                one.with
                    .take_if(|(line, _)| *line == self.line && !self.answered);
                if let Some((line, over)) = &mut one.with {
                    *over |= *line == self.line;
                }
            }
        }
    }
}

impl Mind {
    /// Whether an answer is being said by [`Self::hear_aloud`]: the voice has no turn for it, so
    /// `voice/now` doesn't say so, and a remark of the lamp's own would come between its parts.
    pub(crate) fn speaking_aloud(&self) -> bool {
        self.aloud.load(Ordering::SeqCst) > 0
    }

    /// Answers `line` as [`Self::hear`] does, its words said through `voice/say`. One begun after
    /// the line answered now ends that answer, as any newer line does, and is told of what then
    /// still has none; an older one waits until the newer has been answered, and never cuts it.
    /// None when the line has its answer already, went beside a newer one, or was ended by a stop.
    pub async fn hear_aloud(&self, line: Line) -> Option<Heard> {
        if self.has_begun(&line.line) {
            eprintln!("pai-mind: line {}: the stream's, answered", line.line);
            return None;
        }
        let (id, start_us) = (line.line.clone(), line.start_us);
        self.line_is(&id, LineEnd::Answering);
        self.wait_for_an_answer([Waiting {
            line,
            at_us: clock::now_us(),
            with: None,
        }]);
        if start_us > self.newest_start_us() {
            self.newest.fetch_add(1, Ordering::SeqCst);
        }
        loop {
            let turn = self.aloud_turn.lock().await;
            self.let_go_of_the_waiting();
            if !self.waits(&id) {
                return None;
            }
            // Gone along with a line of the voice's: that answer is to both, if it comes.
            let along = !self.all_waiting().iter().any(|line| line.line == id);
            if along || start_us < self.newest_start_us() && self.still_answering().await {
                drop(turn);
                tokio::time::sleep(LOOK_EVERY).await;
                continue;
            }
            let (heard, whole) = self.answer_aloud(self.all_waiting()).await?;
            // Ended by a newer line with none of it heard: still to be answered, with that one if it
            // took it along, or after it. Or by a stop said before this line, for an older one.
            if whole || !self.waits(&id) {
                return Some(heard);
            }
        }
    }

    /// The lines of the stream's that no answer was heard to go beside `line`, a newer one, so they
    /// are answered with it (contract 0.117's `earlier`). They wait until that answer was heard: the
    /// voice knows nothing of them, and tells of `line` alone when it was not.
    pub(crate) fn take_along(&self, line: &mut Line) -> Along<'_> {
        self.let_go_of_the_waiting();
        let along = Along {
            mind: self,
            line: line.line.clone(),
            answered: false,
        };
        let Ok(mut waiting) = self.waiting.lock() else {
            return along;
        };
        let cut = line.cut.as_ref().filter(|cut| cut.unheard);
        let unheard = |id: &String| {
            line.earlier.iter().any(|one| one.line == *id) || cut.is_some_and(|cut| cut.line == *id)
        };
        // Answered with a line the voice says nothing more of: heard.
        waiting.retain(|one| !matches!(&one.with, Some((with, true)) if !unheard(with)));
        let mut lines = Vec::new();
        for one in waiting.iter_mut() {
            if one.line.start_us < line.start_us {
                one.with = Some((line.line.clone(), false));
                lines.push(one.line.clone());
            }
        }
        drop(waiting);
        lines.retain(|one| !line.earlier.iter().any(|earlier| earlier.line == one.line));
        line.care |= lines.iter().any(|one| one.care);
        line.earlier.extend(lines.iter().map(earlier));
        line.earlier.sort_by_key(|earlier| earlier.start_us);
        along
    }

    /// `line` with the older ones that still wait, as [`Self::answer_aloud`] would answer it now.
    pub(crate) fn with_the_waiting(&self, line: Line) -> Line {
        let mut lines = self.all_waiting();
        lines.retain(|one| one.line != line.line && one.start_us < line.start_us);
        lines.push(line.clone());
        together(&lines).unwrap_or(line)
    }

    /// Every line that waits by itself, the oldest first.
    fn all_waiting(&self) -> Vec<Line> {
        let waiting = self.waiting.lock();
        let mut lines: Vec<Line> = waiting.map_or_else(
            |_| Vec::new(),
            |waiting| {
                let alone = waiting.iter().filter(|one| one.with.is_none());
                alone.map(|one| one.line.clone()).collect()
            },
        );
        lines.sort_by_key(|line| line.start_us);
        lines
    }

    fn wait_for_an_answer(&self, lines: impl IntoIterator<Item = Waiting>) {
        if let Ok(mut waiting) = self.waiting.lock() {
            for line in lines {
                if !waiting.iter().any(|one| one.line.line == line.line.line) {
                    waiting.push(line);
                }
            }
        }
    }

    /// Whether `line` still has no answer, waiting by itself or gone along with another.
    pub(crate) fn waits(&self, line: &str) -> bool {
        let open = |one: &Waiting| one.line.line == line && !matches!(one.with, Some((_, true)));
        let waiting = self.waiting.lock();
        waiting.is_ok_and(|waiting| waiting.iter().any(open))
    }

    /// `lines` wait no more: those of them that did.
    fn answered(&self, lines: &[String]) -> Vec<Waiting> {
        let waiting = self.waiting.lock();
        waiting.map_or_else(
            |_| Vec::new(),
            |mut waiting| {
                let these = waiting.extract_if(.., |one| lines.contains(&one.line.line));
                these.collect()
            },
        )
    }

    /// Lets go of what need not be answered any more: what was said before the person's own stop
    /// or "wait", or before a forget, and what they asked for that was already asked of an actor.
    fn let_go_of_the_waiting(&self) {
        let forgot_us = self.senses.forgot_us();
        if let Ok(mut waiting) = self.waiting.lock() {
            waiting.retain(|one| {
                one.at_us > forgot_us
                    && !self.ended_since(&one.line)
                    && !self.held.has_acted(&one.line.line)
            });
        }
    }

    /// Whether the person said stop or "wait" (`call/verdict`), or pressed stop (`act/request`), after
    /// a line asked at `said_us`. The stop's own line, which may ask more, is no older than the stop.
    /// The voice ends by it only what it is saying.
    /// So does a mute, of every line that began before it: the line it cut may be told as over
    /// a little after it.
    fn ended_since(&self, line: &Line) -> bool {
        self.senses.stopped_us() > line.said_us() || self.senses.shut_us() > line.start_us
    }

    /// Returns once the person has ended what `line` asked, by a stop, a "wait" or a mute.
    pub(crate) async fn until_ended(&self, line: &Line) {
        ended(&|| !self.ended_since(line)).await;
    }

    /// Whether a line is being answered, or its answer is still being said.
    async fn still_answering(&self) -> bool {
        if self.answering.load(Ordering::SeqCst) > 0 {
            return true;
        }
        let senses = self.senses.clone();
        let own = tokio::task::spawn_blocking(move || senses.own_lines()).await;
        self.still_saying(&own.unwrap_or_default()).is_some()
    }

    /// One answer to `lines`, the oldest first, made and said: and whether neither a newer line nor
    /// a stop ended it. None for no line.
    async fn answer_aloud(&self, lines: Vec<Line>) -> Option<(Heard, bool)> {
        let line = together(&lines)?;
        let oldest = lines.first()?.clone();
        let ids: Vec<String> = lines.iter().map(|one| one.line.clone()).collect();
        let _speaking = Counted::begin(&self.aloud);
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        let id = new_id("d");
        let (out, words) = mpsc::channel(16);
        let (told, heard) = oneshot::channel();
        let newest = || self.newest.load(Ordering::SeqCst) == turn;
        let (heard, ()) = tokio::join!(
            self.hear_as(turn, id.clone(), line, out, None, Some(heard)),
            async {
                let on = || newest() && !self.ended_since(&oldest);
                let mut taken = Vec::new();
                let said = self.say_aloud(&id, &ids, on, words, &mut taken).await;
                if said == Some(false) || self.ended_since(&oldest) {
                    // The voice refused its words, or never began them: the lines still wait, and the
                    // next one is told so. So does one begun after the stop that ended the answer.
                    self.wait_for_an_answer(taken);
                } else if newest() {
                    self.answered(&ids);
                }
                self.let_go_of_the_waiting();
                let _ = told.send(said == Some(true));
            }
        );
        Some((heard, newest() && !self.ended_since(&oldest)))
    }

    /// Says an answer's words as they are written: what comes with the first clause, then each part
    /// once the one before it is over, as the voice lets go of words that wait long to begin. A part
    /// refused, cut or never begun ends the answer, and so does the end of `on`, by a newer line or
    /// a stop: `words` closes, which stops the model. Whether any of it was said: none when the
    /// voice was given nothing. `taken`: the lines that wait no more, as the voice took its words.
    async fn say_aloud(
        &self,
        id: &str,
        lines: &[String],
        on: impl Fn() -> bool,
        mut words: mpsc::Receiver<String>,
        taken: &mut Vec<Waiting>,
    ) -> Option<bool> {
        let mut clauses = Clauses::default();
        let mut ready = VecDeque::new();
        let mut open = true;
        // The first part waits out what the lamp is saying of its own, or its time to begin could
        // pass behind a long remark.
        let before = self.last_say.lock().ok().and_then(|last| last.clone());
        if let Some(before) = before {
            // What is written meanwhile is read, or the model would wait for the voice.
            let over = self.said_out(&before, &on);
            tokio::pin!(over);
            loop {
                tokio::select! {
                    _ = &mut over => break,
                    more = read(&mut words, &mut clauses, &mut ready), if open => open = more,
                }
            }
        }
        // The newest: the decision's `also` has the others.
        let to = crate::acts::SaidFor::answering(lines.last().map(String::as_str));
        let mut said = None;
        for n in 1.. {
            while open && ready.is_empty() {
                open = tokio::select! {
                    more = read(&mut words, &mut clauses, &mut ready) => more,
                    () = ended(&on) => return said,
                };
            }
            if n == 1 {
                let whole = async {
                    while open {
                        open = read(&mut words, &mut clauses, &mut ready).await;
                    }
                };
                let _ = tokio::time::timeout(WHOLE_WITHIN, whole).await;
            }
            let Some(text) = part(&mut ready) else {
                return said;
            };
            if !on() {
                return said;
            }
            let part = Said {
                ask: crate::moment::say_id(id, n),
                at: Instant::now(),
                chars: text.chars().count(),
            };
            let within = Duration::from_millis(crate::moment::ASK_MS);
            let Ok(goal) = self.say(id, n, text, &[], to, within).await else {
                // Refused at the first part, nobody heard any of it.
                return said.or(Some(false));
            };
            if n == 1 {
                *taken = self.answered(lines);
            }
            let mut over = {
                let over = self.said_out(&part, &on);
                tokio::pin!(over);
                loop {
                    tokio::select! {
                        went = &mut over => break went,
                        more = read(&mut words, &mut clauses, &mut ready), if open => open = more,
                    }
                }
            };
            // Ended before it was over: these words may not have begun, and the voice would still
            // say them.
            if over.is_none() && !on() {
                self.unsay(id, n, goal).await;
                over = self
                    .how_it_went(&part.ask, Instant::now() + crate::acts::ASK_LIMIT)
                    .await;
            }
            if n == 1 {
                said = Some(over != Some(Went::Dropped));
            }
            if over != Some(Went::Did) {
                return said;
            }
        }
        said
    }

    /// How the words `said` went, once it is told. None as soon as `on` ends, and when nothing is
    /// told by the time they must be over.
    async fn said_out(&self, said: &Said, on: &impl Fn() -> bool) -> Option<Went> {
        let lasts = Duration::from_secs(said.chars as u64 / SPOKEN_CHARS) + BEGINS_WITHIN;
        let by = said.at + lasts;
        while on() && Instant::now() < by {
            let went = self
                .how_it_went(&said.ask, Instant::now() + LOOK_EVERY)
                .await;
            if went.is_some() {
                return went;
            }
        }
        None
    }

    /// How the words asked as `ask` went, if it is told by `by`: by the voice (`robot/outcome`), an
    /// event that may be lost, or else by the lamp's last acts in the world view, which are kept.
    async fn how_it_went(&self, ask: &str, by: Instant) -> Option<Went> {
        let (actors, senses, ask) = (self.actors.clone(), self.senses.clone(), ask.to_owned());
        tokio::task::spawn_blocking(move || match actors.outcome(&ask, by) {
            Some(told) => Some(told.outcome),
            None => kept_outcome(&senses.world()?, &ask),
        })
        .await
        .ok()
        .flatten()
    }
}

/// How the ask `ask` went, by the world view's `self`: its last acts, or those that never began.
fn kept_outcome(world: &Value, ask: &str) -> Option<Went> {
    let acts = ["last", "passed"]
        .into_iter()
        .filter_map(|key| world["self"][key].as_array());
    let act = acts.flatten().find(|act| act["ask"] == ask)?;
    serde_json::from_value(act["outcome"].clone()).ok()
}

/// Returns once `on` is over.
async fn ended(on: &impl Fn() -> bool) {
    while on() {
        tokio::time::sleep(LOOK_EVERY).await;
    }
}

/// The last of `lines`, with the others beside it, as one to answer. None for no line.
fn together(lines: &[Line]) -> Option<Line> {
    let (newest, older) = lines.split_last()?;
    let mut line = newest.clone();
    line.care |= older.iter().any(|one| one.care);
    line.earlier = older.iter().map(earlier).collect();
    Some(line)
}

/// `line` as one that goes beside a newer.
fn earlier(line: &Line) -> EarlierLine {
    EarlierLine {
        line: line.line.clone(),
        words: line.words.clone(),
        who: line.who,
        called: Called {
            open: true,
            why: line.why,
        },
        start_us: line.start_us,
        early: line.early,
        face: line.face.clone(),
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
        if clause.is_empty() {
            continue;
        }
        let taken = text.len() + usize::from(!text.is_empty());
        let room = MOST_SAY_BYTES.saturating_sub(taken);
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
        // One that fills a part to its last byte leaves the next to a part of its own.
        let full = "a".repeat(MOST_SAY_BYTES);
        let mut ready: VecDeque<String> = [full.as_str(), "b"].map(String::from).into();
        assert_eq!(part(&mut ready), Some(full));
        assert_eq!(part(&mut ready).as_deref(), Some("b"));
        // Two that don't fit together go apart; one too long is parted at a space, never in a word.
        let long = "caf\u{e9} ".repeat(140).trim().to_owned();
        let longer = "caf\u{e9} ".repeat(400).trim().to_owned();
        let mut ready: VecDeque<String> = [&long, &long, &longer].map(String::clone).into();
        let mut parts = Vec::new();
        while let Some(text) = part(&mut ready) {
            assert!(text.len() <= MOST_SAY_BYTES, "{}", text.len());
            parts.push(text);
        }
        assert_eq!(parts[..2], [long.clone(), long.clone()]);
        let all = parts.join(" ");
        assert_eq!(all.split_whitespace().count(), 140 + 140 + 400);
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
