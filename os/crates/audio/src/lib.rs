//! Bounded audio processing for the Lamp microphone process.
//!
//! The caller supplies the speaker's actual accepted PCM as render reference.
//! Provider-generated but unplayed audio must never enter this reference path.
//! Capture and render are independent 10 ms streams. Device discontinuities
//! must be surfaced and the processor reset; they must not be hidden as silence.
use sonora::config::{EchoCanceller, NoiseSuppression};
use sonora::{AudioProcessing, Config, StreamConfig};
use std::io;

#[cfg(target_os = "linux")]
mod alsa_device;
#[cfg(unix)]
pub mod capture;
#[cfg(unix)]
pub mod device;
pub mod drift;
pub mod duplex;
pub mod evidence;
#[cfg(unix)]
pub mod notice;
pub mod ownership;
#[cfg(unix)]
pub mod pcm;
#[cfg(unix)]
mod pcm_types;
pub mod place;
pub mod playout;
pub mod process_wav;
pub mod qualification;
#[cfg(unix)]
pub mod replay;
#[cfg(unix)]
pub mod soft_pcm;
pub mod speaker_check;
pub mod steady;
#[cfg(unix)]
pub mod testing;
pub mod underrun;

pub const CAPTURE_RATE: u32 = 16_000;
pub const RENDER_RATE: u32 = 24_000;
pub const CAPTURE_SAMPLES: usize = 160;
pub const RENDER_SAMPLES: usize = 240;
pub const BLOCK_MS: u32 = 10;

/// How long after the speaker's last sound its echo can still come: the longest delay [`EchoProcessor::capture`] takes, and as
/// much again for the room.
const ECHO_COMES_FOR: u32 = 2 * MAX_DELAY_MS as u32 / BLOCK_MS;
const MAX_DELAY_MS: u16 = 500;

pub type CaptureBlock = [i16; CAPTURE_SAMPLES];
pub type RenderBlock = [i16; RENDER_SAMPLES];
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// How the echo canceller is given the speaker's sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reference {
    /// As the speaker accepted it. The default.
    #[default]
    AsGiven,
    /// Through a [`steady::SteadyReference`], which holds the lamp's echo in
    /// one place as the canceller sees it (docs/steady-reference.md).
    Steady,
}

/// A single microphone worker owns this processor; no shared mutex or network I/O.
pub struct EchoProcessor {
    inner: AudioProcessing,
    observer: evidence::EchoObserver,
    steady: Option<Box<steady::SteadyReference>>,
    noise_suppression: bool,
    /// Whether the canceller keeps its linear output ([`Self::with_linear_output`]).
    export_linear: bool,
    render_input: [f32; RENDER_SAMPLES],
    render_output: [f32; RENDER_SAMPLES],
    capture_input: [f32; CAPTURE_SAMPLES],
    capture_output: [f32; CAPTURE_SAMPLES],
    linear_output: [[f32; CAPTURE_SAMPLES]; 1],
    linear: Option<CaptureBlock>,
    /// The canceller of [`Self::with_over_voice`], and its last block.
    over_voice: Option<Box<AudioProcessing>>,
    over_voice_block: Option<CaptureBlock>,
    /// Blocks since the speaker was last given a sound.
    silent: u32,
}

impl EchoProcessor {
    pub fn new(noise_suppression: bool) -> Self {
        Self::with_reference(noise_suppression, Reference::AsGiven)
    }

    pub fn with_reference(noise_suppression: bool, reference: Reference) -> Self {
        Self {
            inner: Self::build(noise_suppression, false, false),
            observer: evidence::EchoObserver::new(),
            steady: (reference == Reference::Steady).then(Box::default),
            noise_suppression,
            export_linear: false,
            render_input: [0.0; RENDER_SAMPLES],
            render_output: [0.0; RENDER_SAMPLES],
            capture_input: [0.0; CAPTURE_SAMPLES],
            capture_output: [0.0; CAPTURE_SAMPLES],
            linear_output: [[0.0; CAPTURE_SAMPLES]; 1],
            linear: None,
            over_voice: None,
            over_voice_block: None,
            silent: u32::MAX,
        }
    }

    /// Also keep the canceller's linear output for [`Self::linear`]: the
    /// microphone, high-pass filtered, less the echo the canceller's
    /// adaptive filter predicts, before its residual echo suppressor and
    /// before noise suppression. The suppressor takes speech over the lamp
    /// away with the echo; the linear output keeps that speech, and keeps
    /// the echo the filter does not predict. Off by default. On,
    /// [`Self::capture`] returns exactly the blocks it returns off.
    pub fn with_linear_output(mut self) -> Self {
        self.export_linear = true;
        self.reset();
        self
    }

