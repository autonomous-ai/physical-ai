//! A skill's start asked by either mind (`tasks/request`, contract 0.217), as `pai-tasks` takes it:
//! whose it is, by `pai-call`'s verdict on the line it names, and whether the gate or the world
//! holds what the lamp starts by itself. `pai-act` weighs an act by the same functions, and the
//! virtual lamp's stand-in for `pai-tasks` reads the same way.
use pai_bus::{Bus, Subscriber, Writer};
use pai_msgs::{ActFor, ActFrom, CallVerdict, GateHold, GateSenses, Output, TasksRequest};
use serde_json::Value;
use std::{collections::VecDeque, io, time::Duration};

/// How long an ask waits for `pai-call`'s verdict on its line: the name and a tap call it as it is
/// heard, and any other line is asked of the model once its words are in.
pub const VERDICT_WITHIN_US: u64 = 8_000_000;
/// A kept topic not said for this long is unheard.
pub const STALE_US: u64 = 3_000_000;
/// The newest lines whose verdict is kept.
const LINES_KEPT: usize = 32;

/// `pai-call`'s newest verdicts, by line.
#[derive(Debug, Default)]
pub struct Verdicts(VecDeque<(String, bool, Option<u64>)>);

impl Verdicts {
    /// The newest verdict on a line. A no is one only once it is settled (contract 0.114): before
    /// that the stream may still call the line, and a pause it is still unsure of ("Hey Lamp" itself
    /// can sound like a stop) decides nothing.
    pub fn judged(&mut self, verdict: CallVerdict) {
        self.0.retain(|(line, ..)| *line != verdict.line);
        if !verdict.settled && !verdict.called.open {
            return;
        }
        let ended_us = verdict.ended_us;
        self.0
            .push_back((verdict.line, verdict.called.open, ended_us));
        while self.0.len() > LINES_KEPT {
            self.0.pop_front();
        }
    }

    /// Whether `line` was for the lamp; none before its verdict.
    pub fn called(&self, line: &str) -> Option<bool> {
        self.of(line).map(|(_, called, _)| *called)
    }

    /// When `line` ended, as its verdict says.
    fn ended_us(&self, line: &str) -> Option<u64> {
        self.of(line).and_then(|(.., ended_us)| *ended_us)
    }

    fn of(&self, line: &str) -> Option<&(String, bool, Option<u64>)> {
        self.0.iter().find(|(judged, ..)| judged == line)
    }
}

/// Whether an ask that has waited since `since_us` is a person's, by the verdict on its line; none
/// while it still waits. A line never judged wasn't for the lamp.
pub fn a_persons(called: Option<bool>, since_us: u64, now_us: u64) -> Option<bool> {
    let late = now_us.saturating_sub(since_us) >= VERDICT_WITHIN_US;
    called.or(late.then_some(false))
}

/// What the world says is held: its holds by scope, and the mute and the closed slide as `speak`.
pub fn world_holds(world: &Value) -> Vec<String> {
    let mut holds: Vec<String> = (world["hold"].as_array().into_iter().flatten())
        .map(|hold| hold["scope"].as_str().unwrap_or("all").to_owned())
        .collect();
    if world["muted"] == true || world["privacy"] == "closed" {
        holds.push("speak".into());
    }
    holds
}

/// Why the gate or the world holds `act` on `output`, if they do. The gate unheard or stale (either
/// none) holds everything.
pub fn held(
    hold: Option<&GateHold>,
    senses_open: Option<bool>,
    world_holds: &[String],
    act: ActFor,
    output: Output,
) -> Option<&'static str> {
    let (Some(hold), Some(open)) = (hold, senses_open) else {
        return Some("held");
    };
    if hold.holds(act, output) {
        return Some("held");
    }
    if output == Output::Speak && !open {
        return Some("shut");
    }
    let world = GateHold {
        scopes: world_holds.to_vec(),
        why: None,
    };
    world.holds(act, output).then_some("world_holds")
}

