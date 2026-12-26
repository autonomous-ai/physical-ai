//! Whose voice said a line, asked over the bus (`voices/whose`, contract 0.327) by `pai-hear` alone: a passing number,
//! never who somebody is. Nothing of the sound is kept, and the voices heard are let go as soon as the senses shut.
use crate::{goes_on::Two, lately::Lately};
use pai_bus::{
    Bus, Subscriber, Writer, monotonic_us,
    service::{Request, Server},
};
use pai_msgs::{Diagnostic, GateSenses, GoesOn, GoesOnAsk, Level, WhoseVoice};
use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// The name it publishes under and reports as.
pub const NAME: &str = "same_voice";
/// How long it waits for an ask before it looks at the rest.
const LOOK: Duration = Duration::from_millis(20);
const REPORT: Duration = Duration::from_millis(950);

/// Whether the senses are open, by the gate's word, which lapses.
struct Senses {
    says: Subscriber,
    open_until: Option<Instant>,
}

impl Senses {
    fn new(bus: &Bus) -> io::Result<Self> {
        let (topic, of): (_, &'static [Writer]) = (GateSenses::TOPIC, GateSenses::WRITERS);
        // Off Linux no kernel names a writer, and a test is no service.
        let says = if cfg!(all(target_os = "linux", not(test))) {
            bus.subscribe_from(topic, NAME, GateSenses::TYPE, of)?
        } else {
            bus.subscribe_typed(topic, NAME, GateSenses::TYPE)?
        };
        Ok(Self {
            says,
            open_until: None,
        })
    }

    /// Whether they are open now, and have been since the last look.
    fn open(&mut self) -> io::Result<bool> {
        let mut stayed = self.open_until.is_some_and(|until| Instant::now() < until);
        while let Some(message) = self.says.recv(Duration::ZERO)? {
            if let Ok(says) = message.parse::<GateSenses>() {
                stayed &= says.open;
                self.open_until = says.open.then(|| Instant::now() + GateSenses::LASTS);
            }
        }
        Ok(stayed)
    }
}

/// Serves until `stop`. `print` makes a print of a voice from sound at 16 kHz, in [-1, 1].
pub fn serve(
    bus: &Bus,
    mut asks: Server,
    mut goes: Server,
    mut print: impl FnMut(&[f32]) -> Result<Vec<f32>, String>,
    stop: &AtomicBool,
) -> io::Result<()> {
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let mut senses = Senses::new(bus)?;
    let mut lately = Lately::default();
    let mut two = Two::default();
    let (mut asked, mut told) = (0_u64, 0_u64);
    let mut reported: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        let request = asks.recv(LOOK).inspect_err(said).ok().flatten();
        if !senses.open()? {
            lately.forget();
            two.forget();
        }
        if let Some(mut request) = goes.recv(Duration::ZERO).inspect_err(said).ok().flatten() {
            asked += 1;
            let ask = serde_json::from_value::<GoesOnAsk>(request.body.clone()).ok();
            let print = ask.zip(whose(&mut request, &mut print));
            let goes_on = match print {
                Some((ask, print)) if senses.open()? => two.told(&ask, print),
                Some(_) => {
                    two.forget();
                    GoesOn::default()
                }
                None => GoesOn::default(),
            };
            told += u64::from(goes_on.voice.is_some());
            if let Err(error) = goes.reply(request, Ok(serde_json::json!(goes_on))) {
                said(&error);
            }
        }
        if let Some(mut request) = request {
            asked += 1;
            let whose = whose(&mut request, &mut print);
            // A mute while the print was made lets go of it, too.
            let voice = match whose {
                Some(print) if senses.open()? => lately.number(print, monotonic_us()),
                Some(_) => {
                    lately.forget();
                    None
                }
                None => None,
            };
            told += u64::from(voice.is_some());
            let answer = serde_json::json!(WhoseVoice { voice });
            // Whoever asked may be gone.
            if let Err(error) = asks.reply(request, Ok(answer)) {
                said(&error);
            }
        }
        if reported.is_none_or(|at| at.elapsed() >= REPORT) {
            reported = Some(Instant::now());
            let how = (Diagnostic::new(Level::Ok, NAME, ""))
                .with("asked", asked)
                .with("told", told);
            let _ = health.publish_json(monotonic_us(), &how);
        }
    }
    let _ = health.publish_json(monotonic_us(), &Diagnostic::stopping(NAME));
    Ok(())
}

fn said(error: &io::Error) {
    eprintln!("pai-same-voice: {error}");
}

