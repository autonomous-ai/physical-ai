//! The eyes' own speech detector (`PAI_EYES_SPEECH_OWN`, #9157): whether
//! someone near the lamp is making speech sound now, from the microphone's
//! sound itself, so the speaking read's line (`PAI_EYES_SPEAKING_HEARD`)
//! opens on the talk. The eyes take no other program's word for it: not
//! `hearing/line`, which comes once a line is finished, nor `hearing/turn`,
//! which opens on more sounds nobody says (in its place 48 of 181 lines the
//! face did not say were named theirs, with the eyes' own ears 22: counted
//! on the lamp's own microphone, 9 Dec's recordings, 26 Dec). The old
//! voice's line detector was made for conversation turns: on 9 Dec's first two monitor runs its lines covered
//! 73% and 86% of the played talk (172 and 201 of 235 s), opened late and
//! missed short or quiet bursts, while the same rule with the talk itself as
//! its lines caught 95.0% of the speaking seconds (433 of 456; lamp-vision-evals
//! `data/attention-own-vad-20261209/`, counted in
//! `docs/verification/attention-20261208-10/own-speech/`).
//!
//! - **What:** Silero VAD v6, its 16 kHz ONNX at opset 15 ([`MODEL_FILE`],
//!   pinned by [`MODEL_SHA256`]), its network computed in plain Rust from
//!   the file's own numbers ([`silero`]; tract parses the file, nothing
//!   more) on this process's own thread: one probability per 512 samples
//!   (32 ms), each window with the 64 samples before it as context and the
//!   model's state carried, as the silero-vad package runs it ([`Vad`]).
//! - **Smoothed** into spans ([`Smoother`]): a span opens after
//!   [`ONSET_WINDOWS`] windows in a row at or over [`ON_BAR`] (64 ms at
//!   0.98: only speech Silero is sure of), from 96 ms before the first of
//!   them ([`PRE_US`]); a pause in which no window is at or over [`OFF_BAR`] for
//!   less than [`HANGOVER_US`] is inside it; it ends [`TAIL_BACK_US`]
//!   before the end of its last window at or over [`OFF_BAR`].
//! - **The settings** were chosen on the lamp's own microphone over the
//!   three live monitor runs that kept it, tuned on two and tested on the
//!   third each way (lamp-vision-evals
//!   `data/attention-own-vad-20261209/lampmic-cv/`), then joined with the
//!   old voice's own speech marks (`voice/activity`), which went with it.
//!   Alone they see 170 of 221 seconds of talk in the quiet run as talk, 193
//!   joined; by the line, as pai-world and pai-attention read it, none is
//!   lost (73 of 96 either way).
//! - **From:** `mic2/audio` on the bus, the voice's echo-cancelled 16 kHz
//!   blocks (`PAI_BUS_AUDIO`, on in the product): what pai-name hears.
//!   Each block is timed by its sequence from the smallest publish delay of
//!   the last 5 s. A block lost, a
//!   voice that restarted, a hole its count does not show ([`HOLE_US`]), or
//!   no sound for [`GAP_US`] (a mute, sleep, the voice gone) ends an open
//!   span at once and starts the model and the timing afresh. Nothing is
//!   read while no look has been made for [`LOOKS_GONE_US`] (the camera
//!   closed) or while the lamp itself speaks (`voice/state`) and
//!   [`OWN_VOICE_TAIL_US`] after.
//! - **Used:** at each look, the span that covers the look's frame is the
//!   line, and its start is where `PAI_EYES_SPEAKING_SPAN`'s veto begins
//!   ([`Shared::heard_at_look`], [`Spans::span_at`]). A span still open covers
//!   its start to [`TAIL_BACK_US`] before its last speech window's end and,
//!   while its newest window is speech, up to [`GAP_US`] past that window's
//!   end: a look asked while the talk goes on is in it, and a look in a
//!   pause is not until the talk comes back.
//! - **Light-ASD's sound** (given by [`Shared::send_mfcc_to`] once the read
//!   has started): while the camera is open with seeing permitted and looks
//!   are made ([`Shared::mfcc_target`]), every block taken, the lamp
//!   speaking too, also makes the read's MFCCs ([`crate::asd::mfcc`]), as
//!   the stand-in served them all the time; before the hold is asked, the
//!   voice's restart before the block is split.
//! - **Privacy:** the sound is in memory only, at most 160 ms of it at a
//!   time (a buffer of 2,560 samples, in the topic's 20 ms blocks never
//!   more than 2,304 of them: the windows waiting for their burst and the
//!   samples not yet in a window; and the model's 64 samples of context and
//!   256 numbers of state), and never written,
//!   logged, sent or said on the bus. What is kept is the spans' times of
//!   the last [`KEPT_US`] (and with Light-ASD's read the MFCCs of the last
//!   2 s, in its ring). The journal says counts once a
//!   minute.
//! - **Cheaper on the CPU (#10240; lamp-vision-evals
//!   `data/npu-silero-20261211/`, counted in
//!   `docs/verification/eyes-speech-cost-20261211/`).** On lamp-6baf a
//!   window read as it came cost about 3.4 ms, mostly a cold call on a
//!   waking core, for a model of about 0.68 M multiply-adds. So the
//!   detector does two things, always:
//!   - **The gate** ([`loud`]): a window under [`GATE_DBFS`] is not given
//!     to the model unless one it read reached [`GATE_HOLD_BAR`] within the
//!     last [`GATE_HOLD_WINDOWS`] (640 ms); it counts as probability 0, the
//!     model's state stays as it was and the next window's context is its
//!     end, as the study's `gen_probs.py` ran it (variant `g50k20`).
//!   - **Bursts:** the windows wait for [`BURST_WINDOWS`] and are read back
//!     to back, each timed as one at a time would time it: the same
//!     probabilities a little later (the first of 4 up to 96 ms of sound,
//!     100 ms in 20 ms blocks). A span opens that much later and the line
//!     lasts up to that much longer into a pause.
//!
//!   The spans' lock is taken for each push alone ([`SpansAt`]), never
//!   across a model call, so a look never waits for a burst.
//!
//! Off unless `PAI_EYES_SPEECH_OWN=on` ([`ENVIRONMENT`]), read once at
//! start, and only with `PAI_EYES_SPEAKING_HEARD` in force: off, nothing
//! is loaded and nothing is subscribed: the eyes are never listening, and say
//! a moving mouth is not known ([`Heard::NotListening`]).

