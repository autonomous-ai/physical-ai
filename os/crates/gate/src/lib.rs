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
//! The senses open only on a reading that says open, so the gate never says
//! open where today's voice would stay muted (contract 0.2). A lamp built
//! without a slide says open, with why `no_slide`. On a lamp whose controls
//! don't read the slide (`PAI_PRIVACY_CONTROLS` unset), the voice reads it
//! itself and the gate can't, so the senses stay shut (`slide_elsewhere`)
//! until the slide's reading is said on the bus.
//! A person's mute, and a person putting the lamp to sleep, shut the senses
//! too ([`mute`], contract 0.19). The gate keeps them on disk; until the
//! voice asks it on `gate/mute`, the voice's own record is what it reads.
use pai_msgs::{ControlsState, GateHold, GateSenses, MoodState};

pub mod mute;
pub use mute::Mute;

/// `controls/state` comes ten times a second. Silent this long after a slide
/// was seen, it is gone, and the slide with it.
pub const CONTROLS_GONE_US: u64 = 1_000_000;
/// `mood/state` comes each second. Silent this long, the lamp is not taken
/// to be asleep.
pub const REST_GONE_US: u64 = 3_000_000;
/// Falling asleep is the lamp's own act too: what it starts itself is held
/// this long after, so that it can sink into its fold first (`pai-body`'s
/// `fall_asleep`, 8.6 s, and its ease).
pub const SETTLES_US: u64 = 12_000_000;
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
    /// Since when the gate has seen it fall asleep; `None` awake, or asleep
    /// already when the gate started.
    fell_asleep: Option<u64>,
    /// A person's mute, as read at start and as asked since.
    mute: Option<Mute>,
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

    /// A person's mute, as kept ([`mute::load`]) or as just asked: it shuts
    /// the senses at once, before it is kept.
    pub fn muted(&mut self, mute: Mute) {
        self.mute = Some(mute);
    }

    /// A `mood/state` read at `now_us`: the one sleep rule.
    pub fn rest(&mut self, state: &MoodState, now_us: u64) {
        match (self.asleep, state.asleep) {
            (Some((false, _)), true) => self.fell_asleep = Some(now_us),
            (_, false) => self.fell_asleep = None,
            _ => {}
        }
        self.asleep = Some((state.asleep, now_us));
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

    /// `gate/hold` at `now_us`.
    pub fn hold(&self, now_us: u64) -> GateHold {
        let settled = self
            .fell_asleep
            .is_none_or(|since| now_us.saturating_sub(since) >= SETTLES_US);
        match self.asleep {
            Some((true, at_us)) if settled && now_us.saturating_sub(at_us) < REST_GONE_US => {
                GateHold {
                    scopes: vec![OWN.to_owned()],
                    why: Some("asleep".to_owned()),
                }
            }
            _ => GateHold {
                scopes: Vec::new(),
                why: None,
            },
        }
    }
}

#[cfg(test)]
mod tests;
