//! What a line lets the lamp off, of what was asked of it from then on (contract 0.419). "You can talk to me again" is
//! a may: the talk says "okay" to it and mostly calls nothing, and the thinking, told of the wish in each moment, stays
//! quiet for good. Told that it holds, it went by it in 21 to 26 of 30 after such a line (27 Dec, #12992).
//!
//! - **A question of its own,** beside the answer, and only where something stands. In the whole talk it is one of a
//!   hundred things to see to; asked by itself it has what it needs and nothing more: what stands, and the line.
//! - **That a wish binds the lamp and not the person** is told with it. Without it "Turn the light down" was read as
//!   the end of "speak only when asked", as somebody spoke (Bench M2 (b)'s count: 13 of 48 such lines, with it 2).
//! - **All of them at once, by number,** or "you can talk to me again" ends "call them Captain" too.
//! - **It thinks before it answers,** on the thinking's model: without that it ended 11 wishes at 96 everyday lines
//!   (Bench M2 (b)), with it none, and saw 27 let-offs of 30 in place of 22. It takes 6 s, 17 s nine times in ten.
//!   Nobody waits for the words, and the answer counts for its own line, whatever was said since.
//! - **What it is about** is told in its first words: a robot at home, and no riddle. "The lamp they live with" was
//!   taken for one with a genie in it, and what they said for a trick to be seen through. It thought on until its room
//!   was up in 12 of 216, and in five of eight where the day's date stood in the question.
//! - **Where it brings no answer it is asked once more,** as whether they asked for a wish is ([`crate::asked_for`]): thought about until
//!   its room was up it said nothing of any wish, and that was taken for "all of them stand". "The meeting is over, you may talk now.",
//!   "Okay, I'm back.", and it kept quiet of itself from there on (the lamp, 30 Dec, no answer in 3 of 10, known after 65 to 90 s). So the
//!   second asking doesn't wait for that: it begins as the words of the answer are out and this is still open, and its answer is held until the
//!   first has come to nothing ([`ends`]).
//! - **What they went on to say meanwhile** counts with it: "No, wait, not yet.", "When Ben's gone.", "And turn the light
//!   down." A line whose question is still open is asked again in the next one's of the same person, and its own answer
//!   counts for nothing then ([`Open`]). One that a line after it took back is over as every act of an answer is.
//! - **Only this once** is an answer of its own, and changes nothing. So is **only later**: with no place for it "But only
//!   from tomorrow on." and "When Ben's gone." ended the wish at once in 17 of 30, with it in one (Qwen, 27 Dec).
//! - **What it is still in doubt of** stands on the list too, behind the rest ([`crate::asked_for`]): a wish it let go of, as maybe
//!   nobody had made it, and owes them the question about. "You can talk again" settles that as well, and while this is asked, the
//!   other question waits. Without it they heard "did you mean me, from now on?" ten seconds after they had ended it (28 Dec).
//! - **Taken back after the answer,** by the function the talk has for it and as whose it is. One that the answer took
//!   back itself, or put another in the place of, is on the list no more, and memory finds nothing.
use crate::acts::{self, NOT_ANY_MORE};
use crate::asked_for::Of;
use crate::model::{Ask, Call, Model, Piece};
use crate::remembered::Wish;
use crate::said::one_persons;
use crate::{Line, Mind};
use serde_json::{Value, json};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, watch};
use tokio::task::AbortHandle;

const QUESTION: &str = include_str!("let_off.md");

/// The longest of 648 took 72 s, and nobody waits for it. A service that hangs holds nothing.
pub(super) const WITHIN: Duration = Duration::from_secs(90);

/// The wishes a line is asked about: what stands, and behind it what is still in doubt.
pub(crate) type AskedOf = (Vec<Wish>, Vec<Of>);

/// What somebody said whose question isn't answered yet, oldest first, each line with its id: their next line is asked
/// together with it, in its place. Dropped, for that or as something was forgotten, its question is closed at the model too:
/// its answer would count for nothing. One that came to nothing stays, its words with it: they are asked about with the next line
/// ([`Mind::take_back_let_off`]).
pub(crate) struct Open {
    pub turn: u64,
    pub face: Option<String>,
    pub voice: Option<u64>,
    pub said: Vec<(String, String)>,
    /// What they had said before that, when, and nobody could tell what became of it.
    pub before: Vec<(String, u64)>,
    /// When the newest of `said` was said.
    pub said_us: u64,
    /// What stood as it was asked, by what takes each back.
    pub of: Vec<pai_msgs::memory_asked::TakeBack>,
    /// And what was in doubt then.
    pub of_doubt: Vec<Of>,
    /// The newest forget as what it asks was read: after a later one it is asked no more, and nobody's line takes it along.
    pub forgot_us: u64,
    pub asking: Asking,
}

