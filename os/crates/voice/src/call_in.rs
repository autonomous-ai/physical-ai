//! Was a line called, as `pai-call` judged it (`call/verdict`): the one rule
//! on what is answered (the PM's 13:35 on #12464, 23 Dec 2026). While
//! `pai-call` runs, the conversation's window and what a call carries are its
//! to say, and the voice's own count of them answers nothing it didn't call.
//!
//! Two things stay the voice's: "Hey Lamp" in the line's words, or nearly
//! that and the name nearly heard ([`nearly_opens`]), as `pai-call` is handed
//! the words only after the voice has judged the line ([`crate::hearing`]);
//! and every line `pai-call` can't tell of (it is not running, or a computer
//! or the lamp itself opened the turn).
use crate::{
    attention::Verdict,
    second_provider::{
        SIMPLE_HELD,
        worker::{SIMPLE_AFTER_THE_CALL, SIMPLE_CALLED, SIMPLE_GOING_ON},
    },
};
use pai_bus::Bus;
use pai_msgs::{CallKind, CallVerdict, CalledWhy, Diagnostic, HearingTurn};
use std::{
    collections::VecDeque,
    io,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The reader's name on the bus.
const SUBSCRIBER: &str = "voice_call";
/// `pai-call`'s name on `diagnostics`, said each second while it runs.
const HEALTH_NAME: &str = "call";
/// Silent this long, `pai-call` is taken as not running.
const RUNS_WITHIN_US: u64 = 3_000_000;
/// A line known for less than this may not have been judged yet.
const JUDGED_WITHIN_US: u64 = 300_000;
/// A stop or a pause heard before its line had a name is about a line begun
/// this close to it.
const ASKED_WITHIN_US: u64 = 3_000_000;
/// A hearing of the name this high, under the bar, calls a line that
/// [`nearly_opens`] with the call: `pai-call`'s own rule and number
/// (`pai_call::NEAR_SCORE`), here because it is told a line's words only after
/// the voice has judged it. It goes with "Hey Lamp" in the words.
pub const NEAR_SCORE: f32 = 0.8;
/// Lines and verdicts kept.
const KEPT: usize = 32;
/// How often the bus is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// What `pai-call` says of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// Called, and why.
    Called(CalledWhy),
    /// Read, and not called; or called by the stream, whose own talk answers.
    NotCalled,
    /// It can't tell of this line, or the line's words settle it.
    Unknown,
}

/// What came from `pai-call`, and which line each request is.
#[derive(Debug, Default)]
pub struct Calls {
    runs_at_us: Option<u64>,
    /// Each request's line, and when it was first read.
    lines: VecDeque<(u64, String, u64)>,
    /// The newest verdict of each line.
    verdicts: VecDeque<CallVerdict>,
    /// The last stop or pause said before a line had begun.
    asked_at_us: Option<u64>,
}

impl Calls {
    fn health(&mut self, diagnostic: &Diagnostic, now_us: u64) {
        if diagnostic.name == HEALTH_NAME {
            self.runs_at_us = (!diagnostic.is_stopping()).then_some(now_us);
        }
    }

    fn turn(&mut self, turn: HearingTurn, now_us: u64) {
        let Some(request) = turn.request else {
            return;
        };
        if self.lines.iter().any(|(_, line, _)| *line == turn.line) {
            return;
        }
        self.lines.push_back((request, turn.line, now_us));
        while self.lines.len() > KEPT {
            self.lines.pop_front();
        }
    }

    fn verdict(&mut self, verdict: CallVerdict) {
        if verdict.line.is_empty() {
            self.asked_at_us = Some(verdict.at_us);
            return;
        }
        self.verdicts.retain(|kept| kept.line != verdict.line);
        self.verdicts.push_back(verdict);
        while self.verdicts.len() > KEPT {
            self.verdicts.pop_front();
        }
    }

    /// What `pai-call` says at `now_us` of the line `request`, begun at
    /// `began_us`.
    pub fn said(&self, request: u64, began_us: u64, now_us: u64) -> Said {
        let runs = self
            .runs_at_us
            .is_some_and(|at| now_us.saturating_sub(at) <= RUNS_WITHIN_US);
        let line = self.lines.iter().rev().find(|(of, ..)| *of == request);
        let Some((_, line, read_at_us)) = line.filter(|_| runs) else {
            return Said::Unknown;
        };
        let verdict = self.verdicts.iter().find(|verdict| verdict.line == *line);
        // A stop or a pause heard in it: its words say whether it asked more.
        let asked = verdict
            .is_some_and(|said| matches!(said.kind, Some(CallKind::Stop | CallKind::Pause)))
            || self
                .asked_at_us
                .is_some_and(|at| at.abs_diff(began_us) <= ASKED_WITHIN_US);
        if asked {
            return Said::Unknown;
        }
        match verdict.map(|verdict| verdict.called.why) {
            Some(Some(why)) if why != CalledWhy::ForMe => Said::Called(why),
            Some(_) => Said::NotCalled,
            None if now_us.saturating_sub(*read_at_us) < JUDGED_WITHIN_US => Said::Unknown,
            None => Said::NotCalled,
        }
    }
}

