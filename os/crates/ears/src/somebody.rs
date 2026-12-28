//! `ears/somebody` ([`Somebody`]): is there a voice in the sound that came with the call? The
//! model of `ears/classes` hears it a second at a time, and the surest second is the answer. The
//! sound is gone with the answer, and nothing is compared here: whoever asks decides.
use crate::classes::{Frontend, Model, PATCH_HOP, bounds};
use pai_bus::service::{Request, Server};
use pai_msgs::Somebody;
use sha2::{Digest, Sha256};
use std::{io, time::Duration};

/// Keep a quiet line audible to the log-mel frontend. The same short word at
/// half the level can otherwise look like a motor. Aim for -54 dBFS RMS (64
/// in S16), lifting by at most 6 dB. Use one gain before padding so all the
/// patches of a line agree. Leave normal levels and full-scale peaks alone.
fn input_gain(sound: &[i16]) -> f32 {
    let mut power = 0_u64;
    let mut peak = 0_u16;
    for &sample in sound {
        let amplitude = sample.unsigned_abs();
        peak = peak.max(amplitude);
        power += u64::from(amplitude).pow(2);
    }
    if power == 0 {
        return 1.0;
    }
    let rms = (power as f32 / sound.len() as f32).sqrt();
    (64.0 / rms).clamp(1.0, 2.0).min(32768.0 / f32::from(peak))
}

/// The surest second in `sound`: a patch each half second from its begin, and the last one at its
/// end, so that no part is left out. A sound shorter than a patch is heard at its end, in its
/// middle and at its begin, with silence around it: where in the second a short word lies changes
/// what the model makes of it.
pub fn surest(
    frontend: &Frontend,
    sound: &[i16],
    mut score: impl FnMut(&[f32]) -> Result<f32, String>,
) -> Result<f32, String> {
    // Any patch but an era's first one: its samples are all real.
    let patch = bounds(PATCH_HOP);
    let long = patch.end_sample - patch.start_sample;
    let silence = long.saturating_sub(sound.len());
    let mut samples = vec![0.0; silence];
    let scale = input_gain(sound) / 32768.0;
    samples.extend(sound.iter().map(|&x| f32::from(x) * scale));
    samples.resize(samples.len() + silence, 0.0);
    let last = samples.len() - long;
    let step = if silence > 0 {
        silence.div_ceil(2)
    } else {
        bounds(2 * PATCH_HOP).start_sample - patch.start_sample
    };
    let mut most: f32 = 0.0;
    for from in (0..last).step_by(step).chain([last]) {
        let mut features =
            frontend.features(&samples[from..from + long], patch.start_sample, patch)?;
        let sure = score(&features);
        features.fill(0.0);
        most = most.max(sure?);
    }
    samples.fill(0.0);
    Ok(most)
}

/// What was heard of a line that goes on: asked again at its next pause, only what is new is
/// heard, and the answer is [`surest`]'s of the whole line, to the bit. No sound is kept: a
/// digest of what was heard, and the surest of the patches that stay where they are as the line
/// grows (each half second from its begin). The last patch, at its end, is heard anew each time.
#[derive(Default)]
pub struct Lately {
    /// Where the next patch that stays begins.
    next: usize,
    /// How much of the line the patches before it heard, its digest, and the gain they were
    /// heard at: another line, or another gain, and all of it is heard again.
    read: usize,
    digest: [u8; 32],
    gain: f32,
    /// The surest of those patches.
    most: f32,
}

/// [`Lately`], and the opening of the microphones it was heard in.
#[derive(Default)]
pub struct Kept {
    opening: Option<(u64, u64)>,
    lately: Lately,
}

impl Kept {
    /// The microphones are in `opening` now, none while shut: what was heard in another is dropped.
    pub fn opening(&mut self, opening: Option<(u64, u64)>) {
        if opening.is_none() || opening != self.opening {
            self.lately = Lately::default();
        }
        self.opening = opening;
    }
}

