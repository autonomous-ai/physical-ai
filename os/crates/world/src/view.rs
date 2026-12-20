//! Brain v3's world view (`docs/brain-v3-contract.md`, `world/state` and
//! `world/events`): today's snapshot, and the lamp itself (its posture, what
//! it is doing and how its last acts went), the newest touch, the air, and
//! whether the person is open to a word. Each added part is left out while it
//! is not known.
use crate::contract::{
    Air, BodyPosture, EventKind, HearingTurn, Last, Needs, Open, Posture, RobotOutcome, SelfView,
    Touch, TouchKind, TurnState, WorldEvent, WorldView,
};
use crate::outcome::Outcomes;
use crate::{World, same};
use pai_msgs::{ActionDone, AirState, BodyGesture, TalkingTo, TouchEvent, WorldState};
use std::collections::VecDeque;

/// Someone who came this recently has `arrived`; then they are `settled`.
pub const ARRIVED_US: u64 = 10_000_000;
/// A touch is told this long after it.
pub const TOUCH_US: u64 = 60_000_000;
/// The air is said every 5 s: three periods old, it is not known.
pub const AIR_US: u64 = 15_000_000;
/// `world/state` is said at most 10 times a second.
pub const MOST_OFTEN_US: u64 = 100_000;
/// At most this many events wait to be said.
const EVENTS_KEPT: usize = 64;

/// The parts of the moment Brain v3 adds, as times and states.
#[derive(Debug, Default)]
pub(crate) struct Grown {
    pub(crate) outcomes: Outcomes,
    last: VecDeque<Last>,
    /// Outcomes made by the bridge, for the program to publish.
    made: Vec<RobotOutcome>,
    posture: Option<(u64, BodyPosture)>,
    touch: Option<(u64, TouchKind)>,
    air: Option<(u64, AirState)>,
    /// The needs, from the newest `mood/state` that had them.
    needs: Option<(u64, Needs)>,
    /// The newest turn, and when it was said.
    turn: Option<(u64, TurnState)>,
    /// Whether someone was at the lamp, by the newest presence.
    someone: Option<bool>,
    arrived_at: Option<u64>,
    events: Vec<WorldEvent>,
}

impl Grown {
    fn event(&mut self, kind: EventKind, at_us: u64, reference: Option<String>) {
        self.events.push(WorldEvent {
            kind,
            at_us,
            reference,
        });
        if self.events.len() > EVENTS_KEPT {
            self.events.remove(0);
        }
    }

    fn arrived(&mut self, at_us: u64) {
        if self
            .arrived_at
            .is_some_and(|at| at_us.saturating_sub(at) <= ARRIVED_US)
        {
            return;
        }
        self.arrived_at = Some(at_us);
        self.event(EventKind::Arrived, at_us, None);
    }

    /// An outcome, from the bridge or an actor: one of the last acts.
    fn outcome(&mut self, outcome: &RobotOutcome) {
        self.last.push_back(Last {
            ask: outcome.ask.clone(),
            cause: outcome.cause.clone(),
            act: outcome.what.clone(),
            outcome: outcome.outcome,
            why: outcome.why.clone(),
        });
        while self.last.len() > SelfView::LAST {
            self.last.pop_front();
        }
        self.event(EventKind::Outcome, outcome.at_us, Some(outcome.ask.clone()));
    }

    /// The bridge's new outcomes taken into the moment, and kept to be
    /// published.
    fn settle(&mut self) {
        for outcome in self.outcomes.take() {
            self.outcome(&outcome);
            self.made.push(outcome);
        }
        // Taken each look by the program; a reader that never takes them
        // (a replay) keeps only the newest.
        if self.made.len() > EVENTS_KEPT {
            self.made.drain(..self.made.len() - EVENTS_KEPT);
        }
    }

    /// Whether someone is at the lamp, as presence says it now: a change
    /// is an arrival or a leaving. The first reading is neither.
    pub(crate) fn presence(&mut self, someone: bool, at_us: u64) {
        match self.someone.replace(someone) {
            Some(false) if someone => self.arrived(at_us),
            Some(true) if !someone => self.event(EventKind::Left, at_us, None),
            _ => {}
        }
    }

    /// The voice's hello on an arrival: an arrival, unless one was just
    /// told.
    pub(crate) fn voice_arrival(&mut self, at_us: u64) {
        self.arrived(at_us);
    }
}

impl World {
    /// `body/posture`, from `pai-posture`.
    pub fn posture(&mut self, posture: &BodyPosture, at_us: u64) {
        self.grown.posture = Some((at_us, *posture));
    }

    /// A touch the controls recognised (`controls/touch`). One with touch
    /// controls switched off is not taken.
    pub fn touch(&mut self, touch: &TouchEvent, at_us: u64) {
        if !touch.enabled {
            return;
        }
        self.grown.touch = Some((at_us, touch.gesture));
        self.grown.event(EventKind::Touch, at_us, None);
    }

    /// `air/state`.
    pub fn air(&mut self, air: &AirState, at_us: u64) {
        self.grown.air = Some((at_us, *air));
    }

    /// The needs in a `mood/state`, from `pai-mood`. A state without them
    /// leaves the last ones to go old.
    pub fn mood(&mut self, needs: Option<Needs>, at_us: u64) {
        if let Some(needs) = needs {
            self.grown.needs = Some((at_us, needs));
        }
    }

