//! The loudspeaker's amplifier, on a board that can switch it off (Hardware V2, #13268).
//!
//! The card's clock never stops, so by the card nobody can tell whether anything is to be heard: only whoever writes the samples
//! knows. An amplifier that is on hisses. So it is off while nothing but silence is written, and on again with the first chunk of a
//! reply. It takes a moment to wake, so the first chunks are silence ([`Lead`]).
//!
//! Which line switches it is told by the board's own setting ([`NAMED`]) and by nothing else: without it no line is ever
//! touched. On Hardware V1 the same line is a touch pad.
use pai_audio::RENDER_RATE;
use std::io;

/// Where the board's own service names the line that mutes it while it is high. Absent, there is none. A file, and no setting of the
/// voice's unit: updaters refuse a `pai-voice.service` that takes settings out of one (`head_touch.rs`).
const NAMED: &str = "/run/pai-amp-mute-line";
/// The setting in it, as `PAI_AMP_MUTE_LINE=/dev/gpiochip0:37`.
const SETTING: &str = "PAI_AMP_MUTE_LINE=";
/// Silence for so long, in samples, and it is off: half a second, and most pauses between two sentences leave it on. With two seconds the hiss was
/// heard behind each answer (the hardware lead beside a lamp, 31 December 2026, #13268).
const QUIET: usize = RENDER_RATE as usize / 2;
/// How long it takes to wake, in chunks of 10 ms: 80 ms. The data sheet of the TPA3138D2 says 50 (SLOS993); on a lamp a soft tone stood at
/// nine tenths 77 ms after the line, 14 times alike (31 December 2026, #13268).
const WAKES: u8 = 8;
/// So long after the last chunk was handed over it may be asleep: less than [`QUIET`], so it's never asleep and taken for awake.
const MAY_SLEEP_US: u64 = 400_000;

/// What switches it: true, it is on.
pub(crate) type Switch = Box<dyn FnMut(bool) -> io::Result<()> + Send>;

/// The amplifier as the speaker's process knows it. The default has nothing to switch.
pub(crate) struct Amp {
    /// None: this board has nothing to switch.
    switch: Option<Switch>,
    on: bool,
    /// Samples of silence written since the last sound.
    quiet: usize,
}

impl Default for Amp {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Amp {
    /// It begins switched on, and goes off with the first quiet stretch. After a power-on its first switch-on takes the USB sound board
    /// away for a second (hw-first on #13274): so that comes here, before anybody speaks, and not with the first word.
    pub(crate) fn new(switch: Option<Switch>) -> Self {
        let mut amp = Self {
            switch,
            on: false,
            quiet: 0,
        };
        amp.on();
        amp
    }

    /// The card took some of what plays. A silence within it is part of it: switched off there, the amplifier was woken at the
    /// very next block, over and over, each time 80 ms late (Echo on #13274).
    pub(crate) fn sounds(&mut self) {
        self.quiet = 0;
    }

    /// Silence the card took.
    pub(crate) fn silence(&mut self, samples: usize) {
        self.quiet = self.quiet.saturating_add(samples);
        if self.quiet >= QUIET {
            self.off();
        }
    }

    /// A chunk is in hand for the card: it's on before that is written.
    pub(crate) fn on(&mut self) {
        if !self.on {
            self.quiet = 0;
            self.turns(true);
        }
    }

    /// Nothing is to be heard any more: silence for long enough, the card is gone, or the program ends.
    pub(crate) fn off(&mut self) {
        if self.on {
            self.turns(false);
        }
    }

    /// One that can't be switched is taken for what was wanted: the sound goes on, and it is tried again at the next change.
    fn turns(&mut self, on: bool) {
        self.on = on;
        if let Some(switch) = &mut self.switch
            && let Err(error) = switch(on)
        {
            eprintln!(
                "pai-voice: speaker: the amplifier isn't switched {}: {error}",
                if on { "on" } else { "off" }
            );
        }
    }
}

/// A program that ends leaves it off: the line keeps what it was given last.
impl Drop for Amp {
    fn drop(&mut self) {
        self.off();
    }
}

/// The coordinator's side of it: while the amplifier may be asleep, silence is handed over ahead of the first sound, in chunks like any
/// other. The sound itself can't wait at the speaker. A chunk's permit lasts 100 ms from the moment it is handed over, and it lies 10 to
/// 30 ms in the card's queue after that: held back for 80 ms it lapsed there, which ended the voice at every sentence (hw-first on a lamp,
/// 31 December 2026, #13279).
#[derive(Default)]
pub(crate) struct Lead {
    /// This board has an amplifier to wake.
    there: bool,
    /// When the last chunk was handed over.
    last_us: Option<u64>,
    /// Chunks of silence to hand over yet.
    left: u8,
}

impl Lead {
    pub(crate) fn of_this_board() -> Self {
        Self::on_a_board(std::fs::read_to_string(NAMED).is_ok_and(|named| place(&named).is_some()))
    }

    fn on_a_board(there: bool) -> Self {
        Self {
            there,
            ..Self::default()
        }
    }

