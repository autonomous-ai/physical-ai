//! The final microphone boundary. Only the gate's fresh word (`gate/senses`) permits a
//! handle to exist; the slide's own readings and speaking metadata never do.
use crate::{BLOCK, Heard, Listener, Settings};
use pai_bus::Message;
use pai_msgs::{GateSenses, RoomSound};
use std::{
    io,
    sync::atomic::{AtomicU64, Ordering},
};

/// How long the gate's word that the senses are open is good for.
pub const FRESH_US: u64 = GateSenses::LASTS.as_micros() as u64;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The feature is deliberately absent from CLI defaults and file analysis.
/// Only an exact `on`, or `no-slide` (the route on a lamp with no slide),
/// selects it, as in Controls; any other value, an empty one included, keeps the
/// existing loop rather than stopping Ears.
pub fn enabled(value: Option<&str>) -> bool {
    matches!(value, Some("on" | "no-slide"))
}

/// The route on a lamp with a slide (`on` exactly), the only one the room's
/// sound classes run under (#1669): with `no-slide` the classifier never
/// starts (the reviewer's P2 on #2086).
pub fn slide(value: Option<&str>) -> bool {
    value == Some("on")
}

/// Metadata can leave only in the same capture era and before the
/// gate's word it was taken under runs out. A later word must not extend queued metadata's life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permit {
    pub epoch: u64,
    pub until_us: u64,
}

/// The Bus pump never owns capture. These atomics let it reject queued output
/// immediately on loss, without waiting for or blocking the microphone owner.
#[derive(Default)]
pub struct PublicationGate {
    fence: AtomicU64,
    epoch: AtomicU64,
    until_us: AtomicU64,
}

impl PublicationGate {
    pub fn fence(&self) -> u64 {
        self.until_us.store(0, Ordering::Release);
        let _ = self
            .fence
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |old| {
                old.checked_add(1)
            });
        self.generation()
    }

    pub fn generation(&self) -> u64 {
        self.fence.load(Ordering::Acquire)
    }

    /// Which opening the microphones are in at `now`, none while shut: another after every shut,
    /// by its fence or by the gate's new epoch.
    pub fn opening(&self, now: u64) -> Option<(u64, u64)> {
        let opening = (self.generation(), self.epoch.load(Ordering::Acquire));
        self.live(now).then_some(opening)
    }

    pub fn update(&self, permit: Option<Permit>, generation: u64) {
        let current = generation == self.generation() && generation != u64::MAX;
        let Some(permit) = permit.filter(|_| current) else {
            self.until_us.store(0, Ordering::Release);
            return;
        };
        // The one owner of the microphone says it on every tick, 500 times a second, mostly with nothing new. While it is
        // the same capture era only its end moves, in one step: were it none in between, whoever looks just then would
        // take the era for closed. The sounds' window was thrown away 47 times an hour so (28 Dec, #13038).
        if self.epoch.load(Ordering::Acquire) != permit.epoch {
            self.until_us.store(0, Ordering::Release);
            self.epoch.store(permit.epoch, Ordering::Release);
        }
        self.until_us.store(permit.until_us, Ordering::Release);
    }

    /// Whether any word is live at `now`: none while shut, run out or before
    /// the first.
    pub fn live(&self, now: u64) -> bool {
        now < self.until_us.load(Ordering::Acquire)
    }

    pub fn allows(&self, permit: Permit, generation: u64, now: u64) -> bool {
        generation != u64::MAX
            && generation == self.generation()
            && permit.epoch == self.epoch.load(Ordering::Acquire)
            && now < permit.until_us
            && now < self.until_us.load(Ordering::Acquire)
            && generation == self.generation()
    }
}

/// What a word about the microphone said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Open,
    /// Somebody shut it: the slide, a mute or sleep.
    Asked,
    /// Shut, and nobody asked for that.
    Shut,
}

/// What the ears' health says of their microphone. One that did not open when last tried is only "closed",
/// whatever was said since; "not permitted" takes somebody's word, never a permission that is only missing.
/// A word is gone by as long as it holds (`GateSenses::LASTS`); `now` is when the words were last read, so
/// that a device slow to open doesn't age the gate's word out and pass for a gate that says nothing.
pub fn health_words(
    open: bool,
    does_not_open: bool,
    word: Option<(u64, Word)>,
    now: u64,
) -> &'static str {
    let word = word
        .filter(|(at, _)| now.saturating_sub(*at) < FRESH_US)
        .map(|(_, word)| word);
    match word {
        _ if open => "microphone observed open",
        _ if does_not_open => "microphone observed closed",
        Some(Word::Asked) => RoomSound::SHUT_ON_PURPOSE,
        Some(Word::Open) => "microphone observed closed",
        Some(Word::Shut) | None => RoomSound::SHUT_BY_GATE,
    }
}

