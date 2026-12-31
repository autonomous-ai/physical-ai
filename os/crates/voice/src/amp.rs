//! The loudspeaker's amplifier, on a board that can switch it off (Hardware V2, #13268).
//!
//! The card's clock never stops, so by the card nobody can tell whether anything is to be heard: only whoever writes the samples
//! knows. An amplifier that is on hisses. So it is off while nothing but silence is written, and on again before the first sound,
//! which waits until the amplifier has woken.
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
/// The first such stretch after a start. After a power-on the USB sound board drops out once, half a second behind the amplifier's first
/// switch-on, and is back a second later (hw-first, 28 December): off by then, it would drop out under the first words.
const FIRST_QUIET: usize = 2 * RENDER_RATE as usize;
/// How long it takes to wake, in samples: 80 ms. The data sheet of the TPA3138D2 says 50 (SLOS993); on a lamp a soft tone stood at nine
/// tenths 77 ms after the line, 14 times alike (31 December 2026, #13268).
const WAKES: usize = RENDER_RATE as usize * 2 / 25;

/// What switches it: true, it is on.
pub(crate) type Switch = Box<dyn FnMut(bool) -> io::Result<()> + Send>;

/// The amplifier as the speaker's process knows it. The default has nothing to switch.
pub(crate) struct Amp {
    /// None: this board has nothing to switch.
    switch: Option<Switch>,
    on: bool,
    /// Samples of silence to write yet until it has woken.
    wakes: usize,
    /// Samples of silence written since the last sound.
    quiet: usize,
    /// How many of them switch it off.
    quiet_for: usize,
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
            wakes: 0,
            quiet: 0,
            quiet_for: FIRST_QUIET,
        };
        amp.on();
        amp
    }

    /// Before each block. `sound`: there is some in hand for it. Whether this block has to be silence all the same, as it still wakes.
    pub(crate) fn wakes(&mut self, sound: bool, block: usize) -> bool {
        if sound {
            self.on();
        }
        let waits = self.wakes > 0;
        self.wakes = self.wakes.saturating_sub(block);
        waits
    }

    /// The card took some of what plays. A silence within it is part of it: switched off there, the amplifier was woken at the
    /// very next block, over and over, each time 80 ms late (Echo on #13274).
    pub(crate) fn sounds(&mut self) {
        self.quiet = 0;
    }

    /// Silence the card took.
    pub(crate) fn silence(&mut self, samples: usize) {
        if self.wakes > 0 {
            self.quiet = 0;
            return;
        }
        self.quiet = self.quiet.saturating_add(samples);
        if self.quiet >= self.quiet_for {
            self.quiet_for = QUIET;
            self.off();
        }
    }

    fn on(&mut self) {
        if !self.on && self.turns(true) {
            self.wakes = WAKES;
        }
    }

    /// Nothing is to be heard any more: silence for long enough, the card is gone, or the program ends.
    pub(crate) fn off(&mut self) {
        self.wakes = 0;
        if self.on {
            self.turns(false);
        }
    }

    /// Whether it did. One that can't be switched is taken for what was wanted: the sound goes on, and it is tried again at the next change.
    fn turns(&mut self, on: bool) -> bool {
        self.on = on;
        let Some(switch) = &mut self.switch else {
            return false;
        };
        switch(on)
            .inspect_err(|error| {
                eprintln!(
                    "pai-voice: speaker: the amplifier isn't switched {}: {error}",
                    if on { "on" } else { "off" }
                );
            })
            .is_ok()
    }
}

/// A program that ends leaves it off: the line keeps what it was given last.
impl Drop for Amp {
    fn drop(&mut self) {
        self.off();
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

    /// One block: whether it had to be silence though there was sound.
    fn block(amp: &mut Amp, sound: bool) -> bool {
        let waits = amp.wakes(sound, BLOCK);
        if sound && !waits {
            amp.sounds();
        } else {
            amp.silence(BLOCK);
        }
        waits
    }

    #[test]
    fn it_begins_on_and_is_off_after_a_quiet_half_second_until_a_sound_which_waits_for_it() {
        let (mut amp, told) = amp(true);
        assert_eq!(*told.lock().unwrap(), [true], "on from the start");
        // For two seconds, until the USB sound board has dropped out and is back.
        (0..FIRST_QUIET / BLOCK - 1).for_each(|_| _ = block(&mut amp, false));
        assert_eq!(*told.lock().unwrap(), [true], "the first stretch is longer");
        // Counted from when it is awake.
        (0..=WAKES.div_ceil(BLOCK) + 1).for_each(|_| _ = block(&mut amp, false));
        assert_eq!(*told.lock().unwrap(), [true, false], "nobody spoke");
        // The first sound waits 80 ms, and nothing of it is written before.
        let waited = (0..100).take_while(|_| block(&mut amp, true)).count();
        assert_eq!(waited, WAKES.div_ceil(BLOCK));
        assert_eq!(*told.lock().unwrap(), [true, false, true]);
        // A pause between two sentences leaves it on, and the next doesn't wait.
        (0..QUIET / BLOCK - 1).for_each(|_| assert!(!block(&mut amp, false)));
        assert!(!block(&mut amp, true));
        assert_eq!(told.lock().unwrap().len(), 3);
        (0..QUIET / BLOCK).for_each(|_| assert!(!block(&mut amp, false)));
        assert_eq!(*told.lock().unwrap(), [true, false, true, false]);
        assert!(block(&mut amp, true), "it wakes anew");
        drop(amp);
        assert_eq!(told.lock().unwrap().last(), Some(&false), "and ends off");
    }

    /// Somebody else holds the line, or it can't be switched: the lamp speaks all the same, and at once.
    #[test]
    fn one_that_cannot_be_switched_holds_up_no_word() {
        let (mut stuck, told) = amp(false);
        assert!(!block(&mut stuck, true));
        (0..=FIRST_QUIET / BLOCK).for_each(|_| assert!(!block(&mut stuck, false)));
        assert!(!block(&mut stuck, true));
        assert_eq!(*told.lock().unwrap(), [true, false, true]);
        let mut none = Amp::new(None);
        assert!(!block(&mut none, true));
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
