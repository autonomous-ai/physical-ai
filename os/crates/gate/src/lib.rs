//! pai-gate's judgement, kept apart from the bus so it can be tested alone
//! (`docs/brain-v3.md`, the programs' table; `docs/brain-v3-contract.md`).
//!
//! The gate only closes. It says two things, each kept and said again every
//! second:
//!
//! - `gate/senses`: whether the senses may take anything in. Shut until the
//!   controls first say the slide is open or that none is wired, shut while
//!   the slide is closed, and shut while it can't be read: a slide that can't
//!   be read may be closed. Today's voice stays muted the same way while its
//!   slide is unknown (`voice/src/physical_privacy.rs`).
//! - `gate/hold`: what every actor and the choice must hold.
//!
//! - `act/request`: a person's stop, asked once for each (contract 0.57): a
//!   line `pai-call` judged a stop (`call/verdict`'s `kind: "stop"`), or a
//!   press the controls read as one (`controls/state`'s `latest_stop`), or a
//!   hand on the head while the lamp speaks (`controls/touch`'s
//!   `when_speaking`, by `voice/state`; contract 0.289).
//!   Every actor ends what it has under way, a person's own included, and
//!   `pai-body` stops the motors on it without waiting for any other part.
//!   After it, `gate/hold` holds `all` (why `stop`) until someone speaks to
//!   the lamp (`pai-call` judges a line called) or touches it anew, and never
//!   less than [`GateStop::HOLDS`]. So a lamp told to stop stays quiet, and starts
//!   nothing of its own a few seconds on (the PM's 23:07 on #12464).
//! - A hearing that couldn't say "stop" from "wait" (`call/verdict`'s
//!   `unsure`, contract 0.67) is no stop yet: `gate/hold` holds `move` (why
//!   `maybe_stop`) until the line's words tell, for [`GateStop::HOLDS`] at
//!   most, so the body is still already if it was one.
//!
//! The senses open only on a reading that says open, so the gate never says
//! open where today's voice would stay muted (contract 0.2). A lamp built
//! without a slide says open, with why `no_slide`. On a lamp whose controls
//! don't read the slide (`PAI_PRIVACY_CONTROLS` unset), the voice reads it
//! itself and the gate can't, so the senses stay shut (`slide_elsewhere`)
//! until the slide's reading is said on the bus.
//! A person's mute, and a person putting the lamp to sleep, shut the senses
//! too ([`mute`], contract 0.19). The gate keeps them on disk; until the
//! voice asks it on `gate/mute`, the voice's own record is what it reads.
use pai_msgs::{
    CallKind, CallVerdict, CalledWhy, ControlIntent, ControlsState, GateAskStopRequest, GateHold,
    GateScope, GateSenses, GateStop, StopBy, TouchEvent, TouchIntent, TouchSource, Voice,
    VoiceState,
};

pub mod mute;
pub use mute::Mute;

/// `controls/state` comes ten times a second. Silent this long after a slide
/// was seen, it is gone, and the slide with it.
pub const CONTROLS_GONE_US: u64 = 1_000_000;

/// What the controls last said of the privacy slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slide {
    /// A level was read: closed or open.
    Read { closed: bool },
    /// The slide is wired but its reading failed.
    Fault,
    /// The controls say no slide is wired on this lamp.
    NotWired,
    /// The controls say nothing of a slide: its reading is off, and the
    /// voice reads it itself.
    Unsaid,
}

/// The slide, as one `controls/state` says it.
pub fn slide_of(state: &ControlsState) -> Slide {
    if state.no_privacy_slide {
        return Slide::NotWired;
    }
    match &state.privacy {
        None => Slide::Unsaid,
        Some(switch) => match switch.muted {
            Some(closed) if switch.check().is_ok() => Slide::Read { closed },
            _ => Slide::Fault,
        },
    }
}