    /// Before each chunk handed over at `now_us`: whether it is silence for the amplifier, and the sound comes behind it.
    pub(crate) fn takes(&mut self, now_us: u64) -> bool {
        if !self.there {
            return false;
        }
        let since = self
            .last_us
            .replace(now_us)
            .map(|last| now_us.saturating_sub(last));
        if since.is_none_or(|since| since >= MAY_SLEEP_US) {
            self.left = WAKES;
        }
        let silence = self.left > 0;
        self.left = self.left.saturating_sub(1);
        silence
    }
}

/// The chip and the line that the file names.
fn place(named: &str) -> Option<(&str, u32)> {
    let (chip, line) = named.trim().strip_prefix(SETTING)?.split_once(':')?;
    let chip = Some(chip).filter(|chip| chip.starts_with("/dev/gpiochip"))?;
    Some((chip, line.parse().ok()?))
}

/// The switch the board's service names, if there is one.
pub(crate) fn of_this_board() -> Option<Switch> {
    let named = std::fs::read_to_string(NAMED).ok()?;
    let Some((chip, line)) = place(&named) else {
        eprintln!("pai-voice: speaker: {NAMED} names no line: the amplifier stays as it is");
        return None;
    };
    switch(chip.to_owned(), line)
}

/// High is muted. The line is taken at the first change, and asked for again at the next where somebody else had it.
#[cfg(target_os = "linux")]
fn switch(chip: String, line: u32) -> Option<Switch> {
    use gpiocdev::{Request, line::Value};
    let mut held: Option<Request> = None;
    Some(Box::new(move |on| {
        let muted = if on { Value::Inactive } else { Value::Active };
        if let Some(request) = &held {
            let set = request.set_value(line, muted).map_err(io::Error::other);
            if set.is_err() {
                held = None;
            }
            return set;
        }
        let request = Request::builder()
            .on_chip(&chip)
            .with_consumer("pai-voice")
            .with_line(line)
            .as_output(muted)
            .request();
        held = Some(request.map_err(io::Error::other)?);
        eprintln!("pai-voice: speaker: it switches the amplifier now, by line {line} of {chip}");
        Ok(())
    }))
}

#[cfg(not(target_os = "linux"))]
fn switch(_: String, _: u32) -> Option<Switch> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const BLOCK: usize = 480;

    fn amp(works: bool) -> (Amp, Arc<Mutex<Vec<bool>>>) {
        let told = Arc::new(Mutex::new(Vec::new()));
        let switched = told.clone();
        let switch: Switch = Box::new(move |on| {
            switched.lock().unwrap().push(on);
            if works {
                Ok(())
            } else {
                Err(io::Error::other("busy"))
            }
        });
        (Amp::new(Some(switch)), told)
    }

    fn block(amp: &mut Amp, sound: bool) {
        if sound {
            amp.on();
            amp.sounds();
        } else {
            amp.silence(BLOCK);
        }
    }

    #[test]
    fn it_begins_on_and_is_off_after_a_quiet_half_second_until_the_next_chunk() {
        let (mut amp, told) = amp(true);
        assert_eq!(*told.lock().unwrap(), [true], "on from the start");
        (0..500).for_each(|_| block(&mut amp, false));
        assert_eq!(*told.lock().unwrap(), [true, false], "nobody spoke");
        block(&mut amp, true);
        assert_eq!(*told.lock().unwrap(), [true, false, true]);
        // A pause between two sentences leaves it on.
        (0..QUIET / BLOCK - 1).for_each(|_| block(&mut amp, false));
        block(&mut amp, true);
        assert_eq!(told.lock().unwrap().len(), 3);
        (0..QUIET / BLOCK).for_each(|_| block(&mut amp, false));
        assert_eq!(*told.lock().unwrap(), [true, false, true, false]);
        block(&mut amp, true);
        drop(amp);
        assert_eq!(told.lock().unwrap().last(), Some(&false), "and ends off");
    }

    /// Eight chunks of silence go ahead whenever it may be asleep, and none between chunks that follow each other. On a board without one
    /// nothing goes ahead.
    #[test]
    fn silence_goes_ahead_only_where_it_may_be_asleep() {
        let mut lead = Lead::on_a_board(true);
        let mut at = 5_000_000;
        let mut chunks = |lead: &mut Lead, wait_us: u64, many: usize| {
            at += wait_us;
            (0..many)
                .map(|_| {
                    at += 10_000;
                    lead.takes(at)
                })
                .filter(|silence| *silence)
                .count()
        };
        assert_eq!(chunks(&mut lead, 0, 50), 8, "the first after the start");
        assert_eq!(chunks(&mut lead, 300_000, 50), 0, "a breath");
        assert_eq!(
            chunks(&mut lead, 390_000, 5),
            5,
            "a pause: it may be asleep"
        );
        assert_eq!(chunks(&mut lead, 0, 50), 3, "the rest of the eight");
        assert_eq!(chunks(&mut Lead::default(), 9_000_000, 50), 0);
    }

    /// Somebody else holds the line, or it can't be switched: the lamp speaks all the same, and at once.
    #[test]
    fn one_that_cannot_be_switched_holds_up_no_word() {
        let (mut stuck, told) = amp(false);
        block(&mut stuck, true);
        (0..=QUIET / BLOCK).for_each(|_| block(&mut stuck, false));
        block(&mut stuck, true);
        assert_eq!(*told.lock().unwrap(), [true, false, true]);
        block(&mut Amp::new(None), true);
    }

    #[test]
    fn the_file_names_a_chip_and_a_line() {
        assert_eq!(
            place("PAI_AMP_MUTE_LINE=/dev/gpiochip0:37\n"),
            Some(("/dev/gpiochip0", 37))
        );
        for wrong in [
            "",
            "37",
            "gpiochip0:37",
            "/dev/gpiochip0",
            "/dev/gpiochip0:x",
            "/dev/mem:3",
        ] {
            assert_eq!(place(&format!("{SETTING}{wrong}")), None, "{wrong}");
            assert_eq!(place(wrong), None, "{wrong}");
        }
    }
}