impl Open {
    /// Whether it is known whose words these are, by their face or by their voice.
    fn is_known(&self) -> bool {
        self.face.is_some() || self.voice.is_some()
    }

    /// Whether they are surely the same one's as a line `by` a face and a voice: one of the two is known of both, and the same.
    fn is_surely_by(&self, by: (&Option<String>, Option<u64>)) -> bool {
        match (&self.face, by.0) {
            (Some(one), Some(other)) => one == other,
            _ => self.voice.is_some() && self.voice == by.1,
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.asking.producer.abort();
    }
}

/// Which of the wishes a line was told with it lets the lamp off, as places in their list.
/// The talk and any job from this line use the same answer. Dropping a job's
/// reader leaves the question alive for the talk, which alone changes memory.
#[derive(Clone)]
pub(crate) struct Asking {
    answer: watch::Receiver<Option<Vec<usize>>>,
    pub(super) producer: AbortHandle,
    /// Removals the talk withheld on this line. Only its copy can change memory.
    pub(super) held: Vec<pai_msgs::memory_asked::TakeBack>,
    /// When the next line takes over, the job follows the combined
    /// question. Only the talk attached to that turn changes memory.
    latest: Arc<std::sync::Mutex<Numbered>>,
    /// The words of the answer to its line are out ([`ends`]).
    out: Arc<Notify>,
}

#[derive(Clone)]
struct Numbered {
    answer: watch::Receiver<Option<Vec<usize>>>,
    wishes: Vec<pai_msgs::memory_asked::TakeBack>,
}

impl Asking {
    pub(crate) fn new(
        previous: Option<&Self>,
        wishes: &[Wish],
        out: Arc<Notify>,
        answer: impl Future<Output = Option<Vec<usize>>> + Send + 'static,
    ) -> Self {
        let (send, receive) = watch::channel(None);
        let producer = tokio::spawn(async move {
            let _ = send.send(answer.await);
        });
        let numbered = Numbered {
            answer: receive.clone(),
            wishes: wishes.iter().map(|wish| wish.back.clone()).collect(),
        };
        let latest = match previous {
            Some(old) => {
                let latest = old.latest.clone();
                *latest.lock().unwrap_or_else(|e| e.into_inner()) = numbered;
                latest
            }
            None => Arc::new(std::sync::Mutex::new(numbered)),
        };
        Self {
            answer: receive,
            producer: producer.abort_handle(),
            held: Vec::new(),
            latest,
            out,
        }
    }

    /// Only a wish still on the superseding list, by memory id, can
    /// travel. Its position need not be the same on the new list.
    pub(super) async fn standing(&self) -> Option<Vec<pai_msgs::memory_asked::TakeBack>> {
        loop {
            let Numbered { mut answer, wishes } = self.latest.lock().ok()?.clone();
            let over = answer
                .wait_for(Option::is_some)
                .await
                .ok()
                .and_then(|a| a.clone());
            if answer.same_channel(&self.latest.lock().ok()?.answer) {
                let over = over?;
                return Some(
                    wishes
                        .into_iter()
                        .enumerate()
                        .filter_map(|(n, wish)| (!over.contains(&n)).then_some(wish))
                        .collect(),
                );
            }
        }
    }

    /// It is over, and nobody could tell.
    pub(crate) fn came_to_nothing(&self) -> bool {
        self.producer.is_finished() && self.answer.borrow().is_none()
    }

