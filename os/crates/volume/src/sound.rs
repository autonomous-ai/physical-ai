//! The speaker's volume: read, change, read back.
//!
//! On lamp-4ace the speaker is an ALSA software volume with one control
//! (`Speaker` on the card `allwinnerhdmi`, a hundred points over 30 dB, so
//! 0.3 dB a point). `pai-voice` is the only writer of it.
//!
//! Louder and quieter are the same size, [`STEP`] points, about 6 dB: a
//! change a person hears clearly without it being a jump, and one "louder"
//! undoes one "quieter". Quieter stops at [`FLOOR`], the least that can
//! still be heard across a desk; silence is its own request, mute. V1 made
//! louder a tenth of the range and quieter a halving, so that one "a bit
//! quieter" took three or more "louder" to undo; that is not kept
//! (docs/volume.md). The step is reasoned, not yet heard by a person.

use crate::kept_volume::Kept;
use pai_ipc::action_evidence::Reporter;
use pai_ipc::settled::Outcome;
use pai_msgs::{
    ActionEffect, ActionEffectKind, ActionEffectResult, ActionOrigin, SpeakerMuteChange,
    VolumeDirection,
};
use std::{
    io,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// One louder or one quieter, in points: about 6 dB on the lamp's control.
pub const STEP: u8 = 20;
/// Where quieter stops, in points. Below it is mute's.
pub const FLOOR: u8 = 10;

/// A volume control, in points from 0 to 100.
pub trait Mixer {
    fn get(&mut self) -> io::Result<u8>;
    fn set(&mut self, level: u8) -> io::Result<()>;

    /// Optional fresh diagnostic baseline for absolute writes. Implementations
    /// must bound their own work to DIAGNOSTIC_WAIT, independently of get/set.
    /// Unsupported backends supply unknown evidence without an extra read.
    fn diagnostic_get(&mut self) -> io::Result<u8> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no bounded volume probe",
        ))
    }
}

/// Retained evidence from the sole mixer owner. A later successful read cannot
/// erase an intervening zero or loss. Sequence distinguishes actual observation
/// work from an unchanged cache; exhausted identities can never authorize audio.
#[derive(Clone, Copy)]
pub(crate) struct Observation {
    pub raw: Option<u8>,
    pub revocation: Option<u64>,
    pub sequence: Option<u64>,
}

/// The rules, over whatever control there is.
pub struct Volume<M> {
    mixer: M,
    evidence: Reporter,
    pending_effect: Option<RawEffect>,
    /// Both endpoints of the last operation, in the user's scale. Never filled from heard_raw.
    measured: Option<(u8, u8)>,
    /// The product's ceiling, never replaced by a temporary limit.
    product_ceiling: u8,
    /// A temporary raw ceiling, independent of the person's volume. It holds until somebody asks for more.
    limit: Option<u8>,
    /// Somebody asked for more than a ceiling that still stands: it holds the volume no longer, and as it ends the
    /// day's level comes back.
    waived: bool,
    /// While a ceiling stands, the level is one that somebody asked for, and not the ceiling's own.
    chosen: bool,
    /// The level by which somebody has just gone over a ceiling, until its owner keeps that.
    went_over: Option<u8>,
    /// Where it stood when it was muted.
    before_mute: Option<u8>,
    /// What a limit lowered (from, to), given back on release if the mixer
    /// is still where the limit left it. A person's later change forgets
    /// it, unless the limit held that change down ([`Volume::settle`]).
    lowered: Option<(u8, u8)>,
    observed: Option<u8>,
    last_observed: Option<u8>,
    observation_revocation: Option<u64>,
    observation_sequence: Option<u64>,
    /// The raw level last read from the mixer, as it is (`heard`).
    heard_raw: Option<u8>,
    /// Told each level a person's change left, and each mute (`kept_volume`, #5551).
    keeper: Option<Box<dyn crate::kept_volume::Keep + Send>>,
}

/// Operation-local raw evidence, deliberately separate from permission and
/// display caches. A write invalidates the endpoint even when set returns Err;
/// an actual readback survives a later target-validation or reply failure.
#[derive(Default)]
struct RawEffect {
    before: Option<u8>,
    after: Option<u8>,
    writing: bool,
}

impl RawEffect {
    fn read(&mut self, raw: Option<u8>) {
        if !self.writing {
            self.before = raw;
        }
        self.after = raw;
    }

    fn effect(self, origin: ActionOrigin) -> ActionEffect {
        let mut effect = ActionEffect::unknown(ActionEffectKind::Volume, origin);
        if let (Some(before), Some(after)) = (self.before, self.after) {
            effect.volume_direction = match after.cmp(&before) {
                std::cmp::Ordering::Greater => VolumeDirection::Up,
                std::cmp::Ordering::Less => VolumeDirection::Down,
                std::cmp::Ordering::Equal => VolumeDirection::Unchanged,
            };
            effect.effect_result = if before == after {
                ActionEffectResult::NoChange
            } else {
                ActionEffectResult::Applied
            };
            effect.speaker_mute = match (before == 0, after == 0) {
                (false, true) => SpeakerMuteChange::Muted,
                (true, false) => SpeakerMuteChange::Unmuted,
                _ => SpeakerMuteChange::Unchanged,
            };
        }
        effect
    }
}

const UNREAD: &str = "I could not read my speaker's volume.";
const UNCONFIRMED: &str = "I could not confirm my speaker's volume changed.";
const UNCHANGED: &str = "I could not change my speaker's volume.";

impl<M: Mixer> Volume<M> {
    pub fn new(mixer: M, ceiling: u8) -> Self {
        Self {
            mixer,
            evidence: Reporter::default(),
            pending_effect: None,
            measured: None,
            product_ceiling: ceiling.clamp(1, 100),
            limit: None,
            waived: false,
            chosen: false,
            went_over: None,
            before_mute: None,
            lowered: None,
            observed: None,
            last_observed: None,
            observation_revocation: Some(0),
            observation_sequence: Some(0),
            heard_raw: None,
            keeper: None,
        }
    }

    /// Attach the sole volume owner's observer before startup restoration.
    /// It remains source-unknown until a fresh mixer observation succeeds.
    pub fn reporting(mut self, reporter: Reporter) -> Self {
        self.evidence = reporter;
        self
    }

    fn observing<T>(
        &mut self,
        origin: ActionOrigin,
        absolute: bool,
        action: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let ticket = self
            .evidence
            .enabled()
            .then(|| self.evidence.begin(ActionEffectKind::Volume, origin));
        let mut raw = RawEffect::default();
        if absolute && ticket.is_some() {
            let before = self.mixer.diagnostic_get().ok().filter(|raw| *raw <= 100);
            self.evidence.source_known(before.is_some());
            raw.read(before);
        }
        self.pending_effect = Some(raw);
        let result = action(self);
        let raw = self
            .pending_effect
            .take()
            .expect("volume observation is scoped");
        self.measured = raw
            .before
            .zip(raw.after)
            .map(|(a, b)| (self.level_at(a).volume, self.level_at(b).volume));
        if let Some(ticket) = ticket {
            ticket.finish(raw.effect(origin));
        }
        result
    }

    pub(crate) fn measured(&self) -> Option<(u8, u8)> {
        self.measured
    }

    /// Each level a person's change leaves is told to `keeper`, and each mute
    /// and its end; a temporary limit is not (`kept_volume`, #5551).
    pub fn keeping(mut self, keeper: Box<dyn crate::kept_volume::Keep + Send>) -> Self {
        self.keeper = Some(keeper);
        self
    }

    /// What a person's change from `was` that read back `now` leaves. By day `now` is theirs, and kept. While a temporary
    /// ceiling stands, whether it holds the volume or somebody went over it, what they ask for is for that time, louder and
    /// quieter alike: the level from before is still theirs, and comes back with the ceiling's end (#13006, 27 Dec).
    fn settle(&mut self, was: u8, now: u8) {
        if now > 0 {
            self.not_muted();
        }
        if self.limit.is_none() && !self.waived {
            self.lowered = None;
            self.chosen = false;
            self.kept(now);
        } else if now > 0 {
            // Out of a mute, the level from before is the one it was muted at.
            let own = Some(was).filter(|was| *was > 0).or(self.before_mute);
            let day = self.lowered.map(|(day, _)| day).or(own);
            self.lowered = day.map(|day| (day, now));
        }
    }

