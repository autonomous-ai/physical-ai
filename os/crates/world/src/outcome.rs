//! `robot/outcome` from what the actors already say, with no actor changed
//! (Brain v3, piece 1's bridge, `docs/brain-v3-contract.md`): the body's
//! `body/gesture`, the voice's `voice/state`, `voice/said` and `voice/line`,
//! and the command servers' `actions/done`. Each ask seen ends with exactly
//! one outcome. When an actor comes to write `robot/outcome` itself, its part
//! here is deleted. Only closed names and codes are kept: never a word said.
use crate::contract::{Actor, Doing, Outcome, RobotOutcome, code, to_code};
use pai_msgs::{
    ActionDone, ActionOutcome, ActionServer, BodyGesture, GestureState, LineSource, SaidLine,
    Speech, Voice, VoiceState,
};
use std::collections::VecDeque;

/// The body's own moves at rest (`crates/body/src/idle.rs`, `MOVES`): the
/// body's life, not an ask, when nobody named asked for one.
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
/// At most this many replies waiting for their line.
pub const REPLIES_KEPT: usize = 16;

/// Operations of `pai-actions` that only read: not acts.
const ACTION_READS: [&str; 5] = [
    "volume_level",
    "list_reminders",
    "caps_get",
    "caps_put",
    "caps_remove",
];
/// Operations of `pai-tasks` that are acts; the rest only read.
const TASK_ACTS: [&str; 4] = ["work", "cancel", "stop", "confirm"];