use std::{
    collections::VecDeque,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// The switch: `on` exactly; off unless set.
pub const ENVIRONMENT: &str = "PAI_EYES_SPEECH_OWN";
/// The model's path, for a test or a lamp run: [`MODEL_FILE`] unless set.
pub const MODEL_ENVIRONMENT: &str = "PAI_EYES_SPEECH_OWN_MODEL";
/// Where the product's eyes models are.
pub const MODEL_FILE: &str = "/opt/pai/eyes/models/silero_vad_16k_op15.onnx";
/// The pinned model's size: the silero-vad 6.3 wheel's
/// `silero_vad/data/silero_vad_16k_op15.onnx` (MIT), `models/speech/SOURCE.md`.
pub const MODEL_BYTES: u64 = 1_250_932;
/// The pinned model's SHA-256. A new pin must also pass the three tests
/// ignored in CI with the new file in `os/.cache/speech/` (against ONNX
/// Runtime, against tract, and the study's gate and bursts), its
/// `tests/fixtures/own_speech/reference.json` made again by
/// `make_reference.py`, and `silero::GRAPH`, the graph's nodes, set to the
/// new file's: `silero` computes the graph it knows, and a file whose
/// graph is another is refused at load.
pub const MODEL_SHA256: &str = "59892301a48e373121ff29ef512598b4e5ff7ebba1a461e05d490fb3c21b354b";
/// The topic the sound is read from.
pub const TOPIC: &str = "mic2/audio";
/// The sound's rate: the topic's and the model's.
pub const RATE: u32 = 16_000;
/// A window the model reads: 32 ms.
pub const WINDOW: usize = 512;
/// The samples before a window the model reads with it.
pub const CONTEXT: usize = 64;
/// A window's length.
pub const WINDOW_US: u64 = WINDOW as u64 * 1_000_000 / RATE as u64;
/// A window at or over this probability is speech, toward a span's start.
pub const ON_BAR: f32 = 0.98;
/// Once a span is open, a window at or over this is speech in it.
pub const OFF_BAR: f32 = 0.05;
/// The windows in a row at or over [`ON_BAR`] that open a span: 64 ms.
pub const ONSET_WINDOWS: u32 = 2;
/// How far before its first speech window a span is put to start.
pub const PRE_US: u64 = 96_000;
/// A pause with no window at or over [`OFF_BAR`] this long ends a span;
/// a shorter one is inside it.
pub const HANGOVER_US: u64 = 640_000;
/// How long before the end of its last window at or over [`OFF_BAR`] a span
/// ends: Silero's probability falls after the talk does.
pub const TAIL_BACK_US: u64 = 0;
/// No sound for this long ends an open span and starts the model afresh.
pub const GAP_US: u64 = 200_000;
/// Blocks whose smallest publish delay of the last [`RECENT_BLOCKS`] is this
/// much over the timing's base came after a hole the voice's count does not
/// show (it drops frames without counting them): the timing starts afresh.
pub const HOLE_US: u64 = 60_000;
/// The blocks the hole check looks back over: 0.5 s.
pub const RECENT_BLOCKS: usize = 25;
/// While the lamp itself speaks (`voice/state` speaking) and this long after,
/// no span opens and an open one ends: what is left of its own voice after
/// the echo canceller is not someone at the desk.
pub const OWN_VOICE_TAIL_US: u64 = 300_000;
/// With no look made for this long (the camera closed), the sound is not
/// read at all.
pub const LOOKS_GONE_US: u64 = 5_000_000;
/// How long a span is kept after its end, for the looks to ask about.
pub const KEPT_US: u64 = 10_000_000;
/// The block publish delays kept for the timing: 5 s of 20 ms blocks.
const DELAYS_KEPT: usize = 250;
/// A window quieter than this (its mean square, in dB under full scale) is
/// not given to the model ...
pub const GATE_DBFS: f64 = -50.0;
/// ... unless a window the model read reached this probability ...
pub const GATE_HOLD_BAR: f32 = 0.05;
/// ... within this many windows before it: 640 ms.
pub const GATE_HOLD_WINDOWS: u32 = 20;
// The gate never leaves a window unread inside an open span: a window that
// keeps a span going (at or over OFF_BAR) also starts the gate's hold again
// (GATE_HOLD_BAR is at or under OFF_BAR), and the hold lasts at least as
// long as the pause that ends a span (HANGOVER_US), so the window that
// closes a span is still read. A higher hold bar or a shorter hold would
// leave a span's quiet tail unread and change where it ends.
const _: () = assert!(GATE_HOLD_BAR <= OFF_BAR);
const _: () = assert!(GATE_HOLD_WINDOWS as u64 * WINDOW_US >= HANGOVER_US);
/// The windows of a burst, read back to back: 128 ms, its first window's
/// probability up to 96 ms of sound later (100 ms in 20 ms blocks). In
/// steady talk the newest window read is then at most 124 ms behind the
/// newest block (3 windows waiting and 28 ms not yet in one), and a look
/// framed a block after that block asks about a time up to 144 ms past the
/// newest window read: inside [`GAP_US`]'s 200 ms, so it still reads the
/// line, with 56 ms to spare for the audio's jitter.
pub const BURST_WINDOWS: usize = 4;
/// The microphone topic's blocks: 20 ms.
const BLOCK_US: u64 = 20_000;
/// What the audio's jitter and the thread's waits may add to a burst's lag
/// before a look mid-talk reads no line.
const BURST_MARGIN_US: u64 = 50_000;
// A burst's lag is under its whole length (BURST_WINDOWS - 1 windows
// waiting, and less than a window not yet in one); with a look a block newer
// and the margin it stays within GAP_US. Bursts of 5 (160 + 20 + 50 ms) do
// not build; of 6 the lag alone could be 188 ms, 208 with the block, and
// looks mid-talk would read none.
const _: () = assert!(BURST_WINDOWS as u64 * WINDOW_US + BLOCK_US + BURST_MARGIN_US <= GAP_US);

/// Whether the switch is on: `on` exactly.
pub fn on(value: Option<&str>) -> bool {
    value == Some("on")
}

/// How the detector reads the windows, for its start line: the gate, the
/// bursts, and Silero's network computed here ([`silero`]).
pub fn reading() -> String {
    format!(
        "the speech detector leaves a window under {GATE_DBFS} dBFS unread unless one it read reached {GATE_HOLD_BAR} in the last {} ms, and reads the windows {BURST_WINDOWS} back to back, the first up to {} ms later; Silero's network is computed here, not under tract",
        u64::from(GATE_HOLD_WINDOWS) * WINDOW_US / 1_000,
        (BURST_WINDOWS as u64 - 1) * WINDOW_US / 1_000
    )
}

/// Whether a window is at or over [`GATE_DBFS`]: `10 log10(mean square +
/// 1e-12)`, as the study's `gen_probs.py` measured it. A window's samples are
/// a 16-bit count over 32768, so their squares and sum are exact in f64.
pub fn loud(window: &[f32]) -> bool {
    loud_at(window, GATE_DBFS)
}

/// [`loud`] against `bar_dbfs` in place of [`GATE_DBFS`]: every window but
/// an empty one at `f64::NEG_INFINITY`.
pub fn loud_at(window: &[f32], bar_dbfs: f64) -> bool {
    window_dbfs(window).is_some_and(|dbfs| dbfs >= bar_dbfs)
}

/// A window's level as the gate measures it, `10 log10(mean square +
/// 1e-12)` in dB under full scale; none for an empty one.
pub fn window_dbfs(window: &[f32]) -> Option<f64> {
    if window.is_empty() {
        return None;
    }
    let energy: f64 = window
        .iter()
        .map(|sample| {
            let sample = f64::from(*sample);
            sample * sample
        })
        .sum();
    Some(10.0 * (energy / window.len() as f64 + 1e-12).log10())
}

/// The energy gate's memory: windows since the last one the model read at
/// or over [`GATE_HOLD_BAR`], none after a break.
#[derive(Debug)]
struct Gate {
    since: u32,
}

impl Default for Gate {
    fn default() -> Self {
        Self { since: u32::MAX }
    }
}

impl Gate {
    /// Whether the model reads `window`: in the hold, or at or over
    /// `bar_dbfs` ([`GATE_DBFS`] in pai-eyes).
    fn reads(&self, window: &[f32], bar_dbfs: f64) -> bool {
        self.since < GATE_HOLD_WINDOWS || loud_at(window, bar_dbfs)
    }

    /// The model read a window at `probability`.
    fn read(&mut self, probability: f32) {
        self.since = if probability >= GATE_HOLD_BAR {
            0
        } else {
            self.since.saturating_add(1)
        };
    }

    /// A window was left unread.
    fn passed(&mut self) {
        self.since = self.since.saturating_add(1);
    }
}

/// The model's path: [`MODEL_ENVIRONMENT`] if set, else [`MODEL_FILE`].
pub fn model_path() -> PathBuf {
    model_path_from(pai_env::var_os(MODEL_ENVIRONMENT))
}

/// [`model_path`] from the variable's value.
pub fn model_path_from(value: Option<std::ffi::OsString>) -> PathBuf {
    value
        .filter(|path| !path.is_empty())
        .map_or_else(|| PathBuf::from(MODEL_FILE), PathBuf::from)
}

/// A speech probability for each window, in order: the model, or a test's.
pub trait Probability {
    /// The probability that `window` ([`WINDOW`] samples, -1 to 1) is speech.
    fn probability(&mut self, window: &[f32]) -> Result<f32>;
    /// `window` was left unread by the gate ([`loud`]): what the model
    /// carries stays as it was, save that the next window follows this one.
    fn skip(&mut self, window: &[f32]);
    /// Forget what came before: the next window follows nothing.
    fn reset(&mut self);
}

// The network takes a window and the context before it.
const _: () = assert!(CONTEXT + WINDOW == silero::INPUT);

/// Silero VAD, its state carried from window to window: the network
/// computed here in plain Rust ([`silero`]) from the pinned file's numbers.
pub struct Vad {
    net: Arc<silero::Net>,
    state: silero::State,
    context: [f32; CONTEXT],
    input: [f32; CONTEXT + WINDOW],
    work: silero::Work,
}

impl Vad {
    /// Loads the model at `path`, its exact pinned bytes checked before the
    /// ONNX parser sees them.
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        if file.metadata()?.len() != MODEL_BYTES {
            return Err(format!("{} has an unexpected size", path.display()).into());
        }
        let mut bytes = Vec::with_capacity(MODEL_BYTES as usize);
        file.take(MODEL_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != MODEL_BYTES {
            return Err(format!("{} changed while it was read", path.display()).into());
        }
        let digest = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if digest != MODEL_SHA256 {
            return Err(format!("{} does not match the pinned SHA256", path.display()).into());
        }
        Ok(Self::with_net(Arc::new(silero::Net::from_onnx(&bytes)?)))
    }

    /// A detector on `net`, started afresh.
    pub fn with_net(net: Arc<silero::Net>) -> Self {
        Self {
            net,
            state: silero::State::default(),
            context: [0.0; CONTEXT],
            input: [0.0; CONTEXT + WINDOW],
            work: silero::Work::default(),
        }
    }
}

impl Probability for Vad {
    fn probability(&mut self, window: &[f32]) -> Result<f32> {
        if window.len() != WINDOW {
            return Err(format!("a window is {WINDOW} samples, not {}", window.len()).into());
        }
        self.input[..CONTEXT].copy_from_slice(&self.context);
        self.input[CONTEXT..].copy_from_slice(window);
        let probability = self.net.step(&self.input, &mut self.state, &mut self.work);
        self.context.copy_from_slice(&window[WINDOW - CONTEXT..]);
        Ok(probability)
    }

    /// The state is kept; the context moves on to the window's last
    /// [`CONTEXT`] samples, the sound before the next window.
    fn skip(&mut self, window: &[f32]) {
        if let Some(tail) = window.len().checked_sub(CONTEXT) {
            self.context.copy_from_slice(&window[tail..]);
        }
    }

    fn reset(&mut self) {
        self.state = silero::State::default();
        self.context = [0.0; CONTEXT];
    }
}

/// The spans' rules, one window at a time ([`ON_BAR`], [`OFF_BAR`],
/// [`ONSET_WINDOWS`], [`PRE_US`], [`HANGOVER_US`], [`TAIL_BACK_US`]). The tuning's Python
/// mirror is `smooth()` in lamp-vision-evals
/// `data/attention-own-vad-20261209/scripts/vad_common.py`.
#[derive(Debug)]
pub struct Smoother {
    /// Windows in a row at or over the on bar, while no span is open, and
    /// the first one's start.
    run: u32,
    run_from_us: u64,
    /// The open span's start.
    open_from_us: Option<u64>,
    /// The end of the open span's last window at or over the off bar.
    voiced_until_us: u64,
    /// Where reading began again after the last break: no span starts
    /// before it, its pre-roll included (the sound before it was not read,
    /// or was the lamp's own).
    floor_us: u64,
    /// The next window read is the first after a break.
    floor_pending: bool,
}

impl Default for Smoother {
    /// Before any window is read, the first one read is the floor: no span
    /// starts before the stream does.
    fn default() -> Self {
        Self {
            run: 0,
            run_from_us: 0,
            open_from_us: None,
            voiced_until_us: 0,
            floor_us: 0,
            floor_pending: true,
        }
    }
}

impl Smoother {
    /// One window's probability, the window starting at `start_us`. The
    /// spans change in `spans`.
    pub fn push(&mut self, probability: f32, start_us: u64, spans: &mut Spans) {
        let end_us = start_us + WINDOW_US;
        spans.listened(start_us, end_us);
        if self.floor_pending {
            self.floor_pending = false;
            self.floor_us = start_us;
        }
        match self.open_from_us {
            None if probability >= ON_BAR => {
                if self.run == 0 {
                    self.run_from_us = start_us;
                }
                self.run += 1;
                if self.run >= ONSET_WINDOWS {
                    let from = self
                        .run_from_us
                        .saturating_sub(PRE_US)
                        .max(spans.last_end_us())
                        .max(self.floor_us);
                    self.open_from_us = Some(from);
                    self.voiced_until_us = end_us;
                    spans.open(from, end_us.saturating_sub(TAIL_BACK_US));
                }
            }
            None => self.run = 0,
            Some(_) if probability >= OFF_BAR => {
                self.voiced_until_us = end_us;
                spans.voiced(end_us.saturating_sub(TAIL_BACK_US));
            }
            Some(from) => {
                spans.paused();
                if end_us.saturating_sub(self.voiced_until_us) >= HANGOVER_US {
                    spans.close(
                        from,
                        self.voiced_until_us.saturating_sub(TAIL_BACK_US),
                        end_us,
                    );
                    self.open_from_us = None;
                    self.run = 0;
                }
            }
        }
    }

    /// The sound broke at `last_us` (the last window's end): an open span
    /// ends as it would, its tail cut to what was heard, and the next window
    /// starts afresh.
    pub fn broke(&mut self, last_us: u64, spans: &mut Spans) {
        if let Some(from) = self.open_from_us.take() {
            let end = self
                .voiced_until_us
                .saturating_sub(TAIL_BACK_US)
                .min(last_us.max(from));
            spans.close(from, end, last_us);
        }
        spans.read = None;
        self.run = 0;
    }
}

/// What the eyes' own ears say of the moment a look was taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Heard {
    /// Somebody was speaking: in a line that began then.
    Line(u64),
    /// They listened, and nobody spoke.
    Nobody,
    /// They weren't listening, so nobody can say: the lamp itself spoke, the
    /// sound was gone (a mute, `pai-sound` begun again), or there is no
    /// detector.
    #[default]
    NotListening,
}