/// The gate's state: the newest of each input, timed by when it was read on
/// this host's clock.
#[derive(Debug, Default)]
pub struct Gate {
    slide: Option<(Slide, u64)>,
    /// A level was read from the slide since the gate started: from then on,
    /// a slide that can't be read shuts the senses.
    slide_seen: bool,
    /// A person's mute, as read at start and as asked since.
    mute: Option<Mute>,
    /// The newest stop said, kept for the hold after it.
    stop: Option<GateStop>,
    /// Someone has spoken to the lamp, or touched it, since that stop.
    called_since: bool,
    /// The two newest lines said to the lamp that asked for no stop, the newest
    /// last, and when each began: a stop a model finds in an earlier line comes after
    /// them. Two, as one of them may be the stop's own line, called again.
    last_called: [Option<(String, u64)>; 2],
    /// When a hand last came to the lamp.
    last_touch: Option<u64>,
    /// What the lamp's voice last said it does, and when.
    voice: Option<(Voice, u64)>,
    /// The newest press the controls read as a stop, by its session and
    /// sequence: `None` until the controls are first read. The press kept
    /// in the first reading is an old one, never acted on.
    touch_seen: Option<Option<(String, u64)>>,
    /// The newest stop said's id ([`said_id`]): its verdict read again is
    /// no second stop, whatever came between.
    stopped_line: Option<String>,
    /// The pause that may be a stop, until its line's words tell.
    maybe: Option<Maybe>,
    /// The newest such hearing's id ([`said_id`]): read again, it holds
    /// nothing anew.
    maybe_id: Option<String>,
}

/// A hearing that may be a stop.
#[derive(Debug)]
struct Maybe {
    /// Its line; empty until the line it was heard before has begun.
    line: String,
    at_us: u64,
}

impl Gate {
    pub fn new() -> Self {
        Self::default()
    }

    /// A `controls/state` read at `now_us`.
    /// A `controls/state` read at `now_us`; a new press read as a stop is
    /// returned, to be asked on `act/request`.
    pub fn controls(&mut self, state: &ControlsState, now_us: u64) -> Option<GateStop> {
        let slide = slide_of(state);
        if matches!(slide, Slide::Read { .. }) {
            self.slide_seen = true;
        }
        self.slide = Some((slide, now_us));
        let press = state
            .latest_stop
            .as_ref()
            .filter(|press| state.enabled && press.enabled && press.intent == ControlIntent::Stop)
            .map(|press| (press.session_id.clone(), press.stamp.sequence));
        let first = self.touch_seen.is_none();
        let seen = self.touch_seen.replace(press.clone()).flatten();
        // A press on a lamp muted or put to sleep wakes it (the voice's): no stop.
        let resting = self.mute != Some(Mute::Open);
        if first || press.is_none() || press == seen || resting {
            return None;
        }
        Some(self.stopped(
            // Its own also after `pai-gate` begins again: a count would name the last one's.
            format!("touch-{now_us}"),
            StopBy::Touch,
            now_us,
            now_us,
        ))
    }

    /// A `call/verdict` read at `now_us`. A fresh verdict of kind `stop`
    /// (contract 0.56) for a line not stopped for yet is returned, to be said
    /// on `act/request`. The verdict is kept on the bus, so one read at start,
    /// or read again, is never a second stop.
    ///
    /// One that is `unsure` (contract 0.67) may be a stop: kept for
    /// [`Self::hold`] until a verdict on its line says what it was.
    ///
    /// A `settled` stop (contract 0.114) repeats one said before it, which may
    /// have had no line's id yet: it is no second stop.
    pub fn verdict(&mut self, verdict: &CallVerdict, now_us: u64) -> Option<GateStop> {
        self.unsure(verdict, now_us);
        self.called(verdict, now_us);
        if verdict.kind != Some(CallKind::Stop)
            || verdict.settled
            || now_us.saturating_sub(verdict.at_us) >= GateStop::FRESH.as_micros() as u64
            || self.stopped_line.as_deref() == Some(said_id(verdict).as_str())
        {
            return None;
        }
        self.stopped_line = Some(said_id(verdict));
        // As old as its line's end, or as it was heard in a line still open. Not as its line's start:
        // a story asked for since is what they stop. Nor as its verdict, which comes after the words
        // are read: a line said meanwhile is still answered.
        let said_us = verdict.ended_us.unwrap_or(verdict.at_us);
        Some(self.stopped(said_id(verdict), StopBy::Said, said_us, now_us))
    }