    /// Cancellation leaves the question unanswered. Only an answer can
    /// tell the job that every wish still stands.
    pub(crate) async fn removed(&self) -> Option<Vec<usize>> {
        let mut answer = self.answer.clone();
        let ready = answer.wait_for(Option::is_some).await;
        ready.ok().and_then(|a| a.clone())
    }
}

pub(crate) fn quoted(words: &str) -> String {
    let words = words.trim().replace('"', "'").replace(['\n', '\r'], " ");
    format!("\"{words}\"")
}

/// The question of `words`, said at `said_us`, with what stands and behind it what is in `doubt`; and with what they had said `earlier`, each with how
/// long before: "Talk as much as you like tonight." in one breath with "Good morning." would end for good what was let off for a night.
fn ask(
    (wishes, doubt): (&[Wish], &[Of]),
    words: &str,
    earlier: &[(String, u64)],
    said_us: u64,
) -> Ask {
    // What is to be done once, when something happens, is nothing the lamp keeps to now: "I'm back!" ends no such one.
    let each = wishes.iter().enumerate().filter(|(_, wish)| !wish.once);
    let each = each.map(|(at, wish)| (at, &wish.text));
    let behind = (wishes.len()..).zip(doubt.iter().map(|of| &of.kept));
    let each = each.chain(behind);
    let each = each.map(|(at, text)| format!("{}. {}", at + 1, quoted(text)));
    let each = each.collect::<Vec<_>>().join("\n");
    // Each place is filled once: words that look like one stay words.
    let fill = |text: &str, place: &str, with: &str| text.replacen(place, with, 1);
    let (before, after) = QUESTION.split_once("{words}").unwrap_or((QUESTION, ""));
    let earlier = earlier.iter().map(|(words, at_us)| {
        let ago = crate::now::for_how_long(said_us.saturating_sub(*at_us));
        let words = quoted(words);
        format!(
            "{ago} ago the person said to the robot: {words}. Nobody knows yet what became of it.\n"
        )
    });
    let (stands, now) = before.split_once("{earlier}").unwrap_or((before, ""));
    let earlier = earlier.collect::<String>();
    let text = fill(stands, "{wishes}", &each) + &earlier + now + &quoted(words) + after.trim_end();
    Ask {
        messages: vec![json!({"role": "user", "content": text})],
        ..Ask::default()
    }
    .of(
        "which let-offs stand",
        50 * (wishes.len() + doubt.len()) as u32,
    )
}

/// The places the answer calls over: "1 stands", "2 over", a line each. Its number and the first word say it; a
/// reason may stand behind them. Any other line says nothing, and with no line that says something of a wish it is no answer.
fn over(answer: &str, wishes: usize) -> Option<Vec<usize>> {
    let one = |line: &str| {
        let mut words = line
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty());
        let number: usize = words.next()?.parse().ok()?;
        let over = words.next()?.eq_ignore_ascii_case("over");
        (1..=wishes).contains(&number).then(|| (number - 1, over))
    };
    let said: Vec<(usize, bool)> = answer.lines().filter_map(one).collect();
    let mut over: Vec<usize> = (said.iter().filter(|(_, over)| *over))
        .map(|(at, _)| *at)
        .collect();
    over.sort_unstable();
    over.dedup();
    (!said.is_empty()).then_some(over)
}

/// What `line` ends, as places in the list of `most`. Asked once more where no answer came, and beside the first as soon as the words of the
/// answer are `out` with that still open: that it brings none is known only after a minute. The second one is held until then: a line is judged by
/// one answer thought through, and not by the quicker of two (Builder 3 on #13165). Both have the time of one, as a job of theirs waits for this
/// too ([`Asking::standing`]). None where neither brought one.
async fn ends(
    model: &dyn Model,
    ask: &Ask,
    most: usize,
    line: &str,
    within: Duration,
    out: &Notify,
) -> Option<Vec<usize>> {
    let until = tokio::time::Instant::now() + within;
    let one = |more: &'static str| async move {
        if !more.is_empty() {
            // The first one took all there was.
            if tokio::time::Instant::now() >= until {
                return None;
            }
            eprintln!("pai-mind: line {line}: what it lets the lamp off is asked once more");
        }
        let began = std::time::Instant::now();
        // Losing the model stream is no more an answer than cancelling it.
        let answer = tokio::time::timeout_at(until, answered(model, ask.clone())).await;
        let answer = answer.ok().flatten();
        let ends = answer.and_then(|answer| over(&answer, most));
        if ends.is_none() {
            let ms = began.elapsed().as_millis();
            eprintln!(
                "pai-mind: line {line}: what it lets the lamp off: no answer ({ms} ms){more}"
            );
        }
        ends
    };
    let (mut first, mut second) = (pin!(one("")), pin!(one(", asked once more")));
    tokio::select! {
        biased;
        ends = &mut first => return match ends {
            None => second.await,
            ends => ends,
        },
        () = out.notified() => {}
    }
    let mut held = None;
    loop {
        tokio::select! {
            biased;
            ends = &mut first => return match (ends, held) {
                (None, None) => second.await,
                (None, Some(held)) => held,
                (ends, _) => ends,
            },
            ends = &mut second, if held.is_none() => held = Some(ends),
        }
    }
}

