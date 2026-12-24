//! `robot/outcome` from what the actors already say, with no actor changed
//! (Brain v3, piece 1's bridge, `docs/brain-v3-contract.md`): the voice's
//! `voice/state`, `voice/said` and `voice/line`, and the command servers'
//! `actions/done`. Each ask seen ends with exactly one outcome. When an actor
//! comes to write `robot/outcome` itself, its part here is deleted: the body
//! writes its own since #11816, so `body/gesture` only says what it is
//! playing now, and `pai-actions`, `pai-tasks` and `pai-skills` write theirs
//! (`pai_ipc::robot_outcome`), so their receipts are not turned into one
//! here. Only closed names and codes are kept: never a word said.
use crate::contract::{Actor, RobotOutcome, SelfDoing, Went, to_code};
use pai_msgs::{
    ActionDone, ActionOutcome, ActionReason, ActionServer, BodyGesture, GestureState, LineSource,
    SaidLine, Speech, Voice, VoiceState,
};
use std::collections::VecDeque;

/// The body's own moves at rest (`crates/body/src/idle.rs`, `MOVES`): the
/// body's life, not an ask, when nobody named asked for one. Not an act the
/// lamp is doing, nor one of its last acts.
pub const REST_MOVES: [&str; 6] = [
    "idle",
    "tilt_left",
    "tilt_right",
    "look_up",
    "dip",
    "settle",
];

/// A reply's first words kept this long for its line to come: the voice
/// tells a reply that never ended as cut after a few seconds, so one not
/// told by then was lost on the way, and nothing is said of it.
pub const REPLY_KEPT_US: u64 = 60_000_000;
/// A line the voice begins this soon after the mind's decision to speak is
/// that decision's. The mind decides before its words stream, so the first
/// words follow within the answer time (never past 3 s, decision 7).
pub const DECISION_US: u64 = 5_000_000;
/// At most this many decisions given to a line are remembered.
pub const DECIDED_KEPT: usize = 16;
/// At most this many replies waiting for their line.
pub const REPLIES_KEPT: usize = 16;

/// The body door's operations whose busy refusal the body tells itself on
/// `robot/outcome` (#11816). Any other refusal of them (a malformed move
/// never reaches the body's choice of a gesture) and a failure are told
/// here.
const BODY_TOLD_BY_ITSELF: [&str; 2] = ["gesture", "move"];

/// A gesture whose end was never said is over this long after it began.
const GESTURE_US: u64 = 20_000_000;

/// The bridge's state: what began and has not ended.
#[derive(Debug, Default)]
pub struct Outcomes {
    /// The newest time an id was made of, and how many were made of it.
    given: (u64, u32),
    /// The body's gesture playing for an ask: its name and when it began.
    making: Option<(String, u64)>,
    /// Whether the one playing took the place of one by the same name whose
    /// own end is still to come.
    handed_on: bool,
    /// When the last gesture of the lamp's own ended.
    ended_us: Option<u64>,
    /// The voice's state and since when.
    voice: Option<(Voice, u64)>,
    /// Replies whose words began, by request, with when and their cause.
    replies: VecDeque<(u64, u64, Option<String>)>,
    /// A line other than a reply that began and has not ended: ask, kind,
    /// when, cause.
    line: Option<(String, String, u64, Option<String>)>,
    /// The mind's newest decision that said something, not yet given to a
    /// line: its id and when.
    decision: Option<(String, u64)>,
    /// The decisions already given to a line, newest last: a decision said
    /// again under its id is the same one, and gives no second line.
    decided: VecDeque<String>,
    out: Vec<RobotOutcome>,
}

impl Outcomes {
    pub fn new() -> Self {
        Self::default()
    }

    /// The outcomes made since the last take, oldest first.
    pub fn take(&mut self) -> Vec<RobotOutcome> {
        std::mem::take(&mut self.out)
    }

    /// Since when the voice is in `state`, if it is.
    pub fn voice_since(&self, state: Voice) -> Option<u64> {
        self.voice
            .filter(|(voice, _)| *voice == state)
            .map(|(_, since)| since)
    }