/// The gate's word as the microphone goes by it: open from when it was said until it runs out, and
/// shut at once by a shut, by a word that can't be read and by anything that may have hidden a shut.
pub struct SensesGate {
    /// The last word that could be read: when it came, and what it said (8142211080).
    word: Option<(u64, Word)>,
    clock: String,
    /// The publisher that said the last word, and that word's number.
    said: Option<(String, u64)>,
    /// When the last word was said. An earlier one never opens anything.
    at_us: u64,
    last_now: u64,
    until_us: u64,
    epoch: u64,
    exhausted: bool,
    /// Why it last shut, for the journal: fixed words, or what was wrong with a word of the gate's.
    why: String,
}

impl SensesGate {
    pub fn new(clock_id: String) -> Self {
        Self {
            word: None,
            clock: clock_id,
            said: None,
            at_us: 0,
            last_now: 0,
            until_us: 0,
            epoch: 0,
            exhausted: false,
            why: String::new(),
        }
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Why it last shut.
    pub fn why(&self) -> &str {
        &self.why
    }

    /// The last word that could be read, and when it came.
    pub fn word(&self) -> Option<(u64, Word)> {
        self.word
    }

    pub fn close(&mut self) {
        self.until_us = 0;
        match self.epoch.checked_add(1) {
            Some(next) => self.epoch = next,
            None => self.exhausted = true,
        }
    }

    fn clock(&mut self, now: u64) -> io::Result<()> {
        if self.exhausted || now < self.last_now {
            self.exhausted = true;
            self.close();
            return Err(invalid("privacy clock or counter exhausted"));
        }
        self.last_now = now;
        Ok(())
    }

    pub fn permit(&mut self, now: u64) -> io::Result<Option<Permit>> {
        self.clock(now)?;
        if self.until_us != 0 && now >= self.until_us {
            "the gate's word ran out".clone_into(&mut self.why);
            self.close();
        }
        Ok((self.until_us > now).then_some(Permit {
            epoch: self.epoch,
            until_us: self.until_us,
        }))
    }

    pub fn observe(&mut self, message: &Message, now: u64) -> io::Result<()> {
        let result = self.observe_inner(message, now);
        if let Err(error) = &result {
            self.why = error.to_string();
            self.close();
        }
        result
    }

    fn observe_inner(&mut self, message: &Message, now: u64) -> io::Result<()> {
        // A word that ran out is a discontinuity even if a fresh one is already
        // queued. Close the old handle before that one can reopen it.
        let _ = self.permit(now)?;
        let header = &message.header;
        if header.topic != GateSenses::TOPIC
            || header.type_name.as_deref() != Some(GateSenses::TYPE)
            || message.expired
        {
            return Err(invalid("not a fresh word of the gate's senses"));
        }
        let senses: GateSenses = message
            .parse()
            .map_err(|_| invalid("the gate's word can't be read"))?;
        senses
            .check()
            .map_err(|_| invalid("the gate's word is not one"))?;
        // By this system's own clock when it was stamped with it, so that a word that waited in a queue
        // has aged; else by when it came.
        let at_us = match header.clock.as_deref() {
            Some(clock) if clock == self.clock => header.at_us,
            _ => now,
        };
        if at_us > now || at_us < self.at_us {
            return Err(invalid("the gate's word is out of time"));
        }
        let next = (header.boot.clone(), header.seq);
        let same = self.said.as_ref().filter(|(boot, _)| *boot == next.0);
        if same.is_some_and(|(_, seq)| next.1 <= *seq) {
            return Err(invalid("duplicate or reordered word of the gate"));
        }
        // Another gate, or one missed: a shut may have been said that never came.
        let missed = message.gap != 0
            || message.publisher_restarted
            || same.is_some_and(|(_, seq)| seq.checked_add(1) != Some(next.1))
            || self.said.is_some() && same.is_none();
        self.said = Some(next);
        self.at_us = at_us;
        self.word = Some((
            now,
            match senses.why.as_deref() {
                _ if senses.open => Word::Open,
                Some("slide" | "muted" | GateSenses::PUT_TO_SLEEP) => Word::Asked,
                _ => Word::Shut,
            },
        ));
        if missed || !senses.open {
            match self.word {
                _ if senses.open => "a word of the gate was missed, or the gate began anew",
                Some((_, Word::Asked)) => "the gate shut the senses, on purpose",
                _ => "the gate shut the senses",
            }
            .clone_into(&mut self.why);
            self.close();
        }
        if senses.open {
            self.until_us = at_us.saturating_add(FRESH_US);
        }
        Ok(())
    }
}

/// `read` must be nonblocking and bounded. Dropping a handle must release it;
/// `discard` abandons driver buffers before that release, never drains audio.
pub trait Capture {
    fn read(&mut self, samples: &mut [i16]) -> io::Result<usize>;
    fn discard(&mut self) -> io::Result<()>;
}

pub struct Emission {
    pub heard: Heard,
    pub permit: Permit,
}

/// Exactly one handle and one bounded partial block. This owner performs no
/// Bus, filesystem, network or publication I/O.
pub struct CaptureOwner<D: Capture> {
    gate: SensesGate,
    handle: Option<D>,
    handle_epoch: u64,
    settings: Settings,
    listener: Listener,
    samples: [i16; BLOCK],
    filled: usize,
    partial_permit: Option<Permit>,
    sequence: u64,
    before_close: Option<Box<dyn FnMut()>>,
    /// How often an open microphone was shut, and why the last time.
    shuts: u64,
    why: String,
}

impl<D: Capture> CaptureOwner<D> {
    pub fn new(clock_id: String, settings: Settings) -> Self {
        Self {
            gate: SensesGate::new(clock_id),
            handle: None,
            handle_epoch: 0,
            settings,
            listener: Listener::new(settings),
            samples: [0; BLOCK],
            filled: 0,
            partial_permit: None,
            sequence: 0,
            before_close: None,
            shuts: 0,
            why: String::new(),
        }
    }