    fn kept(&mut self, level: u8) {
        if level > 0
            && let Some(keeper) = self.keeper.as_mut()
        {
            keeper.keep(level);
        }
    }

    /// The speaker is silent by a person's word: kept, with the level that is
    /// theirs, the one their unmute gives back.
    fn muted(&mut self) {
        let own = match self.lowered {
            Some((from, _)) => from,
            None => self.before_mute.unwrap_or(self.product_ceiling / 2),
        };
        if let Some(keeper) = self.keeper.as_mut() {
            keeper.mute(Some(own.max(1)));
        }
    }

    fn not_muted(&mut self) {
        if let Some(keeper) = self.keeper.as_mut() {
            keeper.mute(None);
        }
    }

    /// At a start, what the person left ([`crate::kept_volume::read`]) set back:
    /// their level, or their mute with the level it goes back to.
    pub fn restore_kept(&mut self, kept: Kept) -> Result<u8, String> {
        match kept {
            Kept::Level(level) => self.restore(level),
            Kept::Muted(own) => self.observing(ActionOrigin::Automatic, true, |owner| {
                let now = owner.write(0)?;
                if now > 0 {
                    owner.record_observation(None);
                    return Err(UNCONFIRMED.to_owned());
                }
                if (owner.waived || owner.limit.is_some())
                    && let Some((_, night)) = owner.lowered
                {
                    owner.before_mute = Some(night.max(1));
                    return Ok(now);
                }
                let ceiling = owner.ceiling();
                owner.lowered = (owner.limit.is_some() && own > ceiling).then_some((own, ceiling));
                owner.before_mute = Some(own.min(ceiling));
                Ok(now)
            }),
        }
    }

    /// At a start, the level kept from before, set back: never past the
    /// ceiling and never silent. Read back, as any write, and the read-back
    /// itself must be in 1..=ceiling: a control that rounds a point down to
    /// silence, or up past the ceiling, is not a level set back.
    pub fn restore(&mut self, kept: u8) -> Result<u8, String> {
        self.observing(ActionOrigin::Automatic, true, |owner| {
            owner.restore_inner(kept)
        })
    }

    fn restore_inner(&mut self, kept: u8) -> Result<u8, String> {
        if (self.waived || self.limit.is_some())
            && let Some((_, night)) = self.lowered
        {
            return self.write(night.max(1));
        }
        let ceiling = self.ceiling();
        let now = self.write(kept.clamp(1, ceiling))?;
        if (1..=ceiling).contains(&now) {
            // Under a limit that stands already, its release still gives it back.
            self.lowered = (self.limit.is_some() && kept > ceiling)
                .then_some((kept.min(self.product_ceiling), now));
            Ok(now)
        } else {
            self.record_observation(None);
            Err(UNCONFIRMED.to_owned())
        }
    }

    /// The volume as last read from the mixer, with no new read: what
    /// `speaker/volume` says after each call (`volume_out`). None before a
    /// first read.
    pub fn heard(&self) -> Option<Level> {
        self.heard_raw.map(|raw| self.level_at(raw))
    }

    pub fn observed(&self) -> Option<u8> {
        self.observed
    }

    pub(crate) fn observation(&self) -> Observation {
        Observation {
            raw: self.observed,
            revocation: self.observation_revocation,
            sequence: self.observation_sequence,
        }
    }

    fn record_observation(&mut self, raw: Option<u8>) {
        // Readback above an active accepted limit is known hardware state, but
        // is not evidence that requested audio may play. level() still reports
        // the real raw value to its caller; this cache is output permission.
        let raw = raw.filter(|raw| *raw <= 100 && (self.limit.is_none() || *raw <= self.ceiling()));
        if (raw.is_none() && self.last_observed.is_some())
            || (raw == Some(0) && self.last_observed != Some(0))
        {
            self.observation_revocation = self
                .observation_revocation
                .and_then(|revision| revision.checked_add(1));
        }
        self.observation_sequence = self
            .observation_sequence
            .and_then(|sequence| sequence.checked_add(1));
        self.last_observed = raw;
        self.observed = self
            .observation_revocation
            .and(self.observation_sequence)
            .and(raw);
    }

    fn read(&mut self) -> io::Result<u8> {
        self.observed = None;
        let result = self.mixer.get();
        let raw = result.as_ref().ok().copied().filter(|raw| *raw <= 100);
        self.evidence.source_known(raw.is_some());
        if let Some(effect) = self.pending_effect.as_mut() {
            effect.read(raw);
        }
        if let Ok(raw) = result {
            self.heard_raw = Some(raw);
        }
        self.record_observation(result.as_ref().ok().copied());
        result
    }

    fn write_raw(&mut self, raw: u8) -> io::Result<()> {
        // Successful write-in-progress invalidation is not itself observation
        // loss. The following real read or write failure settles its evidence.
        self.observed = None;
        if let Some(effect) = self.pending_effect.as_mut() {
            effect.writing = true;
            effect.after = None;
        }
        let result = self.mixer.set(raw);
        if result.is_err() {
            self.evidence.source_known(false);
            self.record_observation(None);
        }
        result
    }

    fn ceiling(&self) -> u8 {
        self.limit.map_or(self.product_ceiling, |limit| {
            limit.min(self.product_ceiling)
        })
    }

    /// What a limit lowered (from, to), while it is still to be given back.
    pub fn lowered(&self) -> Option<(u8, u8)> {
        self.lowered
    }

    /// The (from, to) a limit lowered before a restart, as [`Volume::lowered`]
    /// said it then. The release gives `from` back only while the mixer still
    /// reads `to`, so a change made meanwhile still stands.
    pub fn restore_lowered(&mut self, lowered: (u8, u8)) {
        self.lowered = Some(lowered);
    }

    /// Whether somebody went over a ceiling that still stands, as its owner keeps it. Said before [`Volume::set_limit`].
    pub(crate) fn set_waived(&mut self, waived: bool) {
        self.waived = waived;
    }

    /// The level by which somebody has just gone over a ceiling, once.
    pub(crate) fn take_went_over(&mut self) -> Option<u8> {
        self.went_over.take()
    }

    /// After a start while a ceiling stands: the level it was left at in that time, and not the day's that
    /// [`Volume::restore_kept`] may have set back already, louder or quieter. Muted, it is what an unmute gives.
    pub(crate) fn back_to_the_night(&mut self) -> Result<Level, String> {
        self.observing(ActionOrigin::Automatic, false, |owner| {
            let mut now = owner.read().map_err(|_| UNREAD.to_owned())?;
            if let Some((_, night)) = owner.lowered {
                // A control may read a point under what the ceiling wrote.
                owner.chosen = owner.waived || night.saturating_add(1) < owner.ceiling();
                if now == 0 {
                    owner.before_mute = Some(night.max(1));
                } else if now != night {
                    now = owner.write(night)?;
                }
            }
            Ok(owner.level_at(now))
        })
    }

    /// Does `change` to `raw`, which somebody asked for. A temporary ceiling is there for what the lamp does by itself and
    /// not against a person: with more than it allows it holds no longer. If the control fails, all is as it was.
    fn asked_for<T>(
        &mut self,
        raw: u8,
        went: impl Fn(&T) -> bool,
        change: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let before = (self.limit, self.waived, self.went_over);
        if self.limit.is_some_and(|limit| raw > limit) {
            (self.limit, self.waived, self.went_over) = (None, true, Some(raw));
        }
        let done = change(self);
        if !went(&done) {
            (self.limit, self.waived, self.went_over) = before;
        }
        done
    }