fn digest_of(sound: &[i16]) -> [u8; 32] {
    let mut digest = Sha256::new();
    // In blocks: the same digest as two bytes at a time, without a call for each sample.
    let mut bytes = [0u8; 1024];
    for part in sound.chunks(bytes.len() / 2) {
        for (to, sample) in bytes.chunks_exact_mut(2).zip(part) {
            to.copy_from_slice(&sample.to_le_bytes());
        }
        digest.update(&bytes[..part.len() * 2]);
    }
    digest.finalize().into()
}

impl Lately {
    /// [`surest`] of `sound`, the line so far.
    pub fn surest(
        &mut self,
        frontend: &Frontend,
        sound: &[i16],
        mut score: impl FnMut(&[f32]) -> Result<f32, String>,
    ) -> Result<f32, String> {
        let patch = bounds(PATCH_HOP);
        let long = patch.end_sample - patch.start_sample;
        if sound.len() <= long {
            // Silence lies around so short a sound: no patch of it stays where it is.
            *self = Self::default();
            return surest(frontend, sound, score);
        }
        let step = bounds(2 * PATCH_HOP).start_sample - patch.start_sample;
        let last = sound.len() - long;
        let gain = input_gain(sound);
        let goes_on = self.read > 0
            && self.gain == gain
            && self.read <= sound.len()
            && self.next <= last + step
            && digest_of(&sound[..self.read]) == self.digest;
        let (mut from, mut most) = if goes_on {
            (self.next, self.most)
        } else {
            (0, 0.0)
        };
        // An error leaves nothing to go on from.
        *self = Self::default();
        let mut samples = Vec::with_capacity(long);
        let mut heard = |from: usize| -> Result<f32, String> {
            samples.clear();
            let scale = gain / 32768.0;
            samples.extend((sound[from..from + long].iter()).map(|&x| f32::from(x) * scale));
            let mut features = frontend.features(&samples, patch.start_sample, patch)?;
            let sure = score(&features);
            features.fill(0.0);
            samples.fill(0.0);
            sure
        };
        while from < last {
            most = most.max(heard(from)?);
            from += step;
        }
        let end = heard(last)?;
        if from > 0 {
            let read = from - step + long;
            *self = Self {
                next: from,
                read,
                digest: digest_of(&sound[..read]),
                gain,
                most,
            };
        }
        Ok(most.max(end))
    }
}

/// `sure` is absent when there is no model, the microphones are closed, or no whole samples came.
fn answer(
    call: &mut Request,
    frontend: &Frontend,
    model: Option<&Model>,
    kept: &mut Kept,
    opening: Option<(u64, u64)>,
) -> Result<Somebody, String> {
    let nothing = Ok(Somebody { sure: None });
    kept.opening(opening);
    let open = opening.is_some();
    let bytes = call.attachment(pai_bus::attach::MOST_BYTES);
    let (Some(model), true, Ok(Some(mut bytes))) = (model, open, bytes) else {
        return nothing;
    };
    if bytes.is_empty() || bytes.len() % 2 != 0 {
        return nothing;
    }
    let mut sound: Vec<i16> = bytes
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    bytes.fill(0);
    let sure = kept
        .lately
        .surest(frontend, &sound, |features| model.somebody(features));
    sound.fill(0);
    sure.map(|sure| Somebody { sure: Some(sure) })
}

/// Answers one call, if one comes within `wait`. `open`: which opening the microphones are in,
/// now; none while shut. It is looked at each time round too, so what is kept goes with a shut
/// and not only at the next call.
pub fn serve_one(
    server: &mut Server,
    frontend: &Frontend,
    model: Option<&Model>,
    kept: &mut Kept,
    open: impl Fn() -> Option<(u64, u64)>,
    wait: Duration,
) -> io::Result<()> {
    kept.opening(open());
    let Some(mut call) = server.recv(wait)? else {
        return Ok(());
    };
    let result = answer(&mut call, frontend, model, kept, open())
        .and_then(|told| serde_json::to_value(told).map_err(|error| error.to_string()));
    let done = server.reply(call, result);
    server.clear_replies();
    done
}

#[cfg(test)]
mod tests;