    /// A bounded, nonblocking revocation hook, called before driver discard on
    /// every close path, including errors inside read/observe/maintain. No I/O.
    pub fn before_close(&mut self, hook: impl FnMut() + 'static) {
        self.before_close = Some(Box::new(hook));
    }

    pub fn is_open(&self) -> bool {
        self.handle.is_some()
    }

    /// How often an open microphone was shut, and why the last time: also one that opened again at once.
    pub fn shuts(&self) -> (u64, &str) {
        (self.shuts, &self.why)
    }

    /// [`SensesGate::word`].
    pub fn word(&self) -> Option<(u64, Word)> {
        self.gate.word()
    }

    pub fn floor_db(&self) -> Option<f32> {
        self.listener.floor_db()
    }

    fn close_handle(&mut self, why: &str) -> io::Result<()> {
        if self.handle.is_some() {
            self.shuts += 1;
            why.clone_into(&mut self.why);
        }
        if let Some(revoke) = self.before_close.as_mut() {
            revoke();
        }
        // Audio has no capture-epoch field. Reserve one missing sequence for
        // every real discontinuity, even between complete blocks, so a short
        // mute/reopen cannot look like contiguous PCM to a recorder.
        let discontinuity = self.handle.is_some() || self.filled != 0;
        let overflow = discontinuity && self.sequence == u64::MAX;
        if discontinuity {
            self.sequence = self.sequence.saturating_add(1);
        }
        self.samples.fill(0);
        self.filled = 0;
        self.partial_permit = None;
        self.listener = Listener::new(self.settings);
        // Take first: even discard failure must drop the actual handle.
        self.handle
            .take()
            .map_or(Ok(()), |mut handle| handle.discard())
            .and(if overflow {
                Err(invalid("PCM sequence exhausted"))
            } else {
                Ok(())
            })
    }

    pub fn invalidate(&mut self) -> io::Result<()> {
        self.invalidate_for("its permission was taken back")
    }

    /// [`Self::invalidate`], with why for the journal.
    pub fn invalidate_for(&mut self, why: &str) -> io::Result<()> {
        self.gate.close();
        self.close_handle(why)
    }

    pub fn observe(&mut self, message: &Message, now: u64) -> io::Result<()> {
        let result = self.gate.observe(message, now);
        if let Err(error) = &result {
            let close = self.invalidate_for(&error.to_string());
            return close.and(result);
        }
        self.maintain(now).map(|_| ())
    }