    /// Also clean each block a second way, for [`Self::over_voice`]: by a
    /// canceller that lets a person through as soon as the lamp's own sound
    /// is over in a band. The first one is made for whoever asks "does
    /// anybody speak?", and shuts out short words over the lamp with the echo;
    /// this one is for a listener that knows the word it waits for, and
    /// keeps more of the echo. Off by default. On, [`Self::capture`] returns
    /// exactly the blocks it returns off, and costs a second canceller while
    /// the lamp sounds. With no echo to take out both return the same, so it
    /// rests then, and the first one's blocks are its own.
    pub fn with_over_voice(mut self) -> Self {
        self.over_voice = Some(Box::new(Self::build(self.noise_suppression, false, true)));
        self.reset();
        self
    }

    fn build(
        noise_suppression: bool,
        export_linear: bool,
        keep_voice_over_echo: bool,
    ) -> AudioProcessing {
        AudioProcessing::builder()
            .config(Config {
                echo_canceller: Some(EchoCanceller {
                    export_linear_aec_output: export_linear,
                    keep_voice_over_echo,
                    ..EchoCanceller::default()
                }),
                noise_suppression: noise_suppression.then(NoiseSuppression::default),
                // Do not silently change mic gain or boost background speech.
                ..Config::default()
            })
            .capture_config(StreamConfig::new(CAPTURE_RATE, 1))
            .render_config(StreamConfig::new(RENDER_RATE, 1))
            .build()
    }

    /// Reinitialize after lost reference/capture samples, device reopen or privacy.
    /// Reset is a cold operation and must be recorded as a discontinuity.
    pub fn reset(&mut self) {
        self.inner = Self::build(self.noise_suppression, self.export_linear, false);
        if let Some(over_voice) = self.over_voice.as_deref_mut() {
            *over_voice = Self::build(self.noise_suppression, false, true);
        }
        self.over_voice_block = None;
        self.silent = u32::MAX;
        self.observer.reset();
        if let Some(steady) = self.steady.as_mut() {
            steady.reset();
        }
        self.render_input.fill(0.0);
        self.render_output.fill(0.0);
        self.capture_input.fill(0.0);
        self.capture_output.fill(0.0);
        self.linear_output = [[0.0; CAPTURE_SAMPLES]; 1];
        self.linear = None;
    }

    pub fn render(&mut self, samples: &RenderBlock) -> Result<()> {
        // Whose the sound is, is judged by what the speaker was given, as it was given: a move of the reference would
        // look like a sound that isn't the lamp's.
        self.observer.render(samples);
        let sounds = samples.iter().any(|sample| *sample != 0);
        self.silent = if sounds {
            0
        } else {
            self.silent.saturating_add(1)
        };
        let steadied;
        let samples = match self.steady.as_mut() {
            Some(steady) => {
                steadied = *steady.render(samples);
                &steadied
            }
            None => samples,
        };
        pcm_to_float(samples, &mut self.render_input);
        self.inner
            .process_render_f32(&[&self.render_input], &mut [&mut self.render_output])
            .map_err(|e| io::Error::other(format!("AEC render: {e:?}")))?;
        if self.silent <= ECHO_COMES_FOR
            && let Some(over_voice) = self.over_voice.as_deref_mut()
        {
            over_voice
                .process_render_f32(&[&self.render_input], &mut [&mut self.render_output])
                .map_err(|e| io::Error::other(format!("AEC render: {e:?}")))?;
        }
        Ok(())
    }

    /// The render blocks that follow are read this much faster than the speaker was given them, in millionths
    /// ([`drift::Resampler`]). Only the steady reference asks: through a silence nothing else tells it.
    pub fn read_at(&mut self, ppm: f64) {
        if let Some(steady) = self.steady.as_mut() {
            steady.read_at(ppm);
        }
    }