/// How a topic is read from its writers alone; off Linux, and in a test, by its type.
pub type Subscribe = fn(&Bus, &str, &str, &'static [Writer]) -> io::Result<Subscriber>;

/// An ask whose verdict came: the start as it now is, or why there is none.
pub type Weighed = (TasksRequest, Result<(), &'static str>);

/// What of the gate and the world was last read, and when.
type Read<T> = Option<(u64, T)>;

/// The starts asked, each weighed once.
pub struct Starts {
    asks: Subscriber,
    verdicts: Subscriber,
    senses: Subscriber,
    hold: Subscriber,
    world: Subscriber,
    lines: Verdicts,
    open: Read<bool>,
    scopes: Read<GateHold>,
    holds: Read<Vec<String>>,
    waiting: Vec<(TasksRequest, u64)>,
}

impl Starts {
    /// `asks` reads `tasks/request`; `subscribe`, what they are weighed by.
    pub fn open(asks: Subscriber, bus: &Bus, subscribe: Subscribe) -> io::Result<Self> {
        Ok(Self {
            asks,
            verdicts: subscribe(
                bus,
                CallVerdict::TOPIC,
                CallVerdict::TYPE,
                CallVerdict::WRITERS,
            )?,
            senses: subscribe(
                bus,
                GateSenses::TOPIC,
                GateSenses::TYPE,
                GateSenses::WRITERS,
            )?,
            hold: subscribe(bus, GateHold::TOPIC, GateHold::TYPE, GateSenses::WRITERS)?,
            world: bus.subscribe(pai_msgs::WorldView::TOPIC, "tasks_starts")?,
            lines: Verdicts::default(),
            open: None,
            scopes: None,
            holds: None,
            waiting: Vec::new(),
        })
    }

    /// What [`Self::look`] reads: a loop that waits on these misses no ask, and none of what one is
    /// weighed by.
    pub fn ears(&self) -> [&Subscriber; 5] {
        [
            &self.asks,
            &self.verdicts,
            &self.senses,
            &self.hold,
            &self.world,
        ]
    }

    /// Everything that came since the last look: the asks that can be told whose they are.
    pub fn look(&mut self, now_us: u64) -> Vec<Weighed> {
        while let Ok(Some(message)) = self.asks.recv(Duration::ZERO) {
            if let Ok(ask) = message.parse::<TasksRequest>()
                && ask.check().is_ok()
            {
                self.waiting.push((ask, now_us));
            }
        }
        // After the asks: what is said here is at least as new as they are.
        while let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) {
            if let Ok(verdict) = message.parse() {
                self.lines.judged(verdict);
            }
        }
        while let Ok(Some(message)) = self.senses.recv(Duration::ZERO) {
            if let Ok(senses) = message.parse::<GateSenses>() {
                self.open = Some((now_us, senses.open));
            }
        }
        while let Ok(Some(message)) = self.hold.recv(Duration::ZERO) {
            if let Ok(hold) = message.parse() {
                self.scopes = Some((now_us, hold));
            }
        }
        while let Ok(Some(message)) = self.world.recv(Duration::ZERO) {
            if let Ok(world) = message.parse() {
                self.holds = Some((now_us, world_holds(&world)));
            }
        }
        let mut weighed = Vec::new();
        for (ask, since_us) in std::mem::take(&mut self.waiting) {
            match self.weigh(&ask, since_us, now_us) {
                Some(settled) => weighed.push(settled),
                None => self.waiting.push((ask, since_us)),
            }
        }
        weighed
    }

    /// Whose start `ask` is, and whether it may begin. The talker is given called lines alone, so
    /// its ask waits for no verdict; the thinking hears the whole room, a television too.
    fn weigh(&self, ask: &TasksRequest, since_us: u64, now_us: u64) -> Option<Weighed> {
        let theirs = match &ask.cause {
            None => false,
            Some(_) if ask.from == ActFrom::Talk => true,
            Some(line) => a_persons(self.lines.called(line), since_us, now_us)?,
        };
        let mut ask = ask.clone();
        if theirs {
            let ended = ask
                .cause
                .as_ref()
                .and_then(|line| self.lines.ended_us(line));
            ask.line_us = ask.line_us.or(ended);
        } else {
            (ask.cause, ask.line_us, ask.person) = (None, None, None);
        }
        // With no line's end known, a stop said since it was asked still ends it.
        ask.line_us = ask.line_us.or(Some(ask.at_us));
        fn fresh<T>(read: &Read<T>, now_us: u64) -> Option<&T> {
            let read = read.as_ref();
            read.filter(|(at, _)| now_us.saturating_sub(*at) <= STALE_US)
                .map(|(_, said)| said)
        }
        let why = held(
            fresh(&self.scopes, now_us),
            fresh(&self.open, now_us).copied(),
            fresh(&self.holds, now_us).map_or(&[], Vec::as_slice),
            if theirs { ActFor::Person } else { ActFor::Own },
            Output::Move,
        );
        Some((ask, why.map_or(Ok(()), Err)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An ask is not lost to a pause that turns out to be the lamp's name (24 Dec, three calls on
    /// the test lamp).
    #[test]
    fn a_pause_that_may_be_no_stop_leaves_its_line_undecided() {
        let mut lines = Verdicts::default();
        for (open, unsure, settled, called, why) in [
            (false, true, false, None, "in doubt"),
            (true, false, false, Some(true), "it was the name"),
            (false, true, false, None, "in doubt again: it isn't lost"),
            (false, false, false, None, "the stream may still take it"),
            (false, false, true, Some(false), "settled: not for the lamp"),
            (true, false, true, Some(true), "a settled call is a call"),
        ] {
            let of = match open {
                true => json!({"open": true, "why": "name"}),
                false => json!({"open": false}),
            };
            let verdict = json!({"line": "l-1", "called": of, "waited_ms": 250, "at_us": 1,
                "kind": unsure.then_some("pause"), "unsure": unsure, "settled": settled});
            lines.judged(serde_json::from_value(verdict).unwrap());
            assert_eq!(lines.called("l-1"), called, "{why}");
        }
    }

    #[test]
    fn a_line_never_judged_was_not_for_the_lamp() {
        assert_eq!(a_persons(None, 5, 4 + VERDICT_WITHIN_US), None);
        assert_eq!(a_persons(None, 5, 5 + VERDICT_WITHIN_US), Some(false));
        assert_eq!(a_persons(Some(true), 5, 5 + VERDICT_WITHIN_US), Some(true));
    }
}
