//! The microphone's thread: open while the gate says so and closed otherwise, each block with the lamp's own sound
//! taken out.
use crate::{
    AGAIN, log,
    pair::Pairs,
    reference::{FromCard, Reference},
};
use pai_audio::evidence::EchoEvidence;
use pai_audio::{
    CAPTURE_RATE, CAPTURE_SAMPLES, CaptureBlock, EchoProcessor, Result,
    capture::CaptureConfig,
    device::{CaptureDevice, ConfigureError, DeviceState},
};
use pai_bus::monotonic_us;
use std::{
    io,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::Receiver,
    },
    time::{Duration, Instant},
};

/// The longest wait for sound before it looks at the gate and the stop; a block is as long.
const LOOK: Duration = Duration::from_millis(10);
/// A device that can't be waited on is looked at this often.
const PACE: Duration = Duration::from_millis(2);
/// An open microphone that brings nothing for so long is opened anew: a USB one can stop without a word.
const SILENT: Duration = Duration::from_secs(1);

/// Whether the senses are open, or shut and the lamp's name may be listened for: until when, on the host's monotonic
/// clock, and shut again if nobody says so anew.
#[derive(Default)]
pub struct Gate {
    open: AtomicU64,
    name: AtomicU64,
}

impl Gate {
    pub fn open_until(&self, at_us: u64) {
        self.name.store(0, Ordering::Release);
        self.open.store(at_us, Ordering::Release);
    }

    pub fn for_its_name_until(&self, at_us: u64) {
        self.open.store(0, Ordering::Release);
        self.name.store(at_us, Ordering::Release);
    }

    pub fn shut(&self) {
        self.open.store(0, Ordering::Release);
        self.name.store(0, Ordering::Release);
    }

    pub fn is_open(&self) -> bool {
        monotonic_us() < self.open.load(Ordering::Acquire)
    }

    /// Whom what is heard now is for. None: the microphone is closed.
    pub fn hears(&self) -> Option<Hears> {
        let now_us = monotonic_us();
        let until = |of: &AtomicU64| now_us < of.load(Ordering::Acquire);
        match (until(&self.open), until(&self.name)) {
            (true, _) => Some(Hears::All),
            (false, true) => Some(Hears::ItsName),
            (false, false) => None,
        }
    }
}

/// Whom the microphone's sound is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    All,
    /// Put to sleep: for `pai-name` alone.
    ItsName,
}

/// 10 ms of the microphone.
pub struct Block {
    /// Whom it is for, as it was heard: what a sleeping lamp heard is for nobody else once it wakes.
    pub hears: Hears,
    /// When its last sample was read, on the host's monotonic clock.
    pub at_us: u64,
    pub sound: CaptureBlock,
    /// The same, with a person who talks over the lamp kept in it.
    pub over_voice: CaptureBlock,
    /// Whether what is left in it is the lamp's own sound. None: not known, so nobody can say that a person spoke.
    pub own: Option<bool>,
    /// What the canceller made of it. None: it wasn't in it.
    pub echo: Option<EchoEvidence>,
    /// The sound before it is not the block before it: the microphone was closed, or lost some.
    pub begins: bool,
}

/// What `diagnostics` says of the microphone.
#[derive(Default)]
pub struct Counts {
    pub open: AtomicBool,
    /// It was opened anew after it stopped by itself.
    pub stopped: AtomicU64,
    /// The canceller began anew.
    pub begun: AtomicU64,
    /// Blocks that went on as they were heard, as nobody knew what the speaker played.
    pub uncancelled: AtomicU64,
}

struct Microphone<D> {
    device: D,
    block: CaptureBlock,
    filled: usize,
    heard_at: Instant,
    begins: bool,
}

impl<D: CaptureDevice> Microphone<D> {
    fn open(name: &str) -> io::Result<Self> {
        let mut device = D::open(name).map_err(io::Error::other)?;
        device
            .configure(CaptureConfig::default())
            .map_err(|error| match error {
                ConfigureError::Fault(fault) => io::Error::other(fault),
                ConfigureError::Unsupported(format) => {
                    io::Error::other(format!("not a microphone's format: {format:?}"))
                }
            })?;
        device.start().map_err(io::Error::other)?;
        Ok(Self {
            device,
            block: [0; CAPTURE_SAMPLES],
            filled: 0,
            heard_at: Instant::now(),
            begins: true,
        })
    }