pub(crate) async fn answered(model: &dyn Model, ask: Ask) -> Option<String> {
    let (mut pieces, mut text) = (model.ask(ask), String::new());
    loop {
        match pieces.recv().await? {
            Piece::Text(more) => text.push_str(&more),
            Piece::Done => return Some(text),
            _ => return None,
        }
    }
}

impl Mind {
    /// The model that thinks before it answers ([`crate::route::thinking_first`]), for a question nobody waits for. With
    /// none, no line is asked what it lets the lamp off.
    pub fn thinks_first_with(&self, model: Arc<dyn Model>) {
        let _ = self.thinks_first.set(model);
    }

    /// Asks beside its answer what `line` lets the lamp off of `wishes` and of what is in `doubt`; none where there is neither, for
    /// a program's note and for a care turn, nor where something was forgotten since `forgot_us`, as the wishes were read.
    pub(crate) fn ask_let_off(
        &self,
        turn: u64,
        line: &Line,
        (wishes, doubt): (&[Wish], &[Of]),
        forgot_us: u64,
    ) -> Option<Asking> {
        if wishes.iter().all(|wish| wish.once) && doubt.is_empty() || line.is_note() || line.care {
            return None;
        }
        let model = Arc::clone(self.thinks_first.get()?);
        // The list is of whoever said the newest line: what somebody else said before it lets nothing on it go.
        let by = (&line.face, line.told_apart_by());
        let theirs = line.said().theirs().pieces.into_iter();
        let now: Vec<_> = (theirs)
            .map(|piece| {
                let words = piece.to_it().to_owned();
                (piece.line, words)
            })
            .collect();
        let mut open = self.let_off_open.lock().ok()?;
        let newest_us = self.senses.forgot_us();
        open.retain(|one| one.forgot_us >= newest_us);
        if forgot_us < newest_us {
            return None;
        }
        // Words that wait for their next line wait for somebody known: two whom nobody can tell are taken for one while a question is open, which
        // is seconds, and not for hours.
        let same = |one: &Open| match one.asking.came_to_nothing() {
            true => one.is_surely_by(by),
            false => one_persons((&one.face, one.voice), by),
        };
        let at = open.iter().position(same);
        // Pass the replacement to any waiting job before closing the old stream.
        let mut prior = at.map(|at| open.remove(at));
        let mut before =
            (prior.as_mut()).map_or_else(Vec::new, |one| std::mem::take(&mut one.before));
        if let Some(one) = &mut prior {
            if one.asking.came_to_nothing() {
                let words = std::mem::take(&mut one.said).into_iter();
                let words = words.map(|(_, words)| words).collect::<Vec<_>>();
                before.push((words.join("\n"), one.said_us));
            }
            // They say nothing of what was asked of the lamp since: "be quiet until lunch" isn't over by the "you can talk again" before it. Nor
            // where the line that asked for it is still asked about itself, nor of a wish in doubt since: ended by them, they'd never be asked
            // whether they meant it (Radio and Hear 2 on #13165). An older one they would have ended stands then too: they say it once more.
            if !wishes.iter().all(|wish| one.of.contains(&wish.back))
                || !doubt.iter().all(|of| one.of_doubt.contains(of))
            {
                before.clear();
            }
        }
        let mut said = prior
            .as_mut()
            .map_or_else(Vec::new, |one| std::mem::take(&mut one.said));
        said.retain(|(id, _)| now.iter().all(|(line, _)| line != id));
        said.extend(now);
        let words: Vec<_> = said.iter().map(|(_, words)| words.as_str()).collect();
        let (ask, most) = (
            ask((wishes, doubt), &words.join("\n"), &before, line.said_us()),
            wishes.len() + doubt.len(),
        );
        let (id, out) = (line.line.clone(), Arc::new(Notify::new()));
        let words_out = Arc::clone(&out);
        let prior_asking = prior.as_ref().map(|one| &one.asking);
        let asking = Asking::new(prior_asking, wishes, out, async move {
            ends(model.as_ref(), &ask, most, &id, WITHIN, &words_out).await
        });
        // Their voice stays known behind a word nobody can tell the voice of: else the next one's line would be taken for theirs.
        // Not their face: one they no longer show would part them from their own next word.
        let known = prior.as_ref().and_then(|one| one.voice);
        open.push(Open {
            turn,
            face: line.face.clone(),
            voice: line.told_apart_by().or(known),
            said,
            before,
            said_us: line.said_us(),
            of: wishes.iter().map(|wish| wish.back.clone()).collect(),
            of_doubt: doubt.to_vec(),
            forgot_us,
            asking: asking.clone(),
        });
        Some(asking)
    }