    /// Apply a raw ceiling of 1..=100, bounded by the product's ceiling.
    /// A louder mixer is lowered now; a quieter or muted one is left alone.
    /// The restriction stays active even if its hardware change fails:
    /// a later call or another `set_limit` can try the bounded write again.
    ///
    /// `None` releases the restriction, unless somebody only went over it ([`Volume::set_waived`]). It writes back only the level a limit
    /// lowered, and only while the mixer still reads what that limit wrote:
    /// any person's change in between stands (#5753). A remembered pre-mute
    /// level is lowered with the limit too, and the release never unmutes;
    /// still muted at the release, the person's own level is the one their
    /// later unmute gives back (the first builder's (a), 30 Nov, #9055). The level to give back is
    /// read with [`Volume::lowered`] and put back after a restart with
    /// [`Volume::restore_lowered`]; the caller keeps it durable (#6479).
    /// The result reports the actual level, not proof of durable storage;
    /// the caller owns the limit's lifetime and restart recovery.
    pub fn set_limit(&mut self, limit: Option<u8>) -> Result<Level, String> {
        self.observing(ActionOrigin::Automatic, false, |owner| {
            owner.set_limit_inner(limit)
        })
    }

    fn set_limit_inner(&mut self, limit: Option<u8>) -> Result<Level, String> {
        if limit.is_some_and(|limit| !(1..=100).contains(&limit)) {
            return Err("volume limit must be a whole number from 1 to 100".into());
        }
        self.limit = limit;
        // The ceiling's time is over, and with it what they asked for in it.
        self.chosen &= limit.is_some() || self.waived;
        let ceiling = self.ceiling();
        if limit.is_some() {
            // A muted lamp's level above the limit is given back at the
            // release too, once an unmute brings it to the limit (#9048).
            if let Some(level) = self.before_mute.filter(|level| *level > ceiling)
                && self.lowered.is_none()
            {
                self.lowered = Some((level, ceiling));
            }
            self.before_mute = self.before_mute.map(|level| level.min(ceiling));
        }
        let current = self.read().map_err(|_| UNREAD.to_owned())?;
        let taken = self.lowered;
        let now = if limit.is_some() && current > ceiling {
            let from = self.lowered.map_or(current, |(from, _)| from);
            let now = self.write(ceiling)?;
            self.lowered = Some((from, now));
            now
        } else if limit.is_none() && self.waived {
            current
        } else if limit.is_none()
            && let Some((from, to)) = self.lowered.take()
            && current == to
        {
            self.write(from.min(ceiling))?
        } else if limit.is_none()
            && current == 0
            && let Some((from, to)) = taken
            && self.before_mute.is_some_and(|level| level <= to)
        {
            // Still muted at the release: it stays muted, and the person's
            // own level, not the limit's, is the one their unmute gives back
            // (the first builder's (a), 30 Nov 11:35, on #9055).
            self.before_mute = Some(from.min(ceiling));
            current
        } else {
            current
        };
        Ok(self.level_at(now))
    }

    /// Every write goes through the current limit. A control may round by
    /// a point, but an active limit never confirms a level above its ceiling,
    /// nor a request for silence that still reads above zero.
    fn write(&mut self, to: u8) -> Result<u8, String> {
        let ceiling = self.ceiling();
        let to = if self.limit.is_some() {
            to.min(ceiling)
        } else {
            to
        };
        self.write_raw(to).map_err(|_| UNCHANGED.to_owned())?;
        match self.read() {
            Ok(now)
                if now.abs_diff(to) <= 1
                    && (self.limit.is_none() || (now <= ceiling && (to != 0 || now == 0))) =>
            {
                Ok(now)
            }
            _ => {
                self.record_observation(None);
                Err(UNCONFIRMED.to_owned())
            }
        }
    }

    /// Set, read back, and say what is there now. A control may round: one
    /// point either way is the level asked for.
    fn change(&mut self, from: u8, to: u8, said: impl Fn(u8) -> String) -> Outcome {
        match self.write(to) {
            Ok(now) if now != from || to == from => {
                self.settle(from, now);
                // An unmute asks for no level of its own.
                self.chosen |= from > 0 && now > 0 && now != self.ceiling();
                Outcome::Done(said(now))
            }
            Ok(_) => {
                self.record_observation(None);
                Outcome::Failed(UNCONFIRMED.into())
            }
            Err(why) => Outcome::Failed(why),
        }
    }

    pub fn up(&mut self) -> Outcome {
        self.observing(ActionOrigin::Unknown, false, |owner| owner.up_inner())
    }

    fn up_inner(&mut self) -> Outcome {
        let Ok(current) = self.read() else {
            return Outcome::Failed(UNREAD.into());
        };
        let most = self.product_ceiling;
        if current >= most {
            return Outcome::Already(
                "My speaker is already as loud as it is allowed to go.".into(),
            );
        }
        let next = most.min(current.saturating_add(STEP));
        let went = |done: &Outcome| matches!(done, Outcome::Done(_));
        let done = self.asked_for(next, went, |owner| {
            owner.change(current, next, |now| {
                format!("My volume is now {now} out of {most}; it was {current}.")
            })
        });
        if went(&done) {
            self.before_mute = None;
        }
        done
    }

    pub fn down(&mut self) -> Outcome {
        self.observing(ActionOrigin::Unknown, false, |owner| owner.down_inner())
    }

    fn down_inner(&mut self) -> Outcome {
        let Ok(current) = self.read() else {
            return Outcome::Failed(UNREAD.into());
        };
        if current == 0 {
            return Outcome::Already("My speaker is muted.".into());
        }
        let most = self.product_ceiling;
        let floor = FLOOR.min(self.ceiling());
        if current <= floor {
            return Outcome::Already(
                "My speaker is already as quiet as it goes without being muted.".into(),
            );
        }
        let next = floor.max(current.saturating_sub(STEP));
        self.change(current, next, |now| {
            format!("My volume is now {now} out of {most}; it was {current}.")
        })
    }

    pub fn mute(&mut self) -> Outcome {
        self.observing(ActionOrigin::Unknown, false, |owner| owner.mute_inner())
    }

    fn mute_inner(&mut self) -> Outcome {
        let Ok(current) = self.read() else {
            return Outcome::Failed(UNREAD.into());
        };
        if current == 0 {
            self.muted();
            return Outcome::Already("My speaker is already muted.".into());
        }
        let outcome = self.change(current, 0, |_| "My speaker is muted.".into());
        if matches!(outcome, Outcome::Done(_)) {
            self.before_mute = Some(if self.limit.is_some() {
                current.min(self.ceiling())
            } else {
                current
            });
            self.muted();
        }
        outcome
    }

    pub fn unmute(&mut self) -> Outcome {
        self.observing(ActionOrigin::Unknown, false, |owner| owner.unmute_inner())
    }

    fn unmute_inner(&mut self) -> Outcome {
        let Ok(current) = self.read() else {
            return Outcome::Failed(UNREAD.into());
        };
        let (ceiling, most) = (self.ceiling(), self.product_ceiling);
        if current > 0 {
            if self.limit.is_some() && current > ceiling {
                // Only the limit enforced: the person's own level is what the
                // limit lowered, never the mixer's risen one (Reviewer-three's
                // P2 1 on #9055).
                return self.change(current, ceiling, |now| {
                    format!("My volume is now {now} out of {most}; it was {current}.")
                });
            }
            self.not_muted();
            return Outcome::Already(format!(
                "My speaker is not muted; its volume is {current} out of {most}."
            ));
        }
        // Where it was, or the middle when that is not known: this process
        // may have started after the mute.
        let back = self.before_mute.unwrap_or(ceiling / 2).clamp(1, ceiling);
        // Muted at a ceiling's own level, and not at one they asked for, it goes back to the ceiling that stands now, never over
        // the person's level by day (Reviewer-three's rounded unmutes on #9055).
        let back = match self.lowered {
            Some((day, _))
                if self.limit.is_some() && self.before_mute.is_some() && !self.chosen =>
            {
                ceiling.min(day)
            }
            _ => back,
        };
        let outcome = self.change(0, back, |now| {
            format!("My speaker is back, at {now} out of {most}.")
        });
        if matches!(outcome, Outcome::Done(_)) {
            self.before_mute = None;
        }
        outcome
    }
}