    /// The queue-derived delay is a hint, not a forced acoustic alignment.
    /// Sonora's default AEC3 uses its internal adaptive delay estimator; the
    /// external hint can seed the render buffer after an internal reset.
    pub fn capture(
        &mut self,
        samples: &CaptureBlock,
        device_delay_ms: u16,
    ) -> Result<CaptureBlock> {
        self.linear = None;
        self.over_voice_block = None;
        if device_delay_ms > MAX_DELAY_MS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("AEC device delay exceeds {MAX_DELAY_MS} ms"),
            )
            .into());
        }
        // With the steady reference, the canceller is handed the speaker's
        // sound that much later, and the delay it is told shrinks to match.
        let device_delay_ms = match self.steady.as_mut() {
            Some(steady) => {
                steady.capture(samples);
                let applied = steady.steadiness().delay_ms.round() as u16;
                device_delay_ms.saturating_sub(applied)
            }
            None => device_delay_ms,
        };
        self.inner
            .set_stream_delay_ms(i32::from(device_delay_ms))
            .map_err(|e| io::Error::other(format!("AEC delay: {e:?}")))?;
        pcm_to_float(samples, &mut self.capture_input);
        self.inner
            .process_capture_f32(&[&self.capture_input], &mut [&mut self.capture_output])
            .map_err(|e| io::Error::other(format!("AEC capture: {e:?}")))?;
        if self.capture_output.iter().any(|sample| !sample.is_finite()) {
            return Err(io::Error::other("AEC returned non-finite audio").into());
        }
        let clean = self.capture_output.map(float_to_pcm);
        self.observer.capture(samples, &clean);
        // Only for `linear`: it never fails the block above.
        if self.export_linear
            && self.inner.linear_aec_output(&mut self.linear_output)
            && self.linear_output[0]
                .iter()
                .all(|sample| sample.is_finite())
        {
            self.linear = Some(self.linear_output[0].map(float_to_pcm));
        }
        if self.silent > ECHO_COMES_FOR {
            self.over_voice_block = self.over_voice.is_some().then_some(clean);
            return Ok(clean);
        }
        // Only for `over_voice`: it never fails the block above.
        if let Some(over_voice) = self.over_voice.as_deref_mut()
            && over_voice
                .set_stream_delay_ms(i32::from(device_delay_ms))
                .is_ok()
            && over_voice
                .process_capture_f32(&[&self.capture_input], &mut [&mut self.capture_output])
                .is_ok()
            && self.capture_output.iter().all(|sample| sample.is_finite())
        {
            self.over_voice_block = Some(self.capture_output.map(float_to_pcm));
        }
        Ok(clean)
    }

    /// The block [`Self::capture`] last returned, cleaned the second way (see
    /// [`Self::with_over_voice`]), in step with it to the sample. `None`
    /// without it, when that call failed, and until a capture has run since
    /// the last reset.
    pub fn over_voice(&self) -> Option<&CaptureBlock> {
        self.over_voice_block.as_ref()
    }

    /// The canceller's linear output for the block [`Self::capture`] last
    /// returned (see [`Self::with_linear_output`]), 160 samples at the
    /// capture rate. It is one 64-sample canceller block (4 ms) behind the
    /// microphone, and one block ahead of the processed output, which the
    /// residual echo suppressor delays by another. `None` without
    /// `with_linear_output`, when that call failed or the canceller gave no
    /// finite linear output, and until a capture has run since the last
    /// reset. Before the canceller has had any render it passes the
    /// microphone through and this is silence.
    pub fn linear(&self) -> Option<&CaptureBlock> {
        self.linear.as_ref()
    }

    /// What the render explains of the capture block just processed, before
    /// and after cancellation. `None` until a capture has run since the last
    /// reset. These are measurements for an admission decision made
    /// elsewhere; see [`evidence`].
    pub fn evidence(&self) -> Option<evidence::EchoEvidence> {
        self.observer.latest()
    }

    /// Whose what is left of the newest block is, if somebody hears speech in it: the lamp's own, as [`duplex::own_or_after`] reads
    /// the evidence, or, where that can't tell, nobody of the lamp's if its sound doesn't reach the microphone
    /// ([`evidence::EchoObserver::unheard`]). None: not known.
    ///
    /// "Not the lamp's" is said only once the newest sound has been looked for in what the speaker was given, at every
    /// delay ([`evidence::EchoObserver::explains_the_newest`]): in the moment its echo moves, the lamp's own voice is
    /// explained by neither place.
    pub fn whose(&self) -> Option<bool> {
        let evidence = self.evidence()?;
        let unheard = || self.observer.unheard().then_some(false);
        let own = duplex::own_or_after(&evidence).or_else(unheard);
        let moved = own == Some(false)
            && duplex::sounding(&evidence)
            && duplex::explained(self.observer.explains_the_newest());
        if moved { Some(true) } else { own }
    }

    /// Cached AEC render-buffer alignment, in milliseconds. Reading it does not
    /// run DSP or enable the optional residual-echo detector. `Some` is not
    /// convergence or echo-free evidence: initial and retained alignment also
    /// have values. A new/reset processor reports `None` until capture runs.
    pub fn internal_alignment_ms(&self) -> Option<i32> {
        self.inner.statistics().delay_ms
    }

    /// What the steady reference is doing, when it was chosen.
    pub fn steadiness(&self) -> Option<steady::Steadiness> {
        self.steady.as_ref().map(|steady| steady.steadiness())
    }
}

fn pcm_to_float<const N: usize>(samples: &[i16; N], output: &mut [f32; N]) {
    for (source, target) in samples.iter().zip(output.iter_mut()) {
        *target = f32::from(*source) / 32768.0;
    }
}

pub fn float_to_pcm(sample: f32) -> i16 {
    // Rust's float-to-int conversion saturates; caller-generated audio is finite.
    (sample.clamp(-1.0, 1.0) * 32768.0).round() as i16
}