impl Heard {
    /// Where the line began, in one.
    pub fn line(self) -> Option<u64> {
        match self {
            Self::Line(began) => Some(began),
            Self::Nobody | Self::NotListening => None,
        }
    }

    /// In a line that began then, or nobody heard.
    #[cfg(test)]
    pub(crate) fn listening(line: Option<u64>) -> Self {
        line.map_or(Self::Nobody, Self::Line)
    }
}

/// The spans of the last [`KEPT_US`], for the looks to ask about.
#[derive(Debug, Default, Clone)]
pub struct Spans {
    /// The sound read without a break until now: from its first window's
    /// start to its last one's end. None since the last break.
    read: Option<(u64, u64)>,
    closed: VecDeque<(u64, u64)>,
    open_from_us: Option<u64>,
    /// The open span's end so far: its last speech window's end less the tail.
    open_until_us: u64,
    /// Whether the open span's newest window was speech: the talk goes on.
    ongoing: bool,
    /// Spans opened since start, for the journal.
    pub opened: u64,
}

impl Spans {
    /// The last span's end, 0 before any ended.
    pub fn last_end_us(&self) -> u64 {
        self.closed.back().map_or(0, |(_, end)| *end)
    }

    /// The spans kept that have ended, oldest first, each its start and
    /// end. One block can end more than one (a burst read at a break).
    pub fn closed(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.closed.iter().copied()
    }