/// The volume as the Autonomous app's slider has it (V1's `volume.*`):
/// `volume` is 0 to 100 of the product's range, the same by night, `raw` the
/// control's points and `max_volume` the product's ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Level {
    pub volume: u8,
    pub raw: u8,
    pub max_volume: u8,
}

impl<M: Mixer> Volume<M> {
    fn level_at(&self, raw: u8) -> Level {
        let ceiling = self.product_ceiling;
        let share = (u16::from(raw) * 100 + u16::from(ceiling) / 2) / u16::from(ceiling);
        Level {
            volume: share.min(100) as u8,
            raw,
            max_volume: ceiling,
        }
    }

    /// The volume now, for the app's page (#1396).
    pub fn level(&mut self) -> Result<Level, String> {
        self.read()
            .map(|raw| self.level_at(raw))
            .map_err(|_| UNREAD.to_owned())
    }

    /// Set the volume to `volume` of 100 of the product's range, as the app's
    /// slider asks (#1396), read back: within a point of the level asked,
    /// or not done.
    pub fn to_share(&mut self, volume: u8) -> Result<Level, String> {
        self.observing(ActionOrigin::Unknown, true, |owner| {
            owner.set_share_inner(volume)
        })
    }

    fn set_share_inner(&mut self, volume: u8) -> Result<Level, String> {
        let most = u16::from(self.product_ceiling);
        let raw = ((u16::from(volume.min(100)) * most + 50) / 100) as u8;
        self.asked_for(raw, Result::is_ok, |owner| owner.set_raw_inner(raw))
    }

    fn set_raw_inner(&mut self, raw: u8) -> Result<Level, String> {
        let before = self.heard_raw.filter(|raw| *raw > 0);
        let now = self.write(raw)?;
        self.settle(before.unwrap_or(0), now);
        self.chosen |= now > 0;
        if now > 0 {
            self.before_mute = None;
        } else if before.is_some() {
            // The slider at nothing is a mute: it goes back to where it was.
            self.before_mute = before.map(|raw| raw.min(self.ceiling()));
        }
        if now == 0 {
            self.muted();
        }
        Ok(self.level_at(now))
    }
}

/// The control through `amixer`, the tool ALSA ships. Each call is one
/// short process, ended if it has not finished in [`AMIXER_WAIT`].
pub struct Amixer {
    pub card: String,
    pub control: String,
}

pub const AMIXER_WAIT: Duration = Duration::from_millis(800);
/// Opt-in evidence only: never borrow the command's 800 ms I/O budget.
pub const DIAGNOSTIC_WAIT: Duration = Duration::from_millis(20);

impl Amixer {
    fn run(&self, arguments: &[&str]) -> io::Result<String> {
        self.run_with_budget(arguments, AMIXER_WAIT, Duration::from_millis(5))
    }

    fn run_with_budget(
        &self,
        arguments: &[&str],
        budget: Duration,
        poll: Duration,
    ) -> io::Result<String> {
        let mut command = Command::new("amixer");
        command.args(["-c", &self.card]).args(arguments);
        run_mixer(command, budget, poll)
    }
}

fn run_mixer(mut command: Command, budget: Duration, poll: Duration) -> io::Result<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let output = child.wait_with_output()?;
            if !status.success() {
                return Err(io::Error::other("amixer refused"));
            }
            return String::from_utf8(output.stdout)
                .map_err(|_| io::Error::other("amixer said something unreadable"));
        }
        if started.elapsed() >= budget {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "amixer did not finish",
            ));
        }
        std::thread::sleep(poll);
    }
}

/// The first `[NN%]` in what `amixer` printed.
pub fn percent(printed: &str) -> Option<u8> {
    printed.split('[').skip(1).find_map(|rest| {
        let (number, _) = rest.split_once("%]")?;
        number.parse::<u8>().ok().filter(|level| *level <= 100)
    })
}

impl Mixer for Amixer {
    fn diagnostic_get(&mut self) -> io::Result<u8> {
        percent(&self.run_with_budget(
            &["sget", &self.control],
            DIAGNOSTIC_WAIT,
            Duration::from_millis(1),
        )?)
        .ok_or_else(|| io::Error::other("amixer printed no level"))
    }