    /// Must run on every bounded owner tick, including while there is no input.
    pub fn maintain(&mut self, now: u64) -> io::Result<Option<Permit>> {
        if self.sequence == u64::MAX {
            self.close_handle("PCM sequence exhausted")?;
            return Err(invalid("PCM sequence exhausted"));
        }
        let permit = match self.gate.permit(now) {
            Ok(permit) => permit,
            Err(error) => {
                self.close_handle(&error.to_string())?;
                return Err(error);
            }
        };
        let reset = permit.is_none()
            || self.handle.is_some() && self.handle_epoch != self.gate.epoch
            || self.partial_permit.is_some_and(|held| now >= held.until_us);
        if reset {
            // The gate's cause only where the gate shut: a block half read can also outlive the word it was begun under.
            let gate_shut = permit.is_none() || self.handle_epoch != self.gate.epoch;
            let why = match self.gate.why() {
                why if gate_shut && !why.is_empty() => why,
                _ => "the gate's word ran out",
            }
            .to_owned();
            self.close_handle(&why)?;
        }
        Ok(permit)
    }

    /// At most one open and one nonblocking read. Clock checks after each
    /// potentially slow device call prevent a late result outliving the word it was taken under.
    pub fn tick(
        &mut self,
        now: impl FnMut() -> u64,
        open: impl FnMut() -> io::Result<D>,
        lamp_speaking: bool,
    ) -> io::Result<Option<Emission>> {
        self.tick_while(now, open, lamp_speaking, || true)
    }

    /// An independent receiver may revoke while a device call is in progress.
    /// Check that fence at each boundary as well as the word's own clock.
    pub fn tick_while(
        &mut self,
        now: impl FnMut() -> u64,
        open: impl FnMut() -> io::Result<D>,
        lamp_speaking: bool,
        current: impl FnMut() -> bool,
    ) -> io::Result<Option<Emission>> {
        self.tick_export_while(now, open, lamp_speaking, current, |_, _, _, _| {})
    }

    /// Optional borrowed PCM handoff, only after the complete read passed its
    /// original word and the independent fence. The callback must not block or do I/O.
    pub fn tick_export_while(
        &mut self,
        mut now: impl FnMut() -> u64,
        mut open: impl FnMut() -> io::Result<D>,
        lamp_speaking: bool,
        mut current: impl FnMut() -> bool,
        mut export: impl FnMut(&[i16; BLOCK], Permit, u64, u64),
    ) -> io::Result<Option<Emission>> {
        if !current() {
            self.invalidate()?;
            return Ok(None);
        }
        let Some(mut permit) = self.maintain(now())? else {
            return Ok(None);
        };
        if self.handle.is_none() {
            if !current() {
                self.invalidate()?;
                return Ok(None);
            }
            self.handle = Some(open()?);
            self.handle_epoch = permit.epoch;
            if !current() {
                self.invalidate()?;
                return Ok(None);
            }
            let Some(current) = self.maintain(now())? else {
                return Ok(None);
            };
            permit = current;
        }
        if self.filled == 0 {
            self.partial_permit = Some(permit);
        }
        if !current() {
            self.invalidate()?;
            return Ok(None);
        }
        let count = match self
            .handle
            .as_mut()
            .expect("opened under a fresh permit")
            .read(&mut self.samples[self.filled..])
        {
            Ok(count) if count <= BLOCK - self.filled => count,
            Ok(_) => {
                self.close_handle("capture read exceeded its buffer")?;
                return Err(invalid("capture read exceeded its buffer"));
            }
            Err(error) => {
                self.close_handle(&format!("reading it failed: {error}"))?;
                return Err(error);
            }
        };
        let read_completed_us = now();
        if !current() {
            self.invalidate()?;
            return Ok(None);
        }
        let Some(current) = self.maintain(now())? else {
            return Ok(None);
        };
        if !self.is_open() {
            return Ok(None);
        }
        self.filled += count;
        if self.filled != BLOCK {
            return Ok(None);
        }
        let held = self.partial_permit.take().expect("a block has a permit");
        let permit = Permit {
            epoch: current.epoch,
            until_us: current.until_us.min(held.until_us),
        };
        let sequence = self.sequence;
        let Some(next) = sequence.checked_add(1) else {
            self.invalidate()?;
            return Err(invalid("PCM sequence exhausted"));
        };
        self.sequence = next;
        export(&self.samples, permit, sequence, read_completed_us);
        let heard = self.listener.block(&self.samples, lamp_speaking);
        self.samples.fill(0);
        self.filled = 0;
        Ok(Some(Emission { heard, permit }))
    }
}

impl<D: Capture> Drop for CaptureOwner<D> {
    fn drop(&mut self) {
        let _ = self.close_handle("the program ends");
    }
}

#[cfg(test)]
mod tests;