    /// The open span's start, if one is open.
    pub fn open_from_us(&self) -> Option<u64> {
        self.open_from_us
    }

    /// A window was read, whatever was in it.
    fn listened(&mut self, from_us: u64, until_us: u64) {
        let (_, until) = self.read.get_or_insert((from_us, until_us));
        *until = until_us;
    }

    fn open(&mut self, from_us: u64, until_us: u64) {
        self.open_from_us = Some(from_us);
        self.open_until_us = until_us;
        self.ongoing = true;
        self.opened += 1;
    }

    fn voiced(&mut self, until_us: u64) {
        self.open_until_us = self.open_until_us.max(until_us);
        self.ongoing = true;
    }

    fn paused(&mut self) {
        self.ongoing = false;
    }

    /// The open span ends at `end_us`; one that would end at or before its
    /// start is dropped.
    fn close(&mut self, from_us: u64, end_us: u64, now_us: u64) {
        self.open_from_us = None;
        self.ongoing = false;
        if end_us > from_us {
            self.closed.push_back((from_us, end_us));
        }
        while self
            .closed
            .front()
            .is_some_and(|(_, end)| end + KEPT_US < now_us)
        {
            self.closed.pop_front();
        }
    }

    /// The open span's start, if it covers `at_us`: from its start to its
    /// last speech window's end less the tail, and while its newest window
    /// is speech, up to [`GAP_US`] past that window's end too (the talk goes
    /// on as the look asks; a look in a pause reads no line until the talk
    /// comes back). With no sound for [`GAP_US`] the detector's thread ends
    /// the span itself ([`Feed::quiet_since`]); bounded here as well, a
    /// thread that died outside the lock leaves no span covering every later
    /// look until the eyes restart (#10076's HOLD P3).
    fn open_at(&self, at_us: u64) -> Option<u64> {
        // Going on, the newest window was speech, so `open_until_us` is its
        // end less the tail.
        let going_on_until = self.open_until_us + TAIL_BACK_US + GAP_US;
        self.open_from_us.filter(|from| {
            *from <= at_us
                && (at_us < self.open_until_us || (self.ongoing && at_us <= going_on_until))
        })
    }

