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
//! - `gate/hold`: what every actor and the choice must hold. While the lamp
//!   is asleep (`mood/state`), its own acts (`own`): the idle life and the
//!   moments it would start itself. Never a person's ask or something owed,
//!   so an alarm still rings and a person who speaks is still answered.
//!
//! A lamp whose controls say no slide is wired keeps its senses open. On a
//! lamp whose controls don't read the slide (`PAI_PRIVACY_CONTROLS` unset,
//! today's product), the voice reads it itself: the gate says open with why
//! `slide_elsewhere` until it is told what such a lamp gets.
//! Mute and the person's sleep stay with the voice for now (rules R6, R9 in
//! `docs/brain-v3-rules-in-code.md`); they move here when the voice says
//! them on the bus.
use pai_msgs::{ControlsState, GateHold, GateSenses, MoodState};

/// `controls/state` comes ten times a second. Silent this long after a slide
/// was seen, it is gone, and the slide with it.
pub const CONTROLS_GONE_US: u64 = 1_000_000;
/// `mood/state` comes each second. Silent this long, the lamp is not taken
/// to be asleep.
pub const MOOD_GONE_US: u64 = 3_000_000;
/// The scope held while the lamp is asleep: what it would start itself.
pub const OWN: &str = "own";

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
    asleep: Option<(bool, u64)>,
}

impl Gate {
    pub fn new() -> Self {
        Self::default()
    }

    /// A `controls/state` read at `now_us`.
    pub fn controls(&mut self, state: &ControlsState, now_us: u64) {
        let slide = slide_of(state);
        if matches!(slide, Slide::Read { .. }) {
            self.slide_seen = true;
        }
        self.slide = Some((slide, now_us));
    }

    /// A `mood/state` read at `now_us`.
    pub fn mood(&mut self, state: &MoodState, now_us: u64) {
        self.asleep = Some((state.asleep, now_us));
    }

    /// `gate/senses` at `now_us`.
    pub fn senses(&self, now_us: u64) -> GateSenses {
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
            Slide::Read { closed: false } | Slide::NotWired => open,
            Slide::Fault => shut("slide_fault"),
            Slide::Unsaid if self.slide_seen => shut("slide_unsaid"),
            Slide::Unsaid => GateSenses {
                open: true,
                why: Some("slide_elsewhere".to_owned()),
            },
        }
    }

    /// `gate/hold` at `now_us`.
    pub fn hold(&self, now_us: u64) -> GateHold {
        match self.asleep {
            Some((true, at_us)) if now_us.saturating_sub(at_us) < MOOD_GONE_US => GateHold {
                scopes: vec![OWN.to_owned()],
                why: Some("asleep".to_owned()),
            },
            _ => GateHold {
                scopes: Vec::new(),
                why: None,
            },
        }
    }
}

#[cfg(test)]
mod tests;
