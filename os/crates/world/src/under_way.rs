//! What the lamp is doing now, from what its parts say of themselves: the voice's `voice/state`, the
//! body's `body/gesture`, and the start and end of an act of the library's (`act/progress`). How an act
//! went is told by the part that did it, never made up here.
use crate::contract::{Actor, RobotOutcome, SelfDoing, Went};
use pai_msgs::{ActProgress, ActSort, ActStatus, BodyGesture, GestureState, Voice, VoiceState};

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

/// A gesture whose end was never said is over this long after it began.
const GESTURE_US: u64 = 20_000_000;

/// The name of an act of the library's, from `act.<name>`.
fn act_name(what: &str) -> Option<&str> {
    what.strip_prefix("act.")
}

/// What began and has not ended.
#[derive(Debug, Default)]
pub struct UnderWay {
    /// The body's gesture playing for an ask: its name and when it began.
    making: Option<(String, u64)>,
    /// Whether the one playing took the place of one by the same name whose
    /// own end is still to come.
    handed_on: bool,
    /// The act of the library's under way, by `pai-act`'s word: one plays at a time.
    act: Option<ActProgress>,
    /// When the last gesture of the lamp's own ended.
    ended_us: Option<u64>,
    /// The voice's state and since when.
    voice: Option<(Voice, u64)>,
}

impl UnderWay {
    pub fn new() -> Self {
        Self::default()
    }

    /// Since when the voice is in `state`, if it is.
    pub fn voice_since(&self, state: Voice) -> Option<u64> {
        self.voice
            .filter(|(voice, _)| *voice == state)
            .map(|(_, since)| since)
    }

    /// What the parts are doing now.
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
                asked_by: None,
            });
        }
        // Its pieces have no name of their own: the body plays each as `drawn`.
        if let Some(act) = &self.act {
            let lit = act.kind == ActSort::Light;
            doing.push(SelfDoing {
                who: if lit { Actor::Light } else { Actor::Body },
                what: act_name(&act.what).unwrap_or(&act.what).to_owned(),
                since_us: act.at_us,
                asked_by: act.asked_by.clone(),
            });
        } else if let Some((name, since)) = &self.making {
            doing.push(SelfDoing {
                who: Actor::Body,
                what: name.clone(),
                since_us: *since,
                asked_by: None,
            });
        }
        doing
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

    /// `act/progress`: an act of the library's started, or it is over.
    pub fn act_goes(&mut self, act: &ActProgress) {
        if act.status == ActStatus::Started {
            if act_name(&act.what).is_some() {
                self.act = Some(act.clone());
            }
        } else if self.act.as_ref().is_some_and(|under| under.id == act.id) {
            self.act = None;
        }
    }

    /// `pai-act` began again: the act it had under way went with it.
    pub fn acts_gone(&mut self) {
        self.act = None;
    }

    /// The body is gone, and what it played with it: nobody will say how that ended.
    pub fn body_gone(&mut self, at_us: u64) {
        self.made(at_us);
    }

    /// The gesture playing, if any, is over at `at_us`.
    fn made(&mut self, at_us: u64) {
        self.handed_on = false;
        if self.making.take().is_some() {
            self.ended_us = Some(at_us);
        }
    }

    /// `body/gesture`: what the body plays now, for [`Self::doing`]. How it
    /// went is its own end, [`Self::moved`].
    pub fn gesture(&mut self, gesture: &BodyGesture, at_us: u64) {
        let rest = gesture.source.is_none() && REST_MOVES.contains(&gesture.name.as_str());
        match gesture.state {
            GestureState::Began if !rest => {
                // An act that began with its light moves the body from here on.
                if let Some(act) = &mut self.act {
                    act.kind = ActSort::Move;
                }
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

    /// `voice/state`: what the voice does, and since when.
    pub fn voice_state(&mut self, state: &VoiceState, at_us: u64) {
        let now = state.with_somebody();
        if self.voice.map(|(voice, _)| voice) != Some(now) {
            self.voice = Some((now, at_us));
        }
    }

    /// The voice is gone, or began again.
    pub fn voice_gone(&mut self) {
        self.voice = None;
    }
}