    /// A fresh verdict that a line was said to the lamp, and asks for no stop
    /// and no pause, ends the hold of a stop before it. The stop's own line
    /// may say so too: "Stop, what time is it?" is heard as a stop first, and
    /// then its words ask more, so it is answered. "Hey Lamp, stop" is called
    /// before its stop, never after. Any other line counts from when it began:
    /// a yes that a model gives after the stop, to a line said before it, is
    /// nobody speaking to the lamp again.
    ///
    /// A `settled` call repeats an early one, and may be of a line said before
    /// the stop, so it ends no hold. A computer's line has no other verdict.
    fn called(&mut self, verdict: &CallVerdict, now_us: u64) {
        let fresh = now_us.saturating_sub(verdict.at_us) < GateStop::FRESH.as_micros() as u64;
        if fresh
            && verdict.called.open
            && (!verdict.settled || verdict.called.why == Some(CalledWhy::Computer))
            && !verdict.unsure
            && matches!(verdict.kind, None | Some(CallKind::Start))
        {
            let [older, newer] = std::mem::take(&mut self.last_called);
            let same = |(line, _): &(String, u64)| *line == verdict.line;
            let other = if newer.as_ref().is_some_and(same) {
                older
            } else {
                newer
            };
            self.last_called = [other, Some((verdict.line.clone(), began_us(verdict)))];
            self.called_since |= self.stop.as_ref().is_some_and(|stop| {
                let own = stop.id == verdict.line;
                let since = if own {
                    verdict.at_us
                } else {
                    began_us(verdict)
                };
                since > stop.said()
            });
        }
    }

    /// A `controls/touch` read at `now_us`: a hand that came to the lamp after
    /// a stop ends its hold. The press that made the stop began before it, so
    /// it never does.
    /// A hand that means stop while the lamp speaks is a stop to ask, once for
    /// each hand. A button's press comes in `controls/state`, spoken over or not.
    pub fn touched(&mut self, touch: &TouchEvent, now_us: u64) -> Option<GateStop> {
        let fresh = now_us.saturating_sub(touch.observed_us) < GateStop::FRESH.as_micros() as u64;
        if fresh && touch.enabled {
            self.last_touch = self.last_touch.max(Some(touch.began_us));
            self.called_since |= self
                .stop
                .as_ref()
                .is_some_and(|stop| touch.began_us > stop.said());
        }
        let speaks = self.voice.is_some_and(|(voice, at_us)| {
            voice == Voice::Speaking
                && now_us.saturating_sub(at_us) < VoiceState::LASTS.as_micros() as u64
        });
        let asks = fresh
            && touch.enabled
            && touch.source != TouchSource::Primary
            && touch.intent(speaks, self.mute != Some(Mute::Open)) == Some(TouchIntent::Stop);
        let stopped_by_it =
            (self.stop.as_ref()).is_some_and(|stop| stop.said() >= touch.began_us.max(1));
        (asks && !stopped_by_it).then(|| {
            self.stopped(
                format!("touch-{now_us}"),
                StopBy::Touch,
                touch.began_us,
                now_us,
            )
        })
    }

    /// `voice/state` read at `now_us`.
    pub fn voice(&mut self, state: VoiceState, now_us: u64) {
        self.voice = Some((state.state, now_us));
    }

    fn unsure(&mut self, verdict: &CallVerdict, now_us: u64) {
        let fresh = now_us.saturating_sub(verdict.at_us) < GateStop::FRESH.as_micros() as u64;
        if verdict.unsure && verdict.kind == Some(CallKind::Pause) {
            let id = said_id(verdict);
            if fresh && self.maybe_id.as_ref() != Some(&id) {
                self.maybe = Some(Maybe {
                    line: verdict.line.clone(),
                    at_us: now_us,
                });
                self.maybe_id = Some(id);
            }
        } else if let Some(maybe) = self.maybe.as_mut() {
            if verdict.unsure {
                // The line it was heard before the start of.
                maybe.line.clone_from(&verdict.line);
            } else if verdict.kind == Some(CallKind::Stop) || maybe.line == verdict.line {
                self.maybe = None;
            }
        }
    }

    fn stopped(&mut self, id: String, by: StopBy, said_us: u64, now_us: u64) -> GateStop {
        // Known only after it was said, so somebody may have called the lamp again, or touched it, by
        // now: the quiet after it is over already. Its own line's call is not one.
        self.called_since = self
            .last_called
            .iter()
            .flatten()
            .any(|(line, began)| *line != id && *began > said_us)
            || self.last_touch.is_some_and(|began| began > said_us);
        let stop = GateStop {
            id,
            by,
            at_us: now_us,
            said_us: Some(said_us.clamp(1, now_us.max(1))),
        };
        self.stop = Some(stop.clone());
        stop
    }