    /// Waits for sound and reads what is there. A whole block: how many samples wait behind it.
    fn read(&mut self) -> io::Result<Option<usize>> {
        match self.device.wait(&[], LOOK, CAPTURE_SAMPLES - self.filled) {
            Some(woken) => {
                woken.map_err(io::Error::other)?;
            }
            None => std::thread::sleep(PACE),
        }
        match self.device.read(&mut self.block[self.filled..]) {
            Ok(frames) => {
                self.filled += frames;
                if frames > 0 {
                    self.heard_at = Instant::now();
                }
            }
            Err(fault) if fault.would_block() => {}
            Err(fault) => return Err(io::Error::other(fault)),
        }
        if self.heard_at.elapsed() >= SILENT {
            return Err(io::Error::other("it brings no sound"));
        }
        if self.filled < CAPTURE_SAMPLES {
            return Ok(None);
        }
        self.filled = 0;
        let status = self.device.status().map_err(io::Error::other)?;
        if status.state != DeviceState::Running {
            return Err(io::Error::other(format!("it is {:?}", status.state)));
        }
        Ok(Some(usize::try_from(status.delayed).unwrap_or(0)))
    }
}

/// Hears for `heard` until `stop`. An error is the canceller's, and only a fresh start mends it.
pub fn run<D: CaptureDevice>(
    name: &str,
    gate: &Gate,
    from_card: &Receiver<FromCard>,
    pairs: &Pairs,
    mut heard: impl FnMut(Block),
    counts: &Counts,
    stop: &AtomicBool,
) -> Result<()> {
    // Microphone 2 jumps, and the canceller needs its echo in one place.
    let mut echo =
        EchoProcessor::with_reference(false, pai_audio::Reference::Steady).with_over_voice();
    let mut reference = Reference::default();
    let mut microphone: Option<Microphone<D>> = None;
    let mut tried: Option<Instant> = None;
    let mut why = String::new();
    let mut heard_for: Option<Hears> = None;
    while !stop.load(Ordering::Relaxed) {
        while let Ok(said) = from_card.try_recv() {
            reference.from_card(said);
        }
        if gate.hears() != Some(Hears::All) {
            pairs.forget();
        }
        if gate.hears().is_none() {
            // Closed, and not only silent: the device itself is let go.
            if microphone.take().is_some() {
                counts.open.store(false, Ordering::Relaxed);
                log("the senses are shut: the microphone is closed");
            }
            tried = None;
            if let Ok(said) = from_card.recv_timeout(LOOK) {
                reference.from_card(said);
            }
            continue;
        }
        let Some(open) = &mut microphone else {
            if tried.is_some_and(|at| at.elapsed() < AGAIN) {
                std::thread::sleep(PACE);
                continue;
            }
            tried = Some(Instant::now());
            match Microphone::open(name) {
                Ok(open) => {
                    counts.open.store(true, Ordering::Relaxed);
                    reference.microphone_begins();
                    pairs.forget();
                    microphone = Some(open);
                }
                Err(error) => {
                    let now = error.to_string();
                    if now != why {
                        log(&format!("the microphone doesn't open: {now}"));
                        why = now;
                    }
                }
            }
            continue;
        };
        let waiting = match open.read() {
            Ok(Some(waiting)) => waiting,
            Ok(None) => continue,
            Err(error) => {
                // Once, however often it is opened anew: a microphone that is gone would fill the journal.
                let now = error.to_string();
                if now != why {
                    log(&format!("the microphone stopped: {now}"));
                    why = now;
                }
                counts.stopped.fetch_add(1, Ordering::Relaxed);
                counts.open.store(false, Ordering::Relaxed);
                microphone = None;
                tried = None;
                continue;
            }
        };
        let at_us = monotonic_us();
        // Shut meanwhile: it is for nobody.
        let Some(hears) = gate.hears() else {
            continue;
        };
        if heard_for
            .replace(hears)
            .is_some_and(|before| before != hears)
        {
            open.begins = true;
        }
        while let Ok(said) = from_card.try_recv() {
            reference.from_card(said);
        }
        let raw = open.block;
        let waiting = waiting.min(CAPTURE_RATE as usize / 25);
        let begun = reference.begun;
        let late = reference.step(waiting, monotonic_us(), &mut echo)?;
        // Begun anew, the two lie otherwise beside each other than before; not known, nothing lies beside it.
        if reference.begun != begun || late.is_none() {
            pairs.forget();
        }
        let mut block = match late {
            Some(late) => {
                if hears == Hears::All {
                    pairs.keep(at_us, &raw, &reference.played);
                }
                let sound = echo.capture(&raw, late)?;
                Block {
                    hears,
                    at_us,
                    sound,
                    over_voice: echo.over_voice().copied().unwrap_or(sound),
                    own: echo.whose(),
                    echo: echo.evidence(),
                    begins: false,
                }
            }
            None => {
                counts.uncancelled.fetch_add(1, Ordering::Relaxed);
                Block {
                    hears,
                    at_us,
                    sound: raw,
                    over_voice: raw,
                    own: reference.silent(at_us).then_some(false),
                    echo: None,
                    begins: false,
                }
            }
        };
        counts.begun.store(reference.begun, Ordering::Relaxed);
        block.begins = std::mem::take(&mut open.begins);
        if block.begins {
            log("the microphone hears");
            why.clear();
        }
        // The gate may have shut meanwhile.
        if gate.hears() == Some(hears) {
            heard(block);
        }
    }
    Ok(())
}
