//! `ears/somebody` ([`EarsSomebody`]): is there a voice in the sound that came with the call? The
//! model of `ears/classes` hears it a second at a time, and the surest second is the answer. The
//! sound is gone with the answer, and nothing is compared here: whoever asks decides.
use crate::classes::{Frontend, Model, PATCH_HOP, bounds};
use pai_bus::service::{Request, Server};
use pai_msgs::{EarsSomebody, Somebody};
use serde_json::Value;
use std::{
    io,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The model, while there is one that may hear: [`crate::classes`]' thread puts it in once it is
/// loaded, and takes it out when the yes to room sounds ends.
#[derive(Clone, Default)]
pub struct Lent(Arc<Mutex<Loan>>);

#[derive(Clone, Default)]
enum Loan {
    #[default]
    NotNow,
    NoModel,
    Model(Arc<Model>),
}

impl Lent {
    fn set(&self, loan: Loan) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = loan;
    }

    /// `None`: the lamp has no model.
    pub fn lend(&self, model: Option<&Arc<Model>>) {
        self.set(model.map_or(Loan::NoModel, |model| Loan::Model(model.clone())));
    }

    pub fn take_back(&self) {
        self.set(Loan::NotNow);
    }

    /// Why nothing is heard with it now, if so.
    pub fn refusal(&self) -> Option<&'static str> {
        self.model().err()
    }

    fn model(&self) -> Result<Arc<Model>, &'static str> {
        let loan = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match &*loan {
            Loan::NotNow => Err(EarsSomebody::NOT_NOW),
            Loan::NoModel => Err(EarsSomebody::NO_MODEL),
            Loan::Model(model) => Ok(model.clone()),
        }
    }
}

/// The surest second in `sound`: a patch each half second from its begin, and the last one at its
/// end, so that no part is left out. A sound shorter than a patch has silence before it.
pub fn surest(
    frontend: &Frontend,
    sound: &[i16],
    mut score: impl FnMut(&[f32]) -> Result<f32, String>,
) -> Result<f32, String> {
    // Any patch but an era's first one: its samples are all real.
    let patch = bounds(PATCH_HOP);
    let long = patch.end_sample - patch.start_sample;
    let mut samples = vec![0.0; long.saturating_sub(sound.len())];
    samples.extend(sound.iter().map(|&x| f32::from(x) / 32768.0));
    let last = samples.len() - long;
    let half_second = bounds(2 * PATCH_HOP).start_sample - patch.start_sample;
    let mut most: f32 = 0.0;
    for from in (0..last).step_by(half_second).chain([last]) {
        let mut features =
            frontend.features(&samples[from..from + long], patch.start_sample, patch)?;
        let sure = score(&features);
        features.fill(0.0);
        most = most.max(sure?);
    }
    samples.fill(0.0);
    Ok(most)
}

fn answer(
    call: &mut Request,
    frontend: &Frontend,
    lent: &Lent,
    allowed: bool,
) -> Result<Value, &'static str> {
    if !allowed {
        return Err(EarsSomebody::NOT_NOW);
    }
    let model = lent.model()?;
    let mut bytes = call
        .attachment(pai_bus::attach::MOST_BYTES)
        .ok()
        .flatten()
        .filter(|bytes| !bytes.is_empty() && bytes.len() % 2 == 0)
        .ok_or(EarsSomebody::NO_SOUND)?;
    let mut sound: Vec<i16> = bytes
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    bytes.fill(0);
    let sure = surest(frontend, &sound, |features| model.somebody(features));
    sound.fill(0);
    sure.ok()
        .and_then(|sure| serde_json::to_value(Somebody { sure }).ok())
        .ok_or(EarsSomebody::FAILED)
}

/// Answers one call, if one comes within `wait`. `allowed`: the microphones are open now.
pub fn serve_one(
    server: &mut Server,
    frontend: &Frontend,
    lent: &Lent,
    allowed: impl FnOnce() -> bool,
    wait: Duration,
) -> io::Result<()> {
    let Some(mut call) = server.recv(wait)? else {
        return Ok(());
    };
    let result = answer(&mut call, frontend, lent, allowed()).map_err(str::to_owned);
    let done = server.reply(call, result);
    server.clear_replies();
    done
}

#[cfg(test)]
mod tests;