/// The print of the sound that came with `request`, if it is long enough to tell voices apart.
fn whose(
    request: &mut Request,
    print: &mut impl FnMut(&[f32]) -> Result<Vec<f32>, String>,
) -> Option<Vec<f32>> {
    let bytes = request.attachment(WhoseVoice::ASKED_SAMPLES * 2).ok()??;
    let samples: Vec<f32> = (bytes.chunks_exact(2))
        .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_768.0)
        .collect();
    if samples.len() < WhoseVoice::LEAST_SAMPLES {
        return None;
    }
    print(&samples)
        .inspect_err(|why| eprintln!("pai-same-voice: no print: {why}"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{caller::Caller, service::Client};
    use pai_msgs::VoiceOf;
    use std::{sync::Arc, thread};

    /// The sound of a voice is its first sample here, and a print's angle is ten times that.
    fn print(samples: &[f32]) -> Result<Vec<f32>, String> {
        let (sin, cos) = ((samples[0] * 32_768.0).round() * 10.0)
            .to_radians()
            .sin_cos();
        Ok(vec![cos, sin])
    }

    #[test]
    fn a_voice_has_its_number_until_the_senses_shut() {
        let short = Some(std::env::temp_dir()).filter(|at| at.as_os_str().len() < 32);
        let root = short.unwrap_or("/tmp".into());
        let root = root.join(format!("whose-voice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-hear.service".into()),
        };
        // As root here: a Mac has no user of the lamp's.
        let allowed = &[Writer::new("pai-hear.service", "root")];
        let (service, of) = (WhoseVoice::SERVICE, WhoseVoice::TYPE);
        let asks = Server::bind_private_for_test(&bus, service, of, NAME, allowed, caller.clone());
        let asks = asks.unwrap();
        let (goes_on, answers) = (GoesOn::SERVICE, GoesOn::TYPE);
        let goes = Server::bind_private_for_test(&bus, goes_on, answers, NAME, allowed, caller);
        let goes = goes.unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let serves = {
            let (bus, stop) = (bus.clone(), Arc::clone(&stop));
            thread::spawn(move || serve(&bus, asks, goes, print, &stop).unwrap())
        };
        let gate = bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate");
        let mut gate = gate.unwrap();
        let by = Instant::now() + Duration::from_secs(10);
        while bus.subscribers(GateSenses::TOPIC).unwrap().is_empty() {
            assert!(Instant::now() < by, "it never listened");
            thread::sleep(Duration::from_millis(10));
        }
        let mut says = |open: bool| {
            let why = (!open).then(|| "muted".to_owned());
            gate.publish_json(monotonic_us(), &GateSenses { open, why })
                .unwrap();
        };
        let mut hears = Client::new_private(&bus, service, of, "hear").unwrap();
        let mut count = 0;
        let mut whose = |voice: i16, samples: usize| {
            count += 1;
            let mut sound = vec![0; samples];
            sound[0] = voice;
            let sound: Vec<u8> = sound
                .iter()
                .flat_map(|one: &i16| one.to_le_bytes())
                .collect();
            let (id, body) = (format!("l-{count}"), serde_json::json!({}));
            let answer = hears.call_attached(&id, &body, Some(&sound), 0, Duration::from_secs(5));
            let answer: WhoseVoice = serde_json::from_value(answer.unwrap().0).unwrap();
            answer.voice
        };
        let long = WhoseVoice::ASKED_SAMPLES;
        assert_eq!(whose(1, long), None, "the gate has said nothing");
        says(true);
        let anna = whose(1, long);
        assert!(anna.is_some());
        let ben = whose(9, WhoseVoice::LEAST_SAMPLES);
        assert!(ben > anna, "{ben:?}");
        says(true);
        assert_eq!((whose(2, long), whose(10, long)), (anna, ben));
        assert_eq!(whose(1, WhoseVoice::LEAST_SAMPLES - 1), None, "too short");
        let mut asks = Client::new_private(&bus, goes_on, answers, "hear").unwrap();
        let mut count = 0;
        let mut goes = |of: Option<VoiceOf>, voice: i16| {
            count += 1;
            let mut sound = vec![0; GoesOn::PIECE_SAMPLES * 2];
            sound[..2].copy_from_slice(&voice.to_le_bytes());
            let ask = serde_json::json!(GoesOnAsk {
                line: "l-1".into(),
                of
            });
            let id = format!("g-{count}");
            let answer = asks.call_attached(&id, &ask, Some(&sound), 0, Duration::from_secs(5));
            let answer: GoesOn = serde_json::from_value(answer.unwrap().0).unwrap();
            answer.voice
        };
        assert_eq!(goes(Some(VoiceOf::Other), 1), None);
        assert_eq!(goes(Some(VoiceOf::Asker), 9), None);
        assert_eq!(goes(None, 9), Some(VoiceOf::Asker));
        assert_eq!(goes(None, 1), Some(VoiceOf::Other));
        says(true);
        assert_eq!(
            whose(1, long),
            anna,
            "nothing of it joins the voices heard lately"
        );
        says(false);
        assert_eq!((whose(1, long), goes(None, 1)), (None, None));
        says(true);
        let again = whose(1, long);
        assert!(
            again > ben,
            "nobody heard before the mute is known after it"
        );
        stop.store(true, Ordering::Relaxed);
        serves.join().unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }
}