    /// The start of the span that covers `at_us`, if one does: the open one
    /// (`Spans::open_at`) or one kept.
    pub fn span_at(&self, at_us: u64) -> Option<u64> {
        self.open_at(at_us).or_else(|| {
            self.closed
                .iter()
                .find(|(from, end)| *from <= at_us && at_us < *end)
                .map(|(from, _)| *from)
        })
    }

    /// What was heard at `at_us`. The looks come a little before the sound of
    /// their moment is read: up to [`GAP_US`] past the last window read it
    /// goes on as it was, as an open span does ([`Spans::open_at`]).
    pub fn heard_at(&self, at_us: u64) -> Heard {
        if let Some(began) = self.span_at(at_us) {
            return Heard::Line(began);
        }
        match self.read {
            Some((from, until)) if (from..=until + GAP_US).contains(&at_us) => Heard::Nobody,
            _ => Heard::NotListening,
        }
    }

    /// Whether a span is open now.
    pub fn is_open(&self) -> bool {
        self.open_from_us.is_some()
    }
}

/// The spans as the detector's thread keeps them, for the looks, when the
/// last look was made, and where Light-ASD's MFCCs go once the read is
/// given them ([`Shared::send_mfcc_to`]).
#[derive(Clone, Debug, Default)]
pub struct Shared(
    Arc<Mutex<Spans>>,
    Arc<std::sync::atomic::AtomicU64>,
    Arc<std::sync::OnceLock<crate::asd::mfcc::Target>>,
);

impl Shared {
    /// From the next block on, the detector's thread makes Light-ASD's MFCCs
    /// of the blocks it takes into `target` while it is open and looks are
    /// made ([`Shared::mfcc_target`], [`crate::asd::mfcc`]). Once; whether
    /// this call gave it.
    pub fn send_mfcc_to(&self, target: crate::asd::mfcc::Target) -> bool {
        self.2.set(target).is_ok()
    }

    /// Where Light-ASD's MFCCs go at `now_us`, if anywhere: the read's ring
    /// once given, while it is open (the camera open, seeing permitted) and
    /// looks are made ([`Shared::looking`]).
    pub fn mfcc_target(&self, now_us: u64) -> Option<&crate::asd::mfcc::Target> {
        self.2
            .get()
            .filter(|target| target.is_open() && self.looking(now_us))
    }