#[cfg(test)]
impl Calls {
    /// `pai-call` running, with the line `request` read at `read_at_us` and
    /// called as in the window, or not.
    pub(crate) fn for_test(request: u64, read_at_us: u64, called: bool) -> Self {
        let mut calls = tests::running_at(request, read_at_us);
        if called {
            calls.verdict(tests::verdict("l-7", Some(CalledWhy::Window), None));
        }
        calls
    }
}

/// The verdict on a line the voice's own rule judged `own`, with what
/// `pai-call` said of it. The voice's own reading of the words stands: "Hey
/// Lamp" in them calls, and a line with none in it is answered only as a call.
pub fn settled(own: Verdict, said: Said) -> Verdict {
    match (own, said) {
        (Verdict::Hold(why), Said::Called(CalledWhy::Window)) if why == SIMPLE_HELD => {
            Verdict::Play(SIMPLE_GOING_ON)
        }
        (Verdict::Hold(why), Said::Called(_)) if why == SIMPLE_HELD => Verdict::Play(SIMPLE_CALLED),
        (Verdict::Play(why), Said::NotCalled)
            if [SIMPLE_GOING_ON, SIMPLE_AFTER_THE_CALL].contains(&why) =>
        {
            Verdict::Hold(SIMPLE_HELD)
        }
        _ => own,
    }
}

/// Whether `heard` opens with a greeting, and then nothing or a word begun as
/// the lamp's name is ("Hey, Lap"): not "Hey man" nor "Hello Max". Never for a
/// robot of another name, whose call is its name as written.
pub fn nearly_opens(heard: &str) -> bool {
    if crate::call_name::robot().is_some() {
        return false;
    }
    let heard = heard.to_lowercase();
    let mut words = heard
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
        .filter(|word| !word.is_empty())
        .skip_while(|word| ["um", "uh", "oh", "ah", "okay", "ok"].contains(word));
    words
        .next()
        .is_some_and(|word| ["hey", "hi", "hello"].contains(&word))
        && words.next().is_none_or(|word| word.starts_with("la"))
}

/// `pai-call`'s verdicts, kept by a thread of their own from the bus at `root`.
pub fn start(root: &Path) -> io::Result<Arc<Mutex<Calls>>> {
    let bus = Bus::new(root)?;
    #[cfg(all(target_os = "linux", not(test)))]
    let mut verdicts = bus.subscribe_from(
        CallVerdict::TOPIC,
        SUBSCRIBER,
        CallVerdict::TYPE,
        CallVerdict::WRITERS,
    )?;
    // Off Linux no sender is named, and a test on Linux is no `pai-call`, so a
    // writer list would take nothing.
    #[cfg(not(all(target_os = "linux", not(test))))]
    let mut verdicts = bus.subscribe_typed(CallVerdict::TOPIC, SUBSCRIBER, CallVerdict::TYPE)?;
    let mut turns = bus.subscribe_typed(HearingTurn::TOPIC, SUBSCRIBER, HearingTurn::TYPE)?;
    let mut health = bus.subscribe_typed(Diagnostic::TOPIC, SUBSCRIBER, Diagnostic::TYPE)?;
    let calls = Arc::new(Mutex::new(Calls::default()));
    let kept = Arc::downgrade(&calls);
    std::thread::Builder::new()
        .name("pai-voice-call".into())
        .spawn(move || {
            // Until the rule that reads it is gone.
            while let Some(calls) = kept.upgrade() {
                let now_us = pai_bus::monotonic_us();
                {
                    let mut calls = calls.lock().unwrap_or_else(PoisonError::into_inner);
                    while let Ok(Some(message)) = turns.recv(Duration::ZERO) {
                        if let Ok(turn) = message.parse() {
                            calls.turn(turn, now_us);
                        }
                    }
                    while let Ok(Some(message)) = verdicts.recv(Duration::ZERO) {
                        if let Ok(verdict) = message.parse() {
                            calls.verdict(verdict);
                        }
                    }
                    while let Ok(Some(message)) = health.recv(Duration::ZERO) {
                        // Kept from before this start, it says nothing of now.
                        if !message.expired
                            && let Ok(diagnostic) = message.parse()
                        {
                            calls.health(&diagnostic, now_us);
                        }
                    }
                }
                drop(calls);
                std::thread::sleep(LOOK_EVERY);
            }
        })?;
    Ok(calls)
}

#[cfg(test)]
mod tests;