    fn get(&mut self) -> io::Result<u8> {
        percent(&self.run(&["sget", &self.control])?)
            .ok_or_else(|| io::Error::other("amixer printed no level"))
    }
    fn set(&mut self, level: u8) -> io::Result<()> {
        self.run(&["-q", "sset", &self.control, &format!("{}%", level.min(100))])
            .map(drop)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A control that holds what it is given, or misbehaves as told.
    #[derive(Default)]
    pub(crate) struct Fake {
        pub level: u8,
        pub unreadable: bool,
        pub unwritable: bool,
        /// Takes a write and keeps its old level.
        pub stuck: bool,
        pub writes: Vec<u8>,
    }
    impl Mixer for Fake {
        fn diagnostic_get(&mut self) -> io::Result<u8> {
            self.get()
        }

        fn get(&mut self) -> io::Result<u8> {
            if self.unreadable {
                return Err(io::Error::other("unreadable"));
            }
            Ok(self.level)
        }
        fn set(&mut self, level: u8) -> io::Result<()> {
            if self.unwritable {
                return Err(io::Error::other("unwritable"));
            }
            self.writes.push(level);
            if !self.stuck {
                self.level = level;
            }
            Ok(())
        }
    }
    /// Every level it is told, shared with the test.
    #[derive(Clone, Default)]
    struct Told(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl crate::kept_volume::Keep for Told {
        fn keep(&mut self, level: u8) {
            self.0.lock().unwrap().push(level);
        }
        fn mute(&mut self, _: Option<u8>) {}
    }

    #[test]
    fn a_persons_change_is_kept_and_a_mute_or_a_limit_never_is() {
        let told = Told::default();
        let mut volume = at(50, 100).keeping(Box::new(told.clone()));
        let kept = || told.0.lock().unwrap().clone();
        said(volume.up());
        said(volume.down());
        assert_eq!(volume.to_share(30).unwrap().raw, 30);
        assert_eq!(kept(), [50 + STEP, 50, 30]);
        said(volume.mute());
        assert_eq!(volume.to_share(0).unwrap().raw, 0);
        assert_eq!(kept(), [50 + STEP, 50, 30], "a mute is never kept");
        said(volume.unmute());
        assert_eq!(kept(), [50 + STEP, 50, 30, 30]);
        volume.set_limit(Some(20)).unwrap();
        volume.set_limit(None).unwrap();
        assert_eq!(
            kept(),
            [50 + STEP, 50, 30, 30],
            "a limit is not the person's"
        );
        // Nothing changed: nothing kept.
        let mut quiet = at(100, 100).keeping(Box::new(told.clone()));
        assert!(matches!(quiet.up(), Outcome::Already(_)));
        assert_eq!(kept().len(), 4);
    }

    /// The ceiling's time is over, also where somebody went over it.
    fn over<M: Mixer>(volume: &mut Volume<M>) {
        volume.set_waived(false);
        volume.set_limit(None).unwrap();
        assert!(!volume.chosen);
    }

    /// A person's change while a night cap stands is what they asked at once, over it too, and for that time: neither the
    /// cap's own level nor the night's is ever kept as theirs (#9048; the PM on #13006, 27 Dec).
    #[test]
    fn a_change_under_a_cap_is_what_the_person_asked_and_the_day_is_as_it_was() {
        let told = Told::default();
        let kept = || told.0.lock().unwrap().clone();
        // "Louder" from under the cap: over it, and by day it is as it was.
        let mut volume = at(30, 100).keeping(Box::new(told.clone()));
        volume.set_limit(Some(35)).unwrap();
        said(volume.up());
        assert_eq!(volume.level().unwrap().raw, 30 + STEP);
        assert_eq!(kept(), [0; 0], "the night's is never kept as theirs");
        over(&mut volume);
        assert_eq!(volume.level().unwrap().raw, 30);
        // The app's slider at the top.
        let mut volume = at(60, 100).keeping(Box::new(told.clone()));
        volume.set_limit(Some(35)).unwrap();
        assert_eq!(volume.to_share(100).unwrap().raw, 100);
        over(&mut volume);
        assert_eq!(volume.level().unwrap().raw, 60);
        // An unmute back to the cap keeps nothing; the level from before the
        // mute comes back at the lift.
        let mut volume = at(60, 100).keeping(Box::new(told.clone()));
        said(volume.mute());
        let before = kept().len();
        volume.set_limit(Some(35)).unwrap();
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 35);
        assert_eq!(kept().len(), before, "the cap's level is not the person's");
        volume.set_limit(None).unwrap();
        assert_eq!(volume.level().unwrap().raw, 60);
        // "Quieter" is for that time too.
        let mut volume = at(60, 100).keeping(Box::new(told.clone()));
        volume.set_limit(Some(35)).unwrap();
        said(volume.down());
        assert_eq!(volume.level().unwrap().raw, 35 - STEP);
        volume.set_limit(None).unwrap();
        assert_eq!(volume.level().unwrap().raw, 60);
    }

    /// The Reviewer-lead's P2 on #9055, by the first builder's (a) of 30 Nov
    /// 11:35: a lamp muted in the night, before 21:00 or after, stays muted
    /// at the lift, and its unmute by day gives back the person's level.
    #[test]
    fn a_lamp_muted_under_the_cap_unmutes_by_day_at_its_own_level() {
        for muted_first in [false, true] {
            let told = Told::default();
            let mut volume = at(60, 100).keeping(Box::new(told.clone()));
            if muted_first {
                said(volume.mute());
                volume.set_limit(Some(35)).unwrap();
            } else {
                volume.set_limit(Some(35)).unwrap();
                said(volume.mute());
            }
            assert_eq!(volume.set_limit(None).unwrap().raw, 0, "a mute stays");
            said(volume.unmute());
            assert_eq!(
                volume.level().unwrap().raw,
                60,
                "muted first: {muted_first}"
            );
            assert_eq!(
                told.0.lock().unwrap().last(),
                Some(&60),
                "muted first: {muted_first}"
            );
        }
    }

    /// Reviewer-three's three P2s on #9055.
    #[test]
    fn the_caps_boundaries_keep_the_persons_own_level() {
        // 1. An unmute that only enforces the cap never takes a mixer risen
        //    outside Actions as the person's.
        let told = Told::default();
        let mut volume = at(70, 100).keeping(Box::new(told.clone()));
        volume.set_limit(Some(35)).unwrap();
        volume.mixer.level = 90;
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 35);
        assert!(
            !told.0.lock().unwrap().contains(&90),
            "{:?}",
            told.0.lock().unwrap()
        );
        volume.set_limit(None).unwrap();
        assert_eq!(volume.level().unwrap().raw, 70);
        // 2. A cap tightened and loosened while muted: the unmute after the
        //    lift is still the person's 60.
        let mut volume = at(60, 100);
        said(volume.mute());
        for limit in [Some(35), Some(20), Some(35), None] {
            volume.set_limit(limit).unwrap();
        }
        assert_eq!(volume.level().unwrap().raw, 0, "a mute stays");
        assert_eq!(
            said(volume.unmute()),
            "My speaker is back, at 60 out of 100."
        );
        // 3. A control that reads a point under what it was given.
        let told = Told::default();
        let mut volume =
            Volume::new(Rounding { level: 60, by: -1 }, 100).keeping(Box::new(told.clone()));
        volume.set_limit(Some(35)).unwrap();
        assert_eq!(volume.to_share(100).unwrap().raw, 99);
        assert_eq!(told.0.lock().unwrap().last(), None);
        over(&mut volume);
        assert!(volume.level().unwrap().raw.abs_diff(60) <= 1);
        // 4. Muted at the cap's own level, read back a point under, and
        //    unmuted under the cap: the lift still gives back the person's
        //    60, and 34 is never kept as theirs.
        let told = Told::default();
        let mut volume = Volume::new(
            ReadsUnder {
                level: 60,
                at: &[35],
            },
            100,
        )
        .keeping(Box::new(told.clone()));
        volume.set_limit(Some(35)).unwrap();
        said(volume.mute());
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 34);
        volume.set_limit(None).unwrap();
        assert_eq!(volume.level().unwrap().raw, 60);
        assert!(!told.0.lock().unwrap().contains(&34));
        // 5. A level the person chose under the cap stands through a mute
        //    and an unmute, and the lift gives back their 60.
        let mut volume = Volume::new(
            ReadsUnder {
                level: 60,
                at: &[35],
            },
            100,
        );
        volume.set_limit(Some(35)).unwrap();
        let chosen = volume.to_share(20).unwrap().raw;
        assert!(chosen < 34, "{chosen}");
        said(volume.mute());
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, chosen);
        volume.set_limit(None).unwrap();
        assert_eq!(volume.level().unwrap().raw, 60);
        // 6. A tighter cap ending while muted, another still on: the unmute
        //    is never louder than the person's 30.
        let mut volume = at(30, 100);
        volume.set_limit(Some(35)).unwrap();
        volume.set_limit(Some(20)).unwrap();
        said(volume.mute());
        volume.set_limit(Some(35)).unwrap();
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 30);
        volume.set_limit(None).unwrap();
        assert_eq!(volume.level().unwrap().raw, 30);
        // 7. A cap eased past the person's level while muted, read a point
        //    under before: the unmute gives back their 60, not the new cap.
        let mut volume = Volume::new(
            ReadsUnder {
                level: 60,
                at: &[35],
            },
            100,
        );
        volume.set_limit(Some(35)).unwrap();
        said(volume.mute());
        volume.set_limit(Some(80)).unwrap();
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 60);
        // 8. Muted under a cap read a point under, the cap tightened while
        //    muted, read a point under too: the unmute plays the tighter
        //    cap, keeps nothing, and the lift gives back the person's 60.
        let told = Told::default();
        let mut volume = Volume::new(
            ReadsUnder {
                level: 60,
                at: &[35, 20],
            },
            100,
        )
        .keeping(Box::new(told.clone()));
        volume.set_limit(Some(35)).unwrap();
        said(volume.mute());
        volume.set_limit(Some(20)).unwrap();
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 19);
        assert!(
            told.0.lock().unwrap().is_empty(),
            "{:?}",
            told.0.lock().unwrap()
        );
        volume.set_limit(None).unwrap();
        assert_eq!(volume.level().unwrap().raw, 60);
    }

    /// Reads these levels back a point under, every other write exact.
    struct ReadsUnder {
        level: u8,
        at: &'static [u8],
    }
    impl Mixer for ReadsUnder {
        fn get(&mut self) -> io::Result<u8> {
            Ok(self.level)
        }
        fn set(&mut self, level: u8) -> io::Result<()> {
            self.level = if self.at.contains(&level) {
                level - 1
            } else {
                level
            };
            Ok(())
        }
    }

    /// Rounds each write a point the way it is told, as a real control may.
    struct Rounding {
        level: u8,
        by: i8,
    }
    impl Mixer for Rounding {
        fn get(&mut self) -> io::Result<u8> {
            Ok(self.level)
        }
        fn set(&mut self, level: u8) -> io::Result<()> {
            self.level = (i16::from(level) + i16::from(self.by)).clamp(0, 100) as u8;
            Ok(())
        }
    }

    #[test]
    fn a_restore_rounded_to_silence_or_past_the_ceiling_is_not_set_back() {
        let mut down = Volume::new(Rounding { level: 100, by: -1 }, 100);
        assert!(down.restore(1).is_err(), "rounded to silence");
        assert_eq!(down.observed(), None);
        let mut up = Volume::new(Rounding { level: 100, by: 1 }, 40);
        assert!(up.restore(90).is_err(), "rounded past the ceiling");
        // A point's rounding inside the bounds is still a level set back.
        let mut inside = Volume::new(Rounding { level: 100, by: -1 }, 100);
        assert_eq!(inside.restore(56), Ok(55));
        let mut top = Volume::new(Rounding { level: 100, by: -1 }, 40);
        assert_eq!(top.restore(90), Ok(39));
    }

    #[test]
    fn a_kept_level_is_set_back_within_the_ceiling_and_never_silent() {
        let mut volume = at(100, 100);
        assert_eq!(volume.restore(56), Ok(56));
        assert_eq!(volume.mixer.level, 56);
        let mut lower = at(100, 40);
        assert_eq!(lower.restore(90), Ok(40));
        assert_eq!(lower.restore(0), Ok(1));
        let mut broken = Volume::new(
            Fake {
                level: 100,
                unwritable: true,
                ..Fake::default()
            },
            100,
        );
        assert!(broken.restore(56).is_err());
    }

    fn at(level: u8, ceiling: u8) -> Volume<Fake> {
        Volume::new(
            Fake {
                level,
                ..Fake::default()
            },
            ceiling,
        )
    }
    fn said(outcome: Outcome) -> String {
        match outcome {
            Outcome::Done(said) | Outcome::Already(said) => said,
            Outcome::Failed(said) => panic!("expected it done, was told: {said}"),
        }
    }
    /// Said, and nothing changed: an `Already`, never answered short (#1520).
    fn already(outcome: Outcome) -> String {
        match outcome {
            Outcome::Already(said) => said,
            other => panic!("expected it already so, was told: {other:?}"),
        }
    }

    /// #1396: the app's slider reads and sets the volume as a share of the
    /// allowed range, never past the ceiling, and a set is read back.
    #[test]
    fn the_apps_slider_is_a_share_of_the_ceiling_read_back() {
        let mut volume = at(60, 80);
        assert_eq!(
            volume.level(),
            Ok(Level {
                volume: 75,
                raw: 60,
                max_volume: 80
            })
        );
        assert_eq!(
            volume.to_share(50),
            Ok(Level {
                volume: 50,
                raw: 40,
                max_volume: 80
            })
        );
        assert_eq!(volume.to_share(100).unwrap().raw, 80);
        assert_eq!(
            volume.to_share(0).unwrap(),
            Level {
                volume: 0,
                raw: 0,
                max_volume: 80
            }
        );
        let mut stuck = Volume::new(
            Fake {
                level: 30,
                stuck: true,
                ..Fake::default()
            },
            100,
        );
        assert_eq!(stuck.to_share(90), Err(UNCONFIRMED.to_owned()));
        let mut unreadable = Volume::new(
            Fake {
                unreadable: true,
                ..Fake::default()
            },
            100,
        );
        assert_eq!(unreadable.level(), Err(UNREAD.to_owned()));
    }

    #[test]
    fn a_limit_lowers_the_mixer_and_keeps_the_product_ceiling() {
        let mut volume = at(70, 80);
        assert_eq!(
            volume.set_limit(Some(40)),
            Ok(Level {
                volume: 50,
                raw: 40,
                max_volume: 80,
            })
        );
        assert_eq!(volume.mixer.writes, [40]);
        // Reapplying it, or relaxing it, never raises the speaker.
        assert_eq!(volume.set_limit(Some(40)).unwrap().raw, 40);
        assert_eq!(
            volume.set_limit(Some(90)),
            Ok(Level {
                volume: 50,
                raw: 40,
                max_volume: 80,
            })
        );
        assert_eq!(volume.mixer.writes, [40]);
        // Only the release gives back what the limit lowered (#5753).
        assert_eq!(
            volume.set_limit(None),
            Ok(Level {
                volume: 88,
                raw: 70,
                max_volume: 80,
            })
        );
        assert_eq!(volume.mixer.writes, [40, 70]);
        assert_eq!(
            said(volume.up()),
            "My volume is now 80 out of 80; it was 70."
        );
    }

    #[test]
    fn entering_or_releasing_a_limit_never_raises_or_unmutes_the_speaker() {
        for current in [0, 1, 10, 30, 40] {
            let mut volume = at(current, 80);
            assert_eq!(volume.set_limit(Some(40)).unwrap().raw, current);
            assert_eq!(volume.set_limit(None).unwrap().raw, current);
            assert!(volume.mixer.writes.is_empty(), "was at {current}");
        }
    }

    /// The night cap's lift at 06:00 (#5753): the level the cap lowered at
    /// 21:00 comes back, whatever the person asked for in the night.
    #[test]
    fn the_lift_gives_back_the_level_from_before_the_cap_and_never_unmutes() {
        let mut volume = at(50, 100);
        assert_eq!(volume.set_limit(Some(35)).unwrap().raw, 35);
        assert_eq!(volume.set_limit(None).unwrap().raw, 50);
        assert_eq!(volume.mixer.writes, [35, 50]);

        let mut volume = at(50, 100);
        volume.set_limit(Some(35)).unwrap();
        assert_eq!(volume.to_share(20).unwrap().raw, 20);
        assert_eq!(volume.set_limit(None).unwrap().raw, 50);
        assert_eq!(volume.mixer.writes, [35, 20, 50]);

        let mut volume = at(30, 100);
        volume.set_limit(Some(35)).unwrap();
        assert_eq!(volume.set_limit(None).unwrap().raw, 30);
        assert!(volume.mixer.writes.is_empty());

        let mut volume = at(50, 100);
        volume.set_limit(Some(35)).unwrap();
        said(volume.mute());
        assert_eq!(volume.set_limit(None).unwrap().raw, 0);
        assert_eq!(volume.mixer.writes, [35, 0]);
    }

    /// Somebody who can't understand it at ten says "louder", again and again if they like. What they do then is the
    /// night's: as it ends the day's level is back, and it is never quieter by day for their having asked for more.
    #[test]
    fn louder_at_night_is_louder_and_the_day_is_as_it_was() {
        let night = |day: u8| {
            let told = Told::default();
            let mut volume = at(day, 100).keeping(Box::new(told.clone()));
            volume.set_limit(Some(35)).unwrap();
            (volume, told)
        };
        let (mut volume, told) = night(80);
        assert_eq!(volume.level().unwrap().volume, 35);
        assert_eq!(
            said(volume.up()),
            "My volume is now 55 out of 100; it was 35."
        );
        assert_eq!(volume.take_went_over(), Some(55));
        assert_eq!(volume.measured(), Some((35, 55)));
        // Its owner keeps it, and says so before it sets the limits there are.
        volume.set_waived(true);
        assert_eq!(volume.set_limit(None).unwrap().raw, 55);
        // Quieter again and a mute are the night's too.
        said(volume.down());
        said(volume.mute());
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 35);
        assert_eq!(volume.take_went_over(), None);
        assert_eq!(
            told.0.lock().unwrap().last(),
            None,
            "the day's is kept already"
        );
        volume.set_waived(false);
        assert_eq!(volume.set_limit(None).unwrap().raw, 80);

        // Muted as the night ends, it stays so, and the unmute is the day's.
        let (mut volume, _) = night(80);
        said(volume.up());
        said(volume.mute());
        volume.set_waived(false);
        assert_eq!(volume.set_limit(None).unwrap().raw, 0);
        said(volume.unmute());
        assert_eq!(volume.level().unwrap().raw, 80);

        // Louder than the day was: that is the night's as well.
        let (mut volume, _) = night(50);
        assert_eq!(volume.to_share(90).unwrap().raw, 90);
        over(&mut volume);
        assert_eq!(volume.level().unwrap().raw, 50);
    }

    /// Reviewer 6's five evenings (#13006, 27 Dec): by day it is 80, or 30, and the night allows 35.
    #[test]
    fn whatever_is_said_at_night_the_day_is_back_at_six() {
        for day in [80, 30, 10] {
            for said_at_night in [
                "", "u", "ud", "d", "du", "duu", "m", "dm", "um", "mu", "dmu", "Mu",
            ] {
                let mut volume = at(day, 100);
                volume.set_limit(Some(35)).unwrap();
                for word in said_at_night.chars() {
                    let _ = match word {
                        'u' => volume.up(),
                        'd' => volume.down(),
                        'm' if volume.level().unwrap().raw == 0 => volume.unmute(),
                        'm' => volume.mute(),
                        _ => {
                            volume.to_share(0).unwrap();
                            volume.unmute()
                        }
                    };
                    let waived = volume.waived;
                    volume.set_waived(waived);
                }
                over(&mut volume);
                if volume.level().unwrap().raw == 0 {
                    said(volume.unmute());
                }
                let by_day = volume.level().unwrap().raw;
                assert_eq!(by_day, day, "{day}, {said_at_night:?}");
            }
        }
    }

    #[test]
    fn invalid_limits_leave_the_existing_restriction_and_hardware_alone() {
        let mut volume = at(70, 80);
        volume.set_limit(Some(40)).unwrap();
        volume.mixer.unreadable = true;
        for limit in [0, 101, 255] {
            assert_eq!(
                volume.set_limit(Some(limit)),
                Err("volume limit must be a whole number from 1 to 100".into())
            );
        }
        volume.mixer.unreadable = false;
        assert_eq!(volume.limit, Some(40));
        assert_eq!(volume.mixer.writes, [40]);
    }

    #[test]
    fn releasing_a_limit_gives_back_the_day_and_never_undoes_a_mute() {
        let mut volume = at(80, 100);
        volume.set_limit(Some(40)).unwrap();
        said(volume.down());
        assert_eq!(volume.set_limit(None).unwrap().raw, 80);
        assert_eq!(volume.mixer.writes, [40, 20, 80]);
        // The app's choice is for that time too.
        volume.set_limit(Some(40)).unwrap();
        assert_eq!(volume.to_share(10).unwrap().raw, 10);
        assert_eq!(volume.set_limit(None).unwrap().raw, 80);
        assert_eq!(volume.mixer.writes, [40, 20, 80, 40, 10, 80]);
        volume.set_limit(Some(40)).unwrap();
        said(volume.mute());
        assert_eq!(volume.set_limit(None).unwrap().raw, 0);
        assert_eq!(volume.mixer.writes, [40, 20, 80, 40, 10, 80, 40, 0]);
        assert_eq!(
            said(volume.unmute()),
            "My speaker is back, at 80 out of 100."
        );
    }

    /// #1732's rule, changed by the first builder's (a) of 30 Nov 11:35 on
    /// #9055: the release never unmutes, and the person's unmute after it
    /// gives back their own pre-mute level, not the limit's (it was 40).
    #[test]
    fn releasing_a_limit_never_unmutes_and_the_unmute_gives_back_the_persons_level() {
        let mut volume = at(70, 100);
        said(volume.mute());
        assert_eq!(volume.set_limit(Some(40)).unwrap().raw, 0);
        assert_eq!(volume.set_limit(Some(60)).unwrap().raw, 0);
        assert_eq!(volume.set_limit(None).unwrap().raw, 0);
        assert_eq!(volume.mixer.writes, [0]);
        assert_eq!(
            said(volume.unmute()),
            "My speaker is back, at 70 out of 100."
        );

        // A mixer that has risen outside the owner is never remembered: the
        // unmute after the release gives back the person's 70, not its 90.
        volume.set_limit(Some(30)).unwrap();
        volume.mixer.level = 90;
        said(volume.mute());
        volume.set_limit(None).unwrap();
        assert_eq!(
            said(volume.unmute()),
            "My speaker is back, at 70 out of 100."
        );
    }

    #[test]
    fn a_mixer_above_the_limit_again_is_back_under_it_with_any_ask_but_one_for_more() {
        for action in ["up", "down", "unmute", "mute", "app"] {
            let mut volume = at(80, 100);
            volume.set_limit(Some(40)).unwrap();
            volume.mixer.writes.clear();
            volume.mixer.level = 95;
            let expected = match action {
                "mute" => 0,
                "up" | "app" => 100,
                _ => 40,
            };
            match action {
                "up" => assert!(matches!(volume.up(), Outcome::Done(_))),
                "down" => assert!(matches!(volume.down(), Outcome::Done(_))),
                "unmute" => assert!(matches!(volume.unmute(), Outcome::Done(_))),
                "mute" => assert!(matches!(volume.mute(), Outcome::Done(_))),
                _ => assert_eq!(volume.to_share(100).unwrap().raw, expected),
            }
            assert_eq!(volume.mixer.level, expected, "{action}");
            assert_eq!(volume.mixer.writes, [expected], "{action}");
        }
    }

    #[test]
    fn the_volume_is_told_in_the_same_range_under_a_limit_even_below_the_floor() {
        let mut volume = at(70, 80);
        volume.set_limit(Some(40)).unwrap();
        assert_eq!(
            volume.to_share(25).unwrap(),
            Level {
                volume: 25,
                raw: 20,
                max_volume: 80,
            }
        );
        said(volume.mute());
        assert_eq!(
            said(volume.unmute()),
            "My speaker is back, at 20 out of 80."
        );
        volume.set_limit(Some(3)).unwrap();
        assert_eq!(
            already(volume.down()),
            "My speaker is already as quiet as it goes without being muted."
        );
        assert_eq!(volume.to_share(0).unwrap().raw, 0);
        assert_eq!(said(volume.unmute()), "My speaker is back, at 3 out of 80.");
        assert_eq!(volume.to_share(100).unwrap().raw, 80);
    }

    #[test]
    fn a_failed_limit_still_restricts_later_calls_and_can_be_retried() {
        for failure in ["read", "write", "stuck"] {
            let mut volume = at(80, 100);
            volume.mixer.unreadable = failure == "read";
            volume.mixer.unwritable = failure == "write";
            volume.mixer.stuck = failure == "stuck";
            let expected = match failure {
                "read" => UNREAD,
                "write" => UNCHANGED,
                _ => UNCONFIRMED,
            };
            assert_eq!(
                volume.set_limit(Some(40)),
                Err(expected.into()),
                "{failure}"
            );
            volume.mixer.unreadable = false;
            volume.mixer.unwritable = false;
            volume.mixer.stuck = false;
            assert_eq!(volume.limit, Some(40), "{failure}");
            assert_eq!(volume.mixer.level, 80, "{failure}");
            assert!(matches!(volume.unmute(), Outcome::Done(_)), "{failure}");
            assert_eq!(volume.mixer.level, 40, "{failure}");
            volume.mixer.level = 80;
            assert_eq!(volume.set_limit(Some(40)).unwrap().raw, 40);
        }
    }

    #[test]
    fn a_limit_whose_readback_fails_is_kept_without_claiming_it_was_applied() {
        struct ReadbackFailure {
            level: u8,
            written: bool,
        }
        impl Mixer for ReadbackFailure {
            fn get(&mut self) -> io::Result<u8> {
                if self.written {
                    Err(io::Error::other("readback failed"))
                } else {
                    Ok(self.level)
                }
            }
            fn set(&mut self, level: u8) -> io::Result<()> {
                self.level = level;
                self.written = true;
                Ok(())
            }
        }
        let mut volume = Volume::new(
            ReadbackFailure {
                level: 80,
                written: false,
            },
            100,
        );
        assert_eq!(volume.set_limit(Some(40)), Err(UNCONFIRMED.into()));
        volume.mixer.written = false;
        assert_eq!(volume.level().unwrap().raw, 40);
        // Asked for more, and nobody can say whether it is: the limit still stands, and is tried again.
        assert_eq!(volume.to_share(100), Err(UNCONFIRMED.into()));
        assert_eq!((volume.limit, volume.waived), (Some(40), false));
        volume.mixer.written = false;
        assert_eq!(volume.take_went_over(), None);
    }

    #[test]
    fn a_control_rounding_above_the_limit_or_above_silence_is_not_confirmed() {
        struct RoundingUp(u8);
        impl Mixer for RoundingUp {
            fn get(&mut self) -> io::Result<u8> {
                Ok(self.0)
            }
            fn set(&mut self, level: u8) -> io::Result<()> {
                self.0 = level + 1;
                Ok(())
            }
        }
        let mut volume = Volume::new(RoundingUp(80), 100);
        assert_eq!(volume.set_limit(Some(40)), Err(UNCONFIRMED.into()));
        assert!(matches!(volume.unmute(), Outcome::Failed(_)));
        volume.mixer.0 = 80;
        assert!(matches!(volume.down(), Outcome::Failed(_)));
        assert_eq!(volume.to_share(40), Err(UNCONFIRMED.into()));
        assert_eq!(volume.limit, Some(40));
        assert!(matches!(volume.mute(), Outcome::Failed(_)));
        assert_eq!(volume.to_share(0), Err(UNCONFIRMED.into()));
    }

    #[test]
    fn louder_is_one_step_and_stops_at_the_ceiling() {
        let mut volume = at(50, 100);
        assert_eq!(
            said(volume.up()),
            "My volume is now 70 out of 100; it was 50."
        );
        let mut volume = at(75, 80);
        assert_eq!(
            said(volume.up()),
            "My volume is now 80 out of 80; it was 75."
        );
        // At the ceiling nothing is written.
        assert_eq!(
            already(volume.up()),
            "My speaker is already as loud as it is allowed to go."
        );
        assert_eq!(volume.mixer.writes, [80]);
    }

    /// One "quieter" is undone by one "louder", which V1's halving was not.
    #[test]
    fn one_louder_undoes_one_quieter() {
        let mut volume = at(75, 100);
        volume.down();
        assert_eq!(volume.mixer.level, 55);
        volume.up();
        assert_eq!(volume.mixer.level, 75);
    }

    #[test]
    fn quieter_is_one_step_and_stops_where_it_can_still_be_heard() {
        let mut volume = at(60, 100);
        for (now, was) in [(40, 60), (20, 40), (10, 20)] {
            assert_eq!(
                said(volume.down()),
                format!("My volume is now {now} out of 100; it was {was}.")
            );
        }
        assert_eq!(
            already(volume.down()),
            "My speaker is already as quiet as it goes without being muted."
        );
        assert_eq!(volume.mixer.writes, [40, 20, 10]);
        // Muted is said as muted, and nothing is written.
        let mut volume = at(0, 100);
        assert_eq!(said(volume.down()), "My speaker is muted.");
        assert!(volume.mixer.writes.is_empty());
    }

    #[test]
    fn mute_remembers_where_the_volume_was_and_unmute_puts_it_back() {
        let mut volume = at(70, 100);
        assert_eq!(said(volume.mute()), "My speaker is muted.");
        assert_eq!(volume.mixer.level, 0);
        assert_eq!(already(volume.mute()), "My speaker is already muted.");
        // Quieter while muted changes nothing either (the reviewer on #1520).
        assert_eq!(already(volume.down()), "My speaker is muted.");
        assert_eq!(volume.mixer.level, 0);
        assert_eq!(
            said(volume.unmute()),
            "My speaker is back, at 70 out of 100."
        );
        assert_eq!(
            already(volume.unmute()),
            "My speaker is not muted; its volume is 70 out of 100."
        );
        // A process that started after the mute has nothing remembered: the
        // middle of the allowed range.
        let mut volume = at(0, 80);
        assert_eq!(
            said(volume.unmute()),
            "My speaker is back, at 40 out of 80."
        );
    }

    /// What goes back is what was established, never a success phrase for a
    /// failure: an unreadable control, an unwritable one, and one that takes
    /// the write and does not move.
    #[test]
    fn a_failure_is_said_as_a_failure() {
        let failed = |outcome: Outcome| match outcome {
            Outcome::Failed(said) => said,
            Outcome::Done(said) | Outcome::Already(said) => {
                panic!("expected a failure, was told: {said}")
            }
        };
        let mut unreadable = at(50, 100);
        unreadable.mixer.unreadable = true;
        for outcome in [
            unreadable.up(),
            unreadable.down(),
            unreadable.mute(),
            unreadable.unmute(),
        ] {
            assert_eq!(failed(outcome), UNREAD);
        }
        assert!(unreadable.mixer.writes.is_empty());
        let mut unwritable = at(50, 100);
        unwritable.mixer.unwritable = true;
        assert_eq!(
            failed(unwritable.up()),
            "I could not change my speaker's volume."
        );
        let mut stuck = at(50, 100);
        stuck.mixer.stuck = true;
        assert_eq!(failed(stuck.up()), UNCONFIRMED);
        assert_eq!(failed(stuck.down()), UNCONFIRMED);
        assert_eq!(failed(stuck.mute()), UNCONFIRMED);
        // Nothing is remembered of a mute that did not happen.
        assert_eq!(stuck.before_mute, None);
    }

    #[test]
    fn a_control_that_rounds_by_a_point_is_taken_as_set_and_the_level_read_is_the_one_said() {
        struct Rounding(u8);
        impl Mixer for Rounding {
            fn get(&mut self) -> io::Result<u8> {
                Ok(self.0)
            }
            fn set(&mut self, level: u8) -> io::Result<()> {
                self.0 = level.saturating_sub(1);
                Ok(())
            }
        }
        let mut volume = Volume::new(Rounding(50), 100);
        assert_eq!(
            said(volume.up()),
            "My volume is now 69 out of 100; it was 50."
        );
    }

    #[test]
    fn observation_loss_survives_recovery_without_counting_successful_writes() {
        let mut volume = at(50, 100);
        volume.level().unwrap();
        volume.mixer.unreadable = true;
        assert!(volume.level().is_err());
        let lost = volume.observation();
        assert_eq!((lost.raw, lost.revocation), (None, Some(1)));
        volume.mixer.unreadable = false;
        said(volume.up());
        said(volume.down());
        let recovered = volume.observation();
        assert_eq!((recovered.raw, recovered.revocation), (Some(50), Some(1)));
        assert_eq!(volume.mixer.writes, [70, 50]);

        volume.mixer.unwritable = true;
        assert!(matches!(volume.up(), Outcome::Failed(_)));
        assert_eq!(volume.observation().revocation, Some(2));
        volume.mixer.unwritable = false;
        said(volume.up());
        assert_eq!(volume.observation().raw, Some(70));
        assert_eq!(volume.observation().revocation, Some(2));
    }

    #[test]
    fn an_exhausted_observation_identity_cannot_recover_into_audible_evidence() {
        for sequence in [false, true] {
            let mut volume = at(50, 100);
            volume.level().unwrap();
            if sequence {
                volume.observation_sequence = Some(u64::MAX);
            } else {
                volume.observation_revocation = Some(u64::MAX);
            }
            volume.mixer.level = 0;
            said(volume.up());
            assert_eq!(volume.mixer.level, STEP);
            assert_eq!(volume.observed(), None);
            let identity = |volume: &Volume<Fake>| {
                if sequence {
                    volume.observation().sequence
                } else {
                    volume.observation().revocation
                }
            };
            assert_eq!(identity(&volume), None);
            said(volume.up());
            assert_eq!(volume.observed(), None);
            assert_eq!(identity(&volume), None);
        }
    }

    #[test]
    fn the_level_is_read_from_what_amixer_prints() {
        let printed = "Simple mixer control 'Speaker',0\n  Capabilities: volume\n  Playback channels: Front Left - Front Right\n  Limits: 0 - 100\n  Front Left: 62 [62%]\n  Front Right: 62 [62%]\n";
        assert_eq!(percent(printed), Some(62));
        assert_eq!(percent("  Mono: Playback 0 [0%] [-30.00dB] [on]"), Some(0));
        assert_eq!(percent("  Mono: Playback 255 [100%] [0.00dB]"), Some(100));
        assert_eq!(percent("no level here [on]"), None);
        assert_eq!(percent("[300%]"), None);
    }
}

#[cfg(test)]
#[path = "sound_evidence_tests.rs"]
mod evidence_tests;