    /// A look was made at `now_us`.
    pub fn looked(&self, now_us: u64) {
        self.1.store(now_us, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether a look was made within [`LOOKS_GONE_US`] of `now_us` (none
    /// yet: no).
    pub fn looking(&self, now_us: u64) -> bool {
        let last = self.1.load(std::sync::atomic::Ordering::Relaxed);
        last > 0 && now_us.saturating_sub(last) < LOOKS_GONE_US
    }

    /// [`Spans::heard_at`] now, and since when they have listened without a break: 0 where they don't.
    pub fn heard_since(&self, at_us: u64) -> (Heard, u64) {
        let since = |spans: &Spans| spans.read.map_or(0, |(from, _)| from);
        self.with(|spans| (spans.heard_at(at_us), since(spans)))
            .unwrap_or_default()
    }

    /// What was heard as a look was taken ([`Spans::heard_at`]): a look made at
    /// `now_us` on the frame taken at `look_us`. The detector is told of it, as
    /// it reads the sound only while looks are made.
    pub fn heard_at_look(&self, look_us: u64, now_us: u64) -> Heard {
        self.looked(now_us);
        self.with(|spans| spans.heard_at(look_us))
            .unwrap_or_default()
    }

    fn with<T>(&self, f: impl FnOnce(&mut Spans) -> T) -> Option<T> {
        self.0.lock().ok().map(|mut spans| f(&mut spans))
    }
}

/// Where a [`Feed`] changes the spans: [`Spans`] itself (a test or the WAV
/// example), or the detector's behind the lock the looks read them under
/// ([`Shared`]), taken for each change alone, never across a model call, so
/// a look waits for no window, a burst's included.
pub trait SpansAt {
    /// `change` on the spans; `None` if they cannot be had (a poisoned lock).
    fn at<T>(&mut self, change: impl FnOnce(&mut Spans) -> T) -> Option<T>;
}

impl SpansAt for Spans {
    fn at<T>(&mut self, change: impl FnOnce(&mut Spans) -> T) -> Option<T> {
        Some(change(self))
    }
}

impl SpansAt for &Shared {
    fn at<T>(&mut self, change: impl FnOnce(&mut Spans) -> T) -> Option<T> {
        self.with(change)
    }
}

/// Blocks of sound in, windows to the model, spans out: the detector's
/// thread's work, without the bus, so a test can give it blocks.
pub struct Feed<P: Probability> {
    model: P,
    smoother: Smoother,
    /// Samples not yet read: the whole windows waiting for their burst,
    /// each one's start in `ready`, then those not yet in a window, the
    /// first of them at `partial_from_us`.
    samples: Vec<f32>,
    ready: VecDeque<u64>,
    partial_from_us: u64,
    last_sequence: Option<u64>,
    /// The first block of this run of the voice's sequence, and its time.
    first_block: Option<u64>,
    delays: VecDeque<i64>,
    /// The last [`RECENT_BLOCKS`] delays, for a hole the count does not show.
    recent: VecDeque<i64>,
    /// The end of the last window read.
    last_window_end_us: Option<u64>,
    /// The gate's memory, and its bar: [`GATE_DBFS`] save in an offline
    /// check ([`Feed::with_gate_dbfs`]).
    gate: Gate,
    gate_dbfs: f64,
    /// For the journal: windows read (the gate's unread ones too), and the
    /// time they took.
    pub windows: u64,
    pub spent: Duration,
    pub breaks: u64,
    pub failed: u64,
    pub holes: u64,
    /// For the journal: windows the gate left unread and the time they
    /// took (in `windows` and `spent` too), bursts read, and windows read
    /// whose spans could not be had (a poisoned lock: a look panicked).
    pub skipped: u64,
    pub skipped_spent: Duration,
    pub bursts: u64,
    pub lost: u64,
}

impl<P: Probability> Feed<P> {
    /// The gate in force, the windows read in bursts of
    /// [`BURST_WINDOWS`].
    pub fn new(model: P) -> Self {
        Self {
            model,
            smoother: Smoother::default(),
            samples: Vec::with_capacity((BURST_WINDOWS + 1) * WINDOW),
            ready: VecDeque::with_capacity(BURST_WINDOWS),
            partial_from_us: 0,
            last_sequence: None,
            first_block: None,
            delays: VecDeque::with_capacity(DELAYS_KEPT),
            recent: VecDeque::with_capacity(RECENT_BLOCKS),
            last_window_end_us: None,
            gate: Gate::default(),
            gate_dbfs: GATE_DBFS,
            windows: 0,
            spent: Duration::ZERO,
            breaks: 0,
            failed: 0,
            holes: 0,
            skipped: 0,
            skipped_spent: Duration::ZERO,
            bursts: 0,
            lost: 0,
        }
    }

    /// The gate's bar at `dbfs` in place of [`GATE_DBFS`], for an offline
    /// check only (the `own_speech_sweep` example): `f64::NEG_INFINITY`
    /// gives every window to the model, as pai-eyes read them before
    /// #10240. pai-eyes itself never calls it.
    pub fn with_gate_dbfs(mut self, dbfs: f64) -> Self {
        self.gate_dbfs = dbfs;
        self
    }

    /// The sound broke: the whole windows still waiting for their burst
    /// are read first, as they would have been one at a time; then
    /// whatever was open ends, and the model starts afresh.
    ///
    /// The blocks' timing starts over too: after a mute or sleep the next
    /// block's count may follow the last one's though much time has passed.
    pub fn broke(&mut self, spans: &mut impl SpansAt) {
        if self.flush(spans) {
            self.afresh(spans);
        }
    }

    /// Reads the whole windows still waiting for their burst, as at the end
    /// of a file. False if the model failed, which starts it afresh.
    pub fn flush(&mut self, spans: &mut impl SpansAt) -> bool {
        let waiting = self.ready.len();
        waiting == 0 || self.read_windows(waiting, spans)
    }

    /// Whatever was open ends, and the model starts afresh; nothing waiting
    /// is read.
    fn afresh(&mut self, spans: &mut impl SpansAt) {
        if let Some(last) = self.last_window_end_us.take() {
            let smoother = &mut self.smoother;
            spans.at(|spans| smoother.broke(last, spans));
            self.breaks += 1;
        }
        // Whatever comes next starts no span before itself.
        self.smoother.floor_pending = true;
        self.model.reset();
        self.gate = Gate::default();
        self.samples.clear();
        self.ready.clear();
        self.last_sequence = None;
        self.first_block = None;
        self.delays.clear();
        self.recent.clear();
    }

    /// The voice began again: as a break.
    pub fn restarted(&mut self, spans: &mut impl SpansAt) {
        self.broke(spans);
    }

    /// One block: its samples, the voice's sequence for it, when it was
    /// published (`at_us`, the monotonic clock) and whether the bus lost any
    /// before it (`gap`).
    pub fn block(
        &mut self,
        pcm: &[i16],
        sequence: u64,
        at_us: u64,
        gap: bool,
        spans: &mut impl SpansAt,
    ) {
        if pcm.is_empty() {
            return;
        }
        if gap || self.last_sequence.is_some_and(|last| sequence != last + 1) {
            self.broke(spans);
        }
        self.last_sequence = Some(sequence);
        // Each block's start: its count after the first, from the smallest
        // publish delay of the last 5 s (the publishing's jitter taken out).
        let block_us = pcm.len() as u64 * 1_000_000 / u64::from(RATE);
        let first = *self.first_block.get_or_insert(sequence);
        let count = sequence.saturating_sub(first);
        let nominal_end = (count + 1) * block_us;
        let delay = at_us as i64 - nominal_end as i64;
        if self.recent.len() == RECENT_BLOCKS {
            self.recent.pop_front();
        }
        self.recent.push_back(delay);
        // Every block of the last 0.5 s came late by HOLE_US or more against
        // the base: sound was dropped without a count, and what follows is
        // not where the count puts it. Start afresh from this block.
        if self.recent.len() == RECENT_BLOCKS
            && let Some(base) = self.delays.iter().copied().min()
            && self.recent.iter().copied().min().unwrap_or(0) > base + HOLE_US as i64
        {
            self.broke(spans);
            self.holes += 1;
            return self.block(pcm, sequence, at_us, false, spans);
        }
        if self.delays.len() == DELAYS_KEPT {
            self.delays.pop_front();
        }
        self.delays.push_back(delay);
        let base = self.delays.iter().copied().min().unwrap_or(0);
        let start_us = (base + (count * block_us) as i64).max(0) as u64;
        // The samples not yet in a window are timed from the block they
        // began in, and each whole window takes its time as it is made, as
        // one at a time: a window's time never depends on the burst, though
        // the timing's base moves.
        let mut partial = self.samples.len() - self.ready.len() * WINDOW;
        if partial == 0 {
            self.partial_from_us = start_us;
        }
        self.samples
            .extend(pcm.iter().map(|sample| f32::from(*sample) / 32_768.0));
        partial += pcm.len();
        while partial >= WINDOW {
            self.ready.push_back(self.partial_from_us);
            self.partial_from_us += WINDOW_US;
            partial -= WINDOW;
        }
        // The windows wait for a burst's worth and are read back to back,
        // each into the smoother at its own time.
        while self.ready.len() >= BURST_WINDOWS {
            if !self.read_windows(BURST_WINDOWS, spans) {
                return;
            }
            self.bursts += 1;
        }
    }

    /// Reads the first `count` whole windows waiting, in order, each into
    /// the smoother, the spans taken for each push alone ([`SpansAt`]), so
    /// the model runs with them free. A push the spans cannot take (a
    /// poisoned lock) is counted in `lost`. False if the model failed: then
    /// the model starts afresh and what was waiting is let go.
    fn read_windows(&mut self, count: usize, spans: &mut impl SpansAt) -> bool {
        for _ in 0..count {
            let Some(window_us) = self.ready.pop_front() else {
                break;
            };
            let began = Instant::now();
            match self.window() {
                Ok((probability, read)) => {
                    let took = began.elapsed();
                    self.spent += took;
                    self.windows += 1;
                    if !read {
                        self.skipped += 1;
                        self.skipped_spent += took;
                    }
                    let smoother = &mut self.smoother;
                    if spans
                        .at(|spans| smoother.push(probability, window_us, spans))
                        .is_none()
                    {
                        self.lost += 1;
                    }
                    self.last_window_end_us = Some(window_us + WINDOW_US);
                }
                Err(_) => {
                    self.failed += 1;
                    self.afresh(spans);
                    return false;
                }
            }
            self.samples.drain(..WINDOW);
        }
        true
    }

    /// The first waiting window's probability, and whether the model read
    /// it: a window under [`GATE_DBFS`] outside the gate's hold is 0 unread,
    /// the model's state kept and its context moved on.
    fn window(&mut self) -> Result<(f32, bool)> {
        let window = &self.samples[..WINDOW];
        if !self.gate.reads(window, self.gate_dbfs) {
            self.model.skip(window);
            self.gate.passed();
            return Ok((0.0, false));
        }
        let probability = self.model.probability(window)?;
        self.gate.read(probability);
        Ok((probability, true))
    }

    /// One block as the detector's thread takes it: with `held` (no look
    /// made for [`LOOKS_GONE_US`], or the lamp speaking) it is not read and
    /// an open span ends; otherwise as [`Feed::block`], after a restart if
    /// the voice began again. Whether it was read.
    #[allow(clippy::too_many_arguments)]
    pub fn take(
        &mut self,
        pcm: &[i16],
        sequence: u64,
        at_us: u64,
        gap: bool,
        restarted: bool,
        held: bool,
        spans: &mut impl SpansAt,
    ) -> bool {
        if held {
            self.broke(spans);
            return false;
        }
        if restarted {
            self.restarted(spans);
        }
        self.block(pcm, sequence, at_us, gap, spans);
        true
    }

    /// No sound has come since `now_us - GAP_US` or longer: the sound broke,
    /// once for any block since the last break, a window read or not.
    pub fn quiet_since(&mut self, last_block_us: u64, now_us: u64, spans: &mut impl SpansAt) {
        if now_us.saturating_sub(last_block_us) >= GAP_US
            && (self.first_block.is_some() || self.last_window_end_us.is_some())
        {
            self.broke(spans);
        }
    }
}

/// A `voice/state` older than this says nothing: the voice says it once a
/// second.
pub const VOICE_FRESH_US: u64 = 3_000_000;

/// Whether the lamp itself is speaking, or stopped less than
/// [`OWN_VOICE_TAIL_US`] ago, by `voice/state` (fresh within
/// [`VOICE_FRESH_US`]), read at most every 100 ms.
struct OwnVoice {
    bus: Option<pai_bus::Bus>,
    read_at_us: u64,
    speaking_until_us: u64,
}

impl OwnVoice {
    fn held(&mut self, now_us: u64) -> bool {
        if now_us.saturating_sub(self.read_at_us) >= 100_000 {
            self.read_at_us = now_us;
            let speaking = self
                .bus
                .as_ref()
                .and_then(|bus| bus.latest(pai_msgs::VoiceState::TOPIC).ok().flatten())
                .filter(|message| now_us.saturating_sub(message.header.at_us) < VOICE_FRESH_US)
                .and_then(|message| message.parse::<pai_msgs::VoiceState>().ok())
                .is_some_and(|state| state.state == pai_msgs::Voice::Speaking);
            self.heard(speaking, now_us);
        }
        now_us < self.speaking_until_us
    }

    /// `voice/state` read at `now_us`: speaking holds the sound unread until
    /// [`OWN_VOICE_TAIL_US`] after.
    fn heard(&mut self, speaking: bool, now_us: u64) {
        if speaking {
            self.speaking_until_us = now_us + OWN_VOICE_TAIL_US;
        }
    }
}

/// Whether the sound is to be left unread now: no look made for
/// [`LOOKS_GONE_US`] (the camera closed), or the lamp speaking itself.
fn held_now(spans: &Shared, voice: &mut OwnVoice, now_us: u64) -> bool {
    !spans.looking(now_us) || voice.held(now_us)
}

/// One `mic2/audio` message as the detector's thread takes it.
#[derive(Clone, Copy, Debug)]
struct Block<'a> {
    /// The voice began again (`publisher_restarted`).
    restarted: bool,
    /// The bus lost some before it.
    gap: bool,
    /// Its publish stamp, as the bus gave it.
    stamp_us: u64,
    /// Its count and samples; `None` when it is not the detector's sound
    /// (refused).
    sound: Option<(u64, &'a [i16])>,
}

/// What became of one message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Took {
    /// Not the detector's sound.
    Refused,
    /// Read by the detector.
    Read,
    /// Held unread (no look, or the lamp speaking), or the spans could not
    /// be had.
    Held,
}

/// The detector's thread's work on one message at `now_us`. First
/// Light-ASD's sound ([`crate::asd::mfcc`]), before anything asks
/// whether the detector is held: while the read's ring is open (the camera
/// open, seeing permitted) and looks are made ([`Shared::mfcc_target`]),
/// a voice that restarted starts its timing over, whether or not its block
/// is refused (as the stand-in did before splitting it), and every block of
/// the detector's sound goes in, the lamp speaking too, timed by its own
/// stamp, unclamped (as the stand-in timed it); otherwise its framing and
/// timing are let go ([`Filler::close`]). Then the detector's own read as
/// before: `held` asked only of a block of its sound, its time the stamp no
/// later than `now_us`. The spans' lock is taken for each change alone
/// ([`SpansAt`]), so the looks never wait for the model. Spans that cannot
/// be had (a poisoned lock) leave the block unread, as held.
///
/// [`Filler::close`]: crate::asd::mfcc::Filler::close
fn take<P: Probability>(
    feed: &mut Feed<P>,
    mfcc: &mut Option<crate::asd::mfcc::Filler>,
    spans: &Shared,
    block: &Block<'_>,
    now_us: u64,
    held: impl FnOnce() -> bool,
) -> Took {
    if let Some(target) = spans.mfcc_target(now_us) {
        let filler = mfcc.get_or_insert_with(crate::asd::mfcc::Filler::new);
        if block.restarted {
            filler.restarted();
        }
        if let Some((sequence, pcm)) = block.sound {
            filler.block(pcm, sequence, block.stamp_us, block.gap, target);
        }
    } else if let Some(filler) = mfcc.as_mut() {
        filler.close();
    }
    let Some((sequence, pcm)) = block.sound else {
        return Took::Refused;
    };
    let resting = held();
    let at_us = block.stamp_us.min(now_us);
    if spans.0.is_poisoned() {
        return Took::Held;
    }
    let read = feed.take(
        pcm,
        sequence,
        at_us,
        block.gap,
        block.restarted,
        resting,
        &mut &*spans,
    );
    if read { Took::Read } else { Took::Held }
}

/// The minute line's end: the windows the gate left unread, those the
/// model read and its mean time a window (the line's own mean counts the
/// unread windows too), the bursts, the time of all windows, and windows
/// whose spans could not be had.
pub fn reading_words<P: Probability>(feed: &Feed<P>) -> String {
    let read = feed.windows.saturating_sub(feed.skipped);
    let read_ms = if read == 0 {
        0.0
    } else {
        feed.spent.saturating_sub(feed.skipped_spent).as_secs_f64() * 1_000.0 / read as f64
    };
    format!(
        "; {} windows left unread by the gate, {read} read by the model at {read_ms:.3} ms each, {} bursts of {BURST_WINDOWS}, {:.1} ms for all windows, {} lost to a poisoned lock",
        feed.skipped,
        feed.bursts,
        feed.spent.as_secs_f64() * 1_000.0,
        feed.lost
    )
}

/// Starts the detector: loads the model at `model` and subscribes to
/// [`TOPIC`] before it returns, so a missing model or bus is said at start,
/// then reads the sound on a thread of its own: only while looks are made
/// ([`Shared::looked`]) and the lamp is not speaking itself; otherwise each
/// block is dropped unread and an open span ends.
pub fn start(model: &Path) -> Result<Shared> {
    let vad = Vad::load(model)?;
    let bus = pai_bus::Bus::from_environment()?;
    let mut audio = bus.subscribe_typed(TOPIC, "eyes_speech", pai_msgs::Audio::TYPE)?;
    let mut own_voice = OwnVoice {
        bus: Some(bus),
        read_at_us: 0,
        speaking_until_us: 0,
    };
    let shared = Shared::default();
    let spans = shared.clone();
    std::thread::Builder::new()
        .name("eyes-speech".into())
        .spawn(move || {
            let mut feed = Feed::new(vad);
            let mut last_block_us = 0u64;
            let mut said = Instant::now();
            let (mut blocks, mut refused, mut unread, mut held) = (0u64, 0u64, 0u64, 0u64);
            // Light-ASD's sound: made once the read is given
            // ([`Shared::send_mfcc_to`]), none before.
            let mut mfcc: Option<crate::asd::mfcc::Filler> = None;
            loop {
                let received = audio.recv(Duration::from_millis(50));
                // Taken after the wait, so a block is never stamped early.
                let now_us = pai_ipc::monotonic_us();
                match received {
                    Ok(Some(message)) => {
                        // The detector's sound only: refused otherwise.
                        let sound = pai_msgs::Audio::split(&message.payload)
                            .ok()
                            .filter(|(head, _)| {
                                head.sample_rate == RATE
                                    && head.channels == 1
                                    && head.sample_format == pai_msgs::Audio::S16LE
                            })
                            .map(|(head, bytes)| {
                                let pcm: Vec<i16> = bytes
                                    .chunks_exact(2)
                                    .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
                                    .collect();
                                (head.sequence, pcm)
                            });
                        let block = Block {
                            restarted: message.publisher_restarted,
                            gap: message.gap > 0,
                            stamp_us: message.header.at_us,
                            sound: sound.as_ref().map(|(sequence, pcm)| (*sequence, pcm.as_slice())),
                        };
                        match take(&mut feed, &mut mfcc, &spans, &block, now_us, || {
                            held_now(&spans, &mut own_voice, now_us)
                        }) {
                            Took::Refused => refused += 1,
                            Took::Read => {
                                last_block_us = now_us;
                                blocks += 1;
                            }
                            Took::Held => held += 1,
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        // Said once; then counted in the minute's line.
                        if unread == 0 {
                            eprintln!("pai-eyes: {ENVIRONMENT}: {TOPIC} could not be read ({error})");
                        }
                        unread += 1;
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
                let now_us = pai_ipc::monotonic_us();
                // The lock taken for each change alone, as in [`take`].
                feed.quiet_since(last_block_us, now_us, &mut &spans);
                if said.elapsed() >= Duration::from_secs(60) {
                    let opened = spans.with(|spans| spans.opened).unwrap_or(0);
                    let mean_ms = if feed.windows == 0 {
                        0.0
                    } else {
                        feed.spent.as_secs_f64() * 1_000.0 / feed.windows as f64
                    };
                    eprintln!(
                        "pai-eyes: {ENVIRONMENT}, last minute: {blocks} blocks read, {held} not (no looks or the lamp speaking), {} windows at {mean_ms:.3} ms each, {opened} spans opened since start, {} breaks, {} holes, {} failed, {refused} refused, {unread} reads failed since start{}",
                        feed.windows,
                        feed.breaks,
                        feed.holes,
                        feed.failed,
                        reading_words(&feed)
                    );
                    (blocks, refused, held) = (0, 0, 0);
                    feed.windows = 0;
                    feed.spent = Duration::ZERO;
                    feed.breaks = 0;
                    feed.holes = 0;
                    feed.failed = 0;
                    feed.skipped = 0;
                    feed.skipped_spent = Duration::ZERO;
                    feed.bursts = 0;
                    feed.lost = 0;
                    if let Some(filler) = mfcc.as_mut() {
                        let mean_us = if filler.blocks == 0 {
                            0.0
                        } else {
                            filler.spent.as_secs_f64() * 1_000_000.0 / filler.blocks as f64
                        };
                        let holes = filler.take_holes();
                        eprintln!(
                            "pai-eyes: the eyes' own MFCCs, last minute: {} blocks made {} MFCC frames for Light-ASD, {mean_us:.1} us a block, {} us at most, {} holes",
                            filler.blocks,
                            filler.made,
                            filler.most.as_micros(),
                            holes
                        );
                        filler.said();
                    }
                    said = Instant::now();
                }
            }
        })?;
    Ok(shared)
}

pub mod silero;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod cost_tests;