    /// What the actors are doing now, as far as this bridge knows.
    pub fn doing(&self) -> Vec<SelfDoing> {
        let mut doing = Vec::new();
        if let Some((voice, since)) = self.voice
            && voice != Voice::Resting
        {
            let what = match voice {
                Voice::Listening => "listening",
                Voice::Thinking => "thinking",
                _ => "speaking",
            };
            doing.push(SelfDoing {
                who: Actor::Voice,
                what: what.into(),
                since_us: since,
            });
        }
        if let Some((name, since)) = &self.making {
            doing.push(SelfDoing {
                who: Actor::Body,
                what: name.clone(),
                since_us: *since,
            });
        }
        doing
    }

    /// A new id, made of the time of the message that began the act, so a
    /// replay of a recording gives the same ids as the lamp did. A second
    /// one of the same time is told apart by a count.
    fn id(&mut self, who: &str, at_us: u64) -> String {
        if self.given.0 == at_us {
            self.given.1 += 1;
            format!("{who}-{at_us}-{}", self.given.1)
        } else {
            self.given = (at_us, 0);
            format!("{who}-{at_us}")
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn end(
        &mut self,
        ask: String,
        who: Actor,
        what: &str,
        outcome: Went,
        why: Option<String>,
        by: Option<String>,
        at_us: u64,
        began_us: Option<u64>,
    ) {
        self.end_caused(ask, None, who, what, outcome, why, by, at_us, began_us);
    }

    #[allow(clippy::too_many_arguments)]
    fn end_caused(
        &mut self,
        ask: String,
        cause: Option<String>,
        who: Actor,
        what: &str,
        outcome: Went,
        why: Option<String>,
        by: Option<String>,
        at_us: u64,
        began_us: Option<u64>,
    ) {
        let outcome = RobotOutcome {
            ask,
            cause,
            who,
            what: to_code(what).unwrap_or_else(|| "unnamed".into()),
            outcome,
            why,
            by,
            by_ask: None,
            at_us,
            took_ms: began_us.map_or(0, |began| at_us.saturating_sub(began) / 1_000),
            undone: Vec::new(),
        };
        debug_assert!(outcome.check().is_ok(), "{outcome:?}");
        if outcome.check().is_ok() {
            self.out.push(outcome);
        }
    }

    /// Whether a gesture of the lamp's own played at any time from
    /// `since_us` to `at_us`, its rest moves aside. One that began over
    /// [`GESTURE_US`] ago is taken as over: its end may have been lost.
    pub fn gesturing(&self, since_us: u64, at_us: u64) -> bool {
        self.ended_us.is_some_and(|ended| ended >= since_us)
            || self
                .making
                .as_ref()
                .is_some_and(|(_, since)| at_us.saturating_sub(*since) <= GESTURE_US)
    }

    /// The body's own word of how a move went. `body/gesture` says a move cut
    /// short and an ask never begun alike, as dropped, so what was cut or
    /// failed is over by this; one that was done says so there.
    pub fn moved(&mut self, outcome: &RobotOutcome) {
        if outcome.who != Actor::Body || !matches!(outcome.outcome, Went::Cut | Went::Failed) {
            return;
        }
        let playing = self.making.as_ref().is_some_and(|(name, _)| {
            let what = format!("move.{name}");
            let what = if pai_msgs::is_name(&what) {
                what.as_str()
            } else {
                "move.custom"
            };
            outcome.what == what
        });
        if playing && !std::mem::take(&mut self.handed_on) {
            self.made(outcome.at_us);
        }
    }

    /// The gesture playing, if any, is over at `at_us`.
    fn made(&mut self, at_us: u64) {
        self.handed_on = false;
        if self.making.take().is_some() {
            self.ended_us = Some(at_us);
        }
    }

    /// `body/gesture`: what the body plays now, for [`Self::doing`]. How it
    /// went is the body's own `robot/outcome` (#11816), [`Self::moved`].
    pub fn gesture(&mut self, gesture: &BodyGesture, at_us: u64) {
        let rest = gesture.source.is_none() && REST_MOVES.contains(&gesture.name.as_str());
        match gesture.state {
            GestureState::Began if !rest => {
                self.handed_on = self
                    .making
                    .as_ref()
                    .is_some_and(|(name, _)| *name == gesture.name);
                self.making = Some((gesture.name.clone(), at_us));
            }
            GestureState::Began => self.made(at_us),
            // Over, or ended for a higher ask after it began. A drop that
            // never began (a second ask of the same clip, refused while it
            // plays) leaves the one playing.
            GestureState::Over | GestureState::Dropped
                if gesture.state == GestureState::Over
                    || gesture
                        .why
                        .as_deref()
                        .is_some_and(|why| why.starts_with("ended")) =>
            {
                if self
                    .making
                    .as_ref()
                    .is_some_and(|(name, _)| *name == gesture.name)
                {
                    self.made(at_us);
                }
            }
            GestureState::Over | GestureState::Dropped => {}
        }
    }

    /// `voice/state`: a line other than a reply ends when the voice stops
    /// speaking.
    pub fn voice_state(&mut self, state: &VoiceState, at_us: u64) {
        let was = self.voice.map(|(voice, _)| voice);
        if was != Some(state.state) {
            self.voice = Some((state.state, at_us));
        }
        if was == Some(Voice::Speaking)
            && state.state != Voice::Speaking
            && let Some((ask, kind, began, cause)) = self.line.take()
        {
            self.end_caused(
                ask,
                cause,
                Actor::Voice,
                &kind,
                Went::Did,
                None,
                None,
                at_us,
                Some(began),
            );
        }
    }

    /// The voice is gone, or began again: what it had begun failed.
    pub fn voice_gone(&mut self, at_us: u64) {
        self.voice = None;
        if let Some((ask, kind, began, cause)) = self.line.take() {
            let why = Some("voice_gone".into());
            self.end_caused(
                ask,
                cause,
                Actor::Voice,
                &kind,
                Went::Failed,
                why,
                None,
                at_us,
                Some(began),
            );
        }
        for (request, began, cause) in std::mem::take(&mut self.replies) {
            let why = Some("voice_gone".into());
            let ask = format!("voice-{request}");
            self.end_caused(
                ask,
                cause,
                Actor::Voice,
                "reply",
                Went::Failed,
                why,
                None,
                at_us,
                Some(began),
            );
        }
    }

    /// `voice/said`: a reply's words began. Only its request and when are
    /// kept.
    pub fn said(&mut self, speech: &Speech, at_us: u64) {
        let Some(request) = speech.request else {
            return;
        };
        if self.replies.iter().any(|(held, _, _)| *held == request) {
            return;
        }
        let cause = self.cause(at_us);
        self.replies.push_back((request, at_us, cause));
        while self.replies.len() > REPLIES_KEPT {
            self.replies.pop_front();
        }
    }

    /// `voice/line`: a reply when it played to its end or was cut; any
    /// other line as it begins. A line that says a Brain v3 ask (its `ask`)
    /// is the voice's to end with its own outcome (#11909), so it is not
    /// begun here, though the line before it still ends as it begins; it
    /// takes no decision of the mind's as its cause.
    pub fn line(&mut self, line: &SaidLine, at_us: u64) {
        if line.source == LineSource::Reply {
            let Some(request) = line.request else {
                return;
            };
            let (began, cause) = self
                .replies
                .iter()
                .position(|(held, _, _)| *held == request)
                .and_then(|at| self.replies.remove(at))
                .map_or((None, None), |(_, began, cause)| (Some(began), cause));
            let cause = cause.or_else(|| began.and_then(|began| self.cause_after(began)));
            let outcome = if line.cut { Went::Cut } else { Went::Did };
            let ask = format!("voice-{request}");
            self.end_caused(
                ask,
                cause,
                Actor::Voice,
                "reply",
                outcome,
                None,
                None,
                at_us,
                began,
            );
            return;
        }
        // The line before it ended as this one began.
        if let Some((ask, kind, began, cause)) = self.line.take() {
            self.end_caused(
                ask,
                cause,
                Actor::Voice,
                &kind,
                Went::Did,
                None,
                None,
                at_us,
                Some(began),
            );
        }
        if line.ask.as_deref().is_some_and(pai_msgs::is_id) {
            // Its cause is the voice's outcome's, from the ask. A pending
            // decision of the mind's is left alone: `voice/line` can't say
            // whose a claimed line is, and a skill's would take the cause
            // of the mind's answer (Reviewer 4's P2 on #11928).
            return;
        }
        let kind = match line.source {
            LineSource::Exact => "exact",
            LineSource::Cached => "cached",
            LineSource::Recording => "recording",
            LineSource::Reply => "reply",
        };
        let ask = self.id("voice-line", at_us);
        // One of the voice's own lines comes from no decision of the mind's,
        // and leaves a pending one to the answer it is of.
        let cause = if line.own.is_some() {
            None
        } else {
            self.cause(at_us)
        };
        self.line = Some((ask, kind.into(), at_us, cause));
    }

    /// `mind/decision` (`pai-mind`): one that said something is the cause
    /// of the next line the voice begins within [`DECISION_US`]. The voice
    /// speaks what the mind hands back, one answer at a time, and says no
    /// decision id itself.
    pub fn decision(&mut self, id: &str, said: bool, at_us: u64) {
        let known = self.decided.iter().any(|given| given == id)
            || self.decision.as_ref().is_some_and(|(held, _)| held == id);
        if said && pai_msgs::is_id(id) && !known {
            self.decision = Some((id.into(), at_us));
        }
    }

    /// The cause of a reply that began at `began` and ends with none: the
    /// mind's decision, still held, that went out after its words had
    /// begun, within [`DECISION_US`]. The mind hands its first words over
    /// before its decision is published (#11952), so in a stall the voice
    /// speaks first. Asked at the reply's end, so a decision the next reply
    /// takes as it begins stays that reply's.
    fn cause_after(&mut self, began: u64) -> Option<String> {
        let (id, _) = self
            .decision
            .take_if(|(_, at)| *at >= began && *at - began <= DECISION_US)?;
        self.decided.push_back(id.clone());
        while self.decided.len() > DECIDED_KEPT {
            self.decided.pop_front();
        }
        Some(id)
    }

    /// The cause of a line beginning at `at_us`: the mind's newest decision
    /// that said something, once.
    fn cause(&mut self, at_us: u64) -> Option<String> {
        let (id, _) = self
            .decision
            .take_if(|(_, at)| at_us >= *at && at_us - *at <= DECISION_US)?;
        self.decided.push_back(id.clone());
        while self.decided.len() > DECIDED_KEPT {
            self.decided.pop_front();
        }
        Some(id)
    }

    /// `actions/done`: a command server's receipt. The voice's door, and the
    /// body's for a mood or a gaze, are told here only when they refused or
    /// failed, since their own topics tell how a taken ask went. The body
    /// tells its gestures and moves itself, and a busy refusal of one
    /// (#11816); `pai-actions` and `pai-tasks` tell every act of theirs
    /// themselves (`pai_ipc::robot_outcome`), so their receipts give none.
    pub fn action(&mut self, done: &ActionDone, at_us: u64) {
        let taken = done.outcome == ActionOutcome::Done;
        let who = match done.server {
            ActionServer::BodyMood
                if done.outcome == ActionOutcome::Refused
                    && done.reason == Some(ActionReason::Busy)
                    && BODY_TOLD_BY_ITSELF.contains(&done.operation.as_str()) =>
            {
                return;
            }
            ActionServer::BodyMood | ActionServer::BodyGaze if !taken => Actor::Body,
            ActionServer::Say if !taken => Actor::Voice,
            _ => return,
        };
        let outcome = match done.outcome {
            ActionOutcome::Done => Went::Did,
            ActionOutcome::Refused => Went::Dropped,
            ActionOutcome::Failed => Went::Failed,
        };
        let why = done
            .reason
            .and_then(|reason| serde_json::to_value(reason).ok())
            .and_then(|value| value.as_str().and_then(to_code));
        let ask = format!("{}-{}", done.server.source(), done.request_id);
        let began = at_us.saturating_sub(done.elapsed_us);
        self.end(
            ask,
            who,
            &done.operation,
            outcome,
            why,
            None,
            at_us,
            Some(began),
        );
    }

    /// Replies whose line never came are let go after [`REPLY_KEPT_US`],
    /// with nothing said of them: how they went is not known.
    pub fn tick(&mut self, now_us: u64) {
        self.replies
            .retain(|(_, began, _)| now_us.saturating_sub(*began) <= REPLY_KEPT_US);
        if self
            .decision
            .as_ref()
            .is_some_and(|(_, at)| now_us.saturating_sub(*at) > DECISION_US)
        {
            self.decision = None;
        }
    }
}