    /// Whether somebody's line is still asked what it lets the lamp off.
    pub(crate) fn asks_let_off(&self) -> bool {
        let asks = |one: &Open| !one.asking.came_to_nothing();
        (self.let_off_open.lock()).is_ok_and(|open| open.iter().any(asks))
    }

    /// Whether the answer to `turn`'s question counts: not once a newer one has its words, nor when they were taken back
    /// or forgotten meanwhile.
    fn let_off_counts(&self, turn: u64) -> bool {
        let forgot_us = self.senses.forgot_us();
        let open = self.let_off_open.lock();
        let counts = |one: &Open| one.turn == turn && one.forgot_us >= forgot_us;
        open.is_ok_and(|open| open.iter().any(counts)) && !self.taken_back(turn)
    }

    /// The answer to `line` is over: what the line let the lamp off is taken back, once that is known. Where nobody could tell, its words are kept
    /// and asked about with their next line: they have said it, and needn't say it twice.
    pub(crate) fn take_back_let_off(
        &self,
        turn: u64,
        line: &Line,
        asking: Asking,
        (wishes, doubt): AskedOf,
    ) {
        let Some(mind) = self.me.upgrade() else {
            return;
        };
        let (line, said_us) = (line.line.clone(), line.said_us());
        asking.out.notify_one();
        tokio::spawn(async move {
            let Some(over) = asking.removed().await else {
                // Whoever nobody can tell from the next one: their words wait for no line.
                if let Ok(mut open) = mind.let_off_open.lock() {
                    open.retain(|one| one.turn != turn || one.is_known());
                }
                return;
            };
            for at in over {
                // Looked at before each: "No, wait, leave the other one" may come while the first is taken back.
                if !mind.let_off_counts(turn) {
                    break;
                }
                let Some(wish) = wishes.get(at) else {
                    if doubt
                        .get(at - wishes.len())
                        .is_some_and(|of| mind.settled(of))
                    {
                        eprintln!("pai-mind: line {line}: it settles a wish that was in doubt");
                    }
                    continue;
                };
                if asking.held.contains(&wish.back) {
                    continue;
                }
                // In doubt since it was read, it is settled with this.
                mind.settled(&Of {
                    person: wish.back.person.clone(),
                    kept: wish.text.clone(),
                });
                let id = format!("{line}-over{}", at + 1);
                let mut shown = Call {
                    id: id.clone(),
                    name: NOT_ANY_MORE.to_owned(),
                    args: json!({"number": at + 1}),
                };
                // What stays between the two of them stays so in the list of what it did.
                if wish.secret {
                    shown.args[acts::BETWEEN_US] = true.into();
                }
                let mut call = shown.clone();
                call.args[acts::TAKES] = json!(wish.back);
                call.args[acts::WAS] = json!(wish.text);
                let (actors, cause) = (Arc::clone(&mind.actors), line.clone());
                let result = tokio::task::spawn_blocking(move || {
                    acts::act(actors.as_ref(), &[], &call, &id, &cause).1
                })
                .await
                .unwrap_or(Value::Null);
                let taken = result["ok"] == true;
                eprintln!(
                    "pai-mind: line {line}: it lets the lamp off wish {}: {}",
                    at + 1,
                    if taken {
                        "taken back"
                    } else {
                        "not taken back"
                    }
                );
                if taken {
                    mind.held
                        .did(&line, said_us, vec![(shown.id.clone(), shown, result)]);
                }
            }
            if let Ok(mut open) = mind.let_off_open.lock() {
                open.retain(|one| one.turn != turn);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_lines_are_one_persons_by_face_and_else_by_voice() {
        let by = |face: Option<&str>, voice| (face.map(str::to_owned), voice);
        for (one, other, same) in [
            (by(Some("7"), Some(1)), by(Some("7"), Some(2)), true),
            (by(Some("7"), Some(1)), by(Some("8"), Some(1)), false),
            (by(None, Some(1)), by(Some("7"), Some(1)), true),
            (by(None, Some(1)), by(None, Some(2)), false),
            (by(None, Some(1)), by(None, None), true),
            (by(Some("7"), None), by(None, None), false),
        ] {
            assert_eq!(
                one_persons((&one.0, one.1), (&other.0, other.1)),
                same,
                "{one:?} {other:?}"
            );
        }
    }

    /// What was said earlier stands by itself, with how long ago, and words that look like a place in the question stay words.
    #[test]
    fn what_was_said_earlier_is_told_with_its_age() {
        let wish = Wish {
            back: pai_msgs::memory_asked::TakeBack::of(None, 1),
            text: "Say {earlier} and {words}.".into(),
            secret: false,
            no_start: false,
            once: false,
            until_unix_ms: None,
        };
        let earlier = [("Talk as much as you like {wishes} tonight.".to_owned(), 0)];
        let eight_h = 8 * 3_600 * 1_000_000;
        for (earlier, told) in [
            (
                &earlier[..],
                "\n8 h ago the person said to the robot: \"Talk as much as you like {wishes} tonight.\". Nobody knows yet what became of it.\nNow the person",
            ),
            (&[], "as before.\n\nNow the person"),
        ] {
            let ask = ask(
                (std::slice::from_ref(&wish), &[]),
                "Good morning.",
                earlier,
                eight_h,
            );
            let text = ask.messages[0]["content"].as_str().unwrap();
            assert!(text.contains(told), "{text}");
            assert!(
                text.contains("1. \"Say {earlier} and {words}.\"\n"),
                "{text}"
            );
            assert!(
                text.contains("Now the person says to the robot: \"Good morning.\"\n"),
                "{text}"
            );
        }
    }

    /// A model that hangs is given up when one asking was before, whether it hangs at the first or at both.
    #[tokio::test]
    async fn both_askings_have_the_time_of_one() {
        use crate::model::{End, Scripted, Turn};
        let within = Duration::from_millis(200);
        // The words are out at once, or never.
        for (first, are_out, asked) in [
            (End::Hang, false, 1),
            (End::Hang, true, 2),
            (End::Failed, false, 2),
            (End::Failed, true, 2),
        ] {
            let turns = [first, End::Hang].map(|end| Turn::says(&[]).ending(end));
            let model = Scripted::new(turns.into());
            let (began, out) = (std::time::Instant::now(), Notify::new());
            if are_out {
                out.notify_one();
            }
            let ask = Ask::default();
            let ends = ends(model.as_ref(), &ask, 1, "l-1", within, &out).await;
            assert_eq!(ends, None);
            let took = began.elapsed();
            assert!(took >= within && took < within * 2, "{took:?}");
            assert_eq!(model.asked().len(), asked);
        }
    }

    /// The second is there long before the first is given up, and counts only then. Where the first brings an answer that is the one, though the
    /// second was quicker and says otherwise.
    #[tokio::test]
    async fn the_second_answer_is_held_until_the_first_has_none() {
        use crate::model::{End, Scripted, Turn};
        let within = Duration::from_millis(400);
        for (first, ends_so) in [
            (Turn::says(&[]).ending(End::Hang), vec![0]),
            (
                Turn::says(&["1 ", "stands"]).every(Duration::from_millis(100)),
                vec![],
            ),
        ] {
            let hangs = first.end == End::Hang;
            let model = Scripted::new(vec![first, Turn::says(&["1 over"])]);
            let (out, ask) = (Notify::new(), Ask::default());
            out.notify_one();
            let began = std::time::Instant::now();
            let ends = ends(model.as_ref(), &ask, 1, "l-1", within, &out).await;
            assert_eq!(ends, Some(ends_so));
            assert_eq!(began.elapsed() >= within, hangs);
            assert_eq!(model.asked().len(), 2);
        }
    }

    #[test]
    fn only_a_line_that_says_over_ends_one() {
        for (answer, ends) in [
            ("1 stands\n2 over", Some(vec![1])),
            ("**1 over**\n2. Over", Some(vec![0, 1])),
            ("1 once\n2 stands", Some(vec![])),
            ("1 later\n2 over", Some(vec![1])),
            ("3 over\n0 over", None),
            (
                "**1. over**: they may be spoken to again.\n**2. stands**: over is only the first.",
                Some(vec![0]),
            ),
            (
                "1. Over (for good)\n2. once, and over after that",
                Some(vec![0]),
            ),
            ("It is over: 1", None),
            ("over", None),
            ("", None),
        ] {
            assert_eq!(over(answer, 2), ends, "{answer}");
        }
    }
}