    /// `hearing/turn`: a pause begun is news.
    pub fn hearing_turn(&mut self, turn: &HearingTurn, at_us: u64) {
        let was = self.grown.turn.map(|(_, state)| state);
        self.grown.turn = Some((at_us, turn.state));
        if turn.state == TurnState::Pausing && was != Some(TurnState::Pausing) {
            self.grown.event(EventKind::Paused, at_us, None);
        }
    }

    /// `body/gesture`, through the bridge.
    pub fn gesture(&mut self, gesture: &BodyGesture, at_us: u64) {
        self.grown.outcomes.gesture(gesture, at_us);
        self.grown.settle();
    }

    /// `actions/done`, through the bridge.
    pub fn action(&mut self, done: &ActionDone, at_us: u64) {
        self.grown.outcomes.action(done, at_us);
        self.grown.settle();
    }

    /// `mind/decision`: the cause of the voice's next line.
    pub fn decision(&mut self, decision: &crate::contract::MindDecision, at_us: u64) {
        self.grown
            .outcomes
            .decision(&decision.id, decision.said, at_us);
    }

    /// An actor's own `robot/outcome`.
    pub fn outcome(&mut self, outcome: &RobotOutcome) {
        self.grown.outcome(outcome);
    }

    /// The bridge's outcomes made since the last take, to be published.
    pub fn take_outcomes(&mut self) -> Vec<RobotOutcome> {
        self.grown.settle();
        std::mem::take(&mut self.grown.made)
    }

    /// The events since the last take, oldest first.
    pub fn take_events(&mut self) -> Vec<WorldEvent> {
        self.grown.settle();
        std::mem::take(&mut self.grown.events)
    }

    /// The moment with Brain v3's parts, as of `now_us`.
    pub fn view(&mut self, now_us: u64, quiet_hours: bool) -> WorldView {
        let state = self.snapshot(now_us, quiet_hours);
        self.grown.outcomes.tick(now_us);
        self.grown.settle();
        let fresh = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        let grown = &self.grown;
        let posture = grown
            .posture
            .filter(|(at, _)| fresh(*at, BodyPosture::LASTS_US))
            .map(|(_, posture)| Posture {
                stand: posture.stand,
                share: posture.share.min(100),
            });
        let touch = grown
            .touch
            .filter(|(at, _)| fresh(*at, TOUCH_US))
            .map(|(at, kind)| Touch {
                kind,
                ms_ago: now_us.saturating_sub(at) / 1_000,
            });
        let air = grown
            .air
            .filter(|(at, _)| fresh(*at, AIR_US))
            .map(|(_, air)| Air {
                feel: air.feel,
                co2_ppm: air.co2_ppm,
            });
        let needs = grown
            .needs
            .filter(|(at, _)| fresh(*at, pai_msgs::MOOD_STATE_TTL_US))
            .map(|(_, needs)| needs);
        let paused = grown.turn.is_some_and(|(at, state)| {
            state == TurnState::Pausing && fresh(at, HearingTurn::LASTS_US)
        });
        let open = self.open(&state, paused, now_us);
        WorldView {
            state,
            open,
            me: SelfView {
                doing: self.grown.outcomes.doing(),
                last: self.grown.last.iter().cloned().collect(),
                needs,
                posture,
            },
            touch,
            air,
        }
    }

    /// Whether the person is open to a word, from presence and the turn.
    /// Not known with no presence, nobody in view and nobody heard.
    fn open(&self, state: &WorldState, paused: bool, now_us: u64) -> Option<Open> {
        let presence = self
            .presence
            .filter(|(at, _)| now_us.saturating_sub(*at) <= crate::PRESENCE_US)
            .map(|(_, nobody_since)| nobody_since.is_none());
        let here = state.people_in_view > 0 || presence == Some(true) || state.someone_talking;
        if paused {
            return Some(Open::Paused);
        }
        if state.conversation_open || state.talking_to == TalkingTo::Lamp {
            return Some(Open::ToMe);
        }
        if !here {
            return presence.map(|_| Open::Away);
        }
        if state.talking_to == TalkingTo::EachOther || state.someone_talking {
            return Some(Open::Busy);
        }
        if self
            .grown
            .arrived_at
            .is_some_and(|at| now_us.saturating_sub(at) <= ARRIVED_US)
        {
            return Some(Open::Arrived);
        }
        Some(Open::Settled)
    }
}

/// Two views say the same moment: everything but when, which, and how long
/// ago the touch was.
pub fn same_view(a: &WorldView, b: &WorldView) -> bool {
    same(&a.state, &b.state)
        && a.open == b.open
        && a.me == b.me
        && a.air == b.air
        && a.touch.map(|touch| touch.kind) == b.touch.map(|touch| touch.kind)
}

/// When a view is said: at once when the moment changes, but at most
/// once each [`MOST_OFTEN_US`], and once a second when it doesn't. Each
/// one said is numbered from 1.
#[derive(Debug, Default)]
pub struct ViewCadence {
    last: Option<(WorldView, u64)>,
    seq: u64,
}

impl ViewCadence {
    /// `view`, numbered, if it is to be said at `now_us`; else nothing. A
    /// change held back for the limit is said at the next look after it.
    pub fn take(&mut self, mut view: WorldView, now_us: u64) -> Option<WorldView> {
        let due = self.last.as_ref().is_none_or(|(last, at)| {
            let since = now_us.saturating_sub(*at);
            since >= crate::HEARTBEAT_US || (since >= MOST_OFTEN_US && !same_view(last, &view))
        });
        if !due {
            return None;
        }
        self.seq += 1;
        view.state.seq = self.seq;
        self.last = Some((view.clone(), now_us));
        Some(view)
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