/// The bridge's state: what began and has not ended.
#[derive(Debug, Default)]
pub struct Outcomes {
    /// The newest time an id was made of, and how many were made of it.
    given: (u64, u32),
    /// The body's gesture playing: its ask, name and when it began.
    making: Option<(String, String, u64)>,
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
    pub fn doing(&self) -> Vec<Doing> {
        let mut doing = Vec::new();
        if let Some((voice, since)) = self.voice
            && voice != Voice::Resting
        {
            let what = match voice {
                Voice::Listening => "listening",
                Voice::Thinking => "thinking",
                _ => "speaking",
            };
            doing.push(Doing {
                who: Actor::Voice,
                what: what.into(),
                since_us: since,
            });
        }
        if let Some((_, name, since)) = &self.making {
            doing.push(Doing {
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
        outcome: Outcome,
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
        outcome: Outcome,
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
            at_us,
            took_ms: began_us.map_or(0, |began| at_us.saturating_sub(began) / 1_000),
        };
        debug_assert!(outcome.check().is_ok(), "{outcome:?}");
        if outcome.check().is_ok() {
            self.out.push(outcome);
        }
    }

    /// `body/gesture`: began, over, or dropped (never began, or ended for
    /// a higher ask after it began: then cut).
    pub fn gesture(&mut self, gesture: &BodyGesture, at_us: u64) {
        let rest = gesture.source.is_none() && REST_MOVES.contains(&gesture.name.as_str());
        let name = gesture.name.as_str();
        match gesture.state {
            GestureState::Began => {
                // One that began and was never said over ended as this began.
                if let Some((ask, was, began)) = self.making.take() {
                    self.end(
                        ask,
                        Actor::Body,
                        &was,
                        Outcome::Did,
                        None,
                        None,
                        at_us,
                        Some(began),
                    );
                }
                if !rest {
                    let ask = self.ask_of(gesture, at_us);
                    self.making = Some((ask, name.into(), at_us));
                }
            }
            GestureState::Over => match self.making.take() {
                Some((ask, was, began)) if was == name => {
                    self.end(
                        ask,
                        Actor::Body,
                        name,
                        Outcome::Did,
                        None,
                        None,
                        at_us,
                        Some(began),
                    );
                }
                making => {
                    self.making = making;
                    if !rest {
                        let ask = self.ask_of(gesture, at_us);
                        self.end(
                            ask,
                            Actor::Body,
                            name,
                            Outcome::Did,
                            None,
                            None,
                            at_us,
                            None,
                        );
                    }
                }
            },
            GestureState::Dropped => {
                let why = gesture.why.as_deref().unwrap_or("");
                let ended = why.starts_with("ended");
                let by = gesture
                    .by
                    .as_deref()
                    .and_then(to_code)
                    .or_else(|| why.split_once("by ").and_then(|(_, by)| to_code(by)));
                let began = match &self.making {
                    Some((_, was, _)) if ended && was == name => self.making.take(),
                    _ => None,
                };
                if rest && began.is_none() {
                    return;
                }
                let (ask, began_us) = match began {
                    Some((ask, _, began)) => (ask, Some(began)),
                    None => (self.ask_of(gesture, at_us), None),
                };
                let (outcome, why) = if ended {
                    (Outcome::Cut, None)
                } else {
                    (Outcome::Dropped, reason(why, "dropped"))
                };
                self.end(ask, Actor::Body, name, outcome, why, by, at_us, began_us);
            }
        }
    }

    /// A gesture's ask: its mark when the body says one, else a new id.
    fn ask_of(&mut self, gesture: &BodyGesture, at_us: u64) -> String {
        match gesture.mark.as_deref().and_then(to_code) {
            Some(mark) if code(&format!("body:{mark}")) => format!("body:{mark}"),
            _ => self.id("body", at_us),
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
                Outcome::Did,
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
                Outcome::Failed,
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
                Outcome::Failed,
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
    /// other line as it begins.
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
            let outcome = if line.cut { Outcome::Cut } else { Outcome::Did };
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
                Outcome::Did,
                None,
                None,
                at_us,
                Some(began),
            );
        }
        let kind = match line.source {
            LineSource::Exact => "exact",
            LineSource::Cached => "cached",
            LineSource::Recording => "recording",
            LineSource::Reply => "reply",
        };
        let ask = self.id("voice-line", at_us);
        let cause = self.cause(at_us);
        self.line = Some((ask, kind.into(), at_us, cause));
    }

    /// `mind/decision` (`pai-mind`): one that said something is the cause
    /// of the next line the voice begins within [`DECISION_US`]. The voice
    /// speaks what the mind hands back, one answer at a time, and says no
    /// decision id itself.
    pub fn decision(&mut self, id: &str, said: bool, at_us: u64) {
        if said && code(id) {
            self.decision = Some((id.into(), at_us));
        }
    }

    /// The cause of a line beginning at `at_us`: the mind's newest decision
    /// that said something, once.
    fn cause(&mut self, at_us: u64) -> Option<String> {
        self.decision
            .take_if(|(_, at)| at_us >= *at && at_us - *at <= DECISION_US)
            .map(|(id, _)| id)
    }

    /// `actions/done`: a command server's receipt. `pai-actions`' acts are
    /// told here whatever their end; the body's, the voice's and the tasks'
    /// doors only when they refused or failed, since their own topics tell
    /// how a taken ask went.
    pub fn action(&mut self, done: &ActionDone, at_us: u64) {
        let taken = done.outcome == ActionOutcome::Done;
        let who = match done.server {
            ActionServer::Actions if !ACTION_READS.contains(&done.operation.as_str()) => {
                Actor::Actions
            }
            ActionServer::BodyMood | ActionServer::BodyGaze if !taken => Actor::Body,
            ActionServer::Say if !taken => Actor::Voice,
            ActionServer::Tasks if !taken && TASK_ACTS.contains(&done.operation.as_str()) => {
                Actor::Tasks
            }
            _ => return,
        };
        let outcome = match done.outcome {
            ActionOutcome::Done => Outcome::Did,
            ActionOutcome::Refused => Outcome::Dropped,
            ActionOutcome::Failed => Outcome::Failed,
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

/// The short code of a body's reason: `dropped: busy, skill` is `busy`.
fn reason(why: &str, word: &str) -> Option<String> {
    let rest = why.strip_prefix(word).unwrap_or(why);
    let rest = rest.trim_start_matches(':').trim();
    let first = rest.split(',').next().unwrap_or("");
    to_code(first)
}