    /// The model that answered a line found it a stop (`gate/ask_stop`,
    /// contract 0.122), read at `now_us`: the stop to ask on `act/request`, or
    /// none when one asked no earlier has ended all this one would, or this very
    /// line was a stop already, so nothing is stopped twice.
    pub fn ask_stop(&mut self, ask: &GateAskStopRequest, now_us: u64) -> Option<GateStop> {
        if self
            .stop
            .as_ref()
            .is_some_and(|stop| stop.said() >= ask.said_us)
            || self.stopped_line.as_ref() == Some(&ask.line)
        {
            return None;
        }
        self.stopped_line = Some(ask.line.clone());
        Some(self.stopped(ask.line.clone(), StopBy::Said, ask.said_us, now_us))
    }

    /// A person's mute, as kept ([`mute::load`]) or as just asked: it shuts
    /// the senses at once, before it is kept.
    pub fn muted(&mut self, mute: Mute) {
        self.mute = Some(mute);
    }

    /// `gate/senses` at `now_us`: the slide's reading first, then a
    /// person's mute, which shuts whatever the slide says.
    pub fn senses(&self, now_us: u64) -> GateSenses {
        let senses = self.slide_senses(now_us);
        if !senses.open {
            return senses;
        }
        let shut = |why: &str| GateSenses {
            open: false,
            why: Some(why.to_owned()),
        };
        match self.mute {
            None => shut("unknown"),
            Some(Mute::Muted) => shut("muted"),
            Some(Mute::PutToSleep) => shut("put_to_sleep"),
            Some(Mute::Open) => senses,
        }
    }

    fn slide_senses(&self, now_us: u64) -> GateSenses {
        let shut = |why: &str| GateSenses {
            open: false,
            why: Some(why.to_owned()),
        };
        let open = GateSenses {
            open: true,
            why: None,
        };
        let Some((slide, at_us)) = self.slide else {
            return shut("unknown");
        };
        if self.slide_seen && now_us.saturating_sub(at_us) >= CONTROLS_GONE_US {
            return shut("controls_gone");
        }
        match slide {
            Slide::Read { closed: true } => shut("slide"),
            Slide::Read { closed: false } => open,
            Slide::NotWired => GateSenses {
                open: true,
                why: Some("no_slide".to_owned()),
            },
            Slide::Fault => shut("slide_fault"),
            Slide::Unsaid if self.slide_seen => shut("slide_unsaid"),
            Slide::Unsaid => shut("slide_elsewhere"),
        }
    }

    /// `gate/hold` at `now_us`: `all` after a stop, until the lamp is spoken
    /// to or touched and for [`GateStop::HOLDS`] at least, and `move` while
    /// a hearing may be one.
    pub fn hold(&self, now_us: u64) -> GateHold {
        if let Some(stop) = &self.stop
            && (!self.called_since
                || now_us.saturating_sub(stop.said()) < GateStop::HOLDS.as_micros() as u64)
        {
            return GateHold {
                scopes: vec![GateScope::All.as_str().to_owned()],
                why: Some(GateStop::WHY.to_owned()),
            };
        }
        let (mut scopes, mut why) = (Vec::new(), None);
        if self.maybe.as_ref().is_some_and(|maybe| {
            now_us.saturating_sub(maybe.at_us) < GateStop::HOLDS.as_micros() as u64
        }) {
            scopes.push(GateScope::Move.as_str().to_owned());
            why = Some(GateHold::MAYBE_STOP.to_owned());
        }
        GateHold { scopes, why }
    }
}

/// When the verdict's line began, on the lamp's clock.
fn began_us(verdict: &CallVerdict) -> u64 {
    verdict
        .at_us
        .saturating_sub(u64::from(verdict.waited_ms) * 1_000)
}

/// A stop said's id: its line's, or, before any line began, the verdict's
/// own time (`said-<at_us>`), which is one for each verdict.
fn said_id(verdict: &CallVerdict) -> String {
    if verdict.line.is_empty() {
        format!("said-{}", verdict.at_us)
    } else {
        verdict.line.clone()
    }
}

#[cfg(test)]
mod tests;
