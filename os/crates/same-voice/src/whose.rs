//! Whose voice said a line, asked over the bus (`voices/whose`, contract 0.332) by `pai-hear` alone: a passing number,
//! never who somebody is. Nothing of the sound is kept, and the voices heard are let go as soon as the senses shut.
use crate::lately::{Lately, Whose};
use pai_bus::{
    Bus, Subscriber, Writer, monotonic_us,
    service::{Request, Server},
};
use pai_msgs::{BesideOf, Diagnostic, GateSenses, Level, SameUnknown, VoiceOf, WhoseVoice};
use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// The name it publishes under and reports as.
pub const NAME: &str = "same_voice";
/// How long it waits for an ask before it looks at the rest.
const LOOK: Duration = Duration::from_millis(100);
const REPORT: Duration = Duration::from_millis(950);
/// From so many seconds of speech on a line is kept, and may be a voice's first.
const LEAST_S: f64 = seconds(WhoseVoice::LEAST_SAMPLES);

const fn seconds(samples: usize) -> f64 {
    samples as f64 / 16_000.0
}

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
    mut print: impl FnMut(&[f32]) -> Result<Vec<f32>, String>,
    stop: &AtomicBool,
) -> io::Result<()> {
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let mut senses = Senses::new(bus)?;
    let mut lately = Lately::default();
    let (mut asked, mut told) = (0_u64, 0_u64);
    let mut reported: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        let request = asks.recv(LOOK).inspect_err(said).ok().flatten();
        if !senses.open()? {
            lately.forget();
        }
        if let Some(mut request) = request {
            asked += 1;
            let held = lately.voices();
            let made = made_of(&mut request, &mut print);
            let printed = made.is_ok();
            let short = made.as_ref().is_err_and(|short| *short);
            let made = made.ok();
            let against = request.body["against"].as_str().map(str::to_owned);
            // Held against what was heard before this sound, which may be kept itself just below.
            let mut same = match (&against, &made) {
                (None, _) => None,
                (Some(_), None) => short.then_some(Err(SameUnknown::TooShort)),
                (Some(against), Some((print, seconds))) => Some(match senses.open()? {
                    true => lately.same(print.clone(), *seconds, against),
                    false => Err(SameUnknown::NothingToCompare),
                }),
            };
            // A mute while the print was made lets go of it, too.
            let whose = match made {
                // Too short to begin a voice by, or to change one.
                Some((print, seconds)) if seconds < LEAST_S && senses.open()? => {
                    lately.like(print, seconds)
                }
                Some((print, seconds)) if senses.open()? => {
                    // An older `pai-hear` doesn't say what it asks about.
                    let of = request.body["of"].as_str().unwrap_or(&request.call_id);
                    lately.hear_surely(of, print, seconds, monotonic_us())
                }
                Some(_) => {
                    lately.forget();
                    // Nor is a likeness told of what has just been let go.
                    same = same.map(|_| Err(SameUnknown::NothingToCompare));
                    Whose::default()
                }
                None => Whose::default(),
            };
            told += u64::from(whose.voice.is_some());
            // Two at once in the sound itself: seen only once it has been held against the voices.
            if same.is_some()
                && whose.beside.iter().any(|(of, voices)| {
                    Some(of.as_str()) == request.body["of"].as_str() && !voices.is_empty()
                })
            {
                same = Some(Err(SameUnknown::TwoVoices));
            }
            // In the journal and not in the diagnostics, which an installed program may be given: how many people were
            // heard is for nobody but whoever looks after the lamp.
            eprintln!(
                "pai-same-voice: {}: {}",
                request.call_id,
                why(&whose, printed, held)
            );
            let changed = whose.changed.into_iter();
            let beside = whose.beside.into_iter();
            let answer = serde_json::json!(WhoseVoice {
                voice: whose.voice,
                sure: whose.sure,
                changed: changed
                    .map(|(of, voice)| VoiceOf {
                        of,
                        voice,
                        sure: None,
                    })
                    .collect(),
                beside: beside.map(|(of, voices)| BesideOf { of, voices }).collect(),
                same: same.and_then(Result::ok),
                same_unknown: same.and_then(Result::err),
            });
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
    eprintln!("pai-same-voice: {}: {error}", WhoseVoice::SERVICE);
}

/// Whether a sound got a number, or why none: with how many voices `held` before, and of how many it is known better since.
/// No number of a voice is in it.
fn why(whose: &Whose, printed: bool, held: usize) -> String {
    let number = match (whose.voice, printed) {
        (Some(_), _) => "a number",
        (None, true) => "no number, like nobody's yet",
        (None, false) => "no number, too short",
    };
    let changed = whose.changed.len();
    format!("{number} ({held} voices held, {changed} told anew)")
}

/// The print of the sound that came with `request`, and how many seconds that is, if it is long enough to tell voices apart.
/// Where there is none, whether that is for being too short.
fn made_of(
    request: &mut Request,
    print: &mut impl FnMut(&[f32]) -> Result<Vec<f32>, String>,
) -> Result<(Vec<f32>, f64), bool> {
    let bytes = request.attachment(WhoseVoice::ASKED_SAMPLES * 2);
    let bytes = bytes.ok().flatten().ok_or(false)?;
    let samples: Vec<f32> = (bytes.chunks_exact(2))
        .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_768.0)
        .collect();
    if samples.len() < WhoseVoice::LIKE_SAMPLES {
        return Err(true);
    }
    print(&samples)
        .inspect_err(|why| eprintln!("pai-same-voice: no print: {why}"))
        .map(|print| (print, seconds(samples.len())))
        .map_err(|_| false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{caller::Caller, service::Client};
    use std::{sync::Arc, thread};

    /// The sound of a voice is its first sample here, and what is the line's own is its second.
    fn print(samples: &[f32]) -> Result<Vec<f32>, String> {
        let number = |sample: f32| (sample * 32_768.0).round() as usize;
        let mut print = vec![0.0; 192];
        // As long as one of a voice alone.
        print[number(samples[0])] = 7.8 * 0.6_f32.sqrt();
        print[100 + number(samples[1])] = 7.8 * 0.4_f32.sqrt();
        Ok(print)
    }

    #[test]
    fn the_journal_says_why_and_whose_never() {
        let mut whose = Whose::default();
        assert_eq!(
            why(&whose, true, 6),
            "no number, like nobody's yet (6 voices held, 0 told anew)"
        );
        assert_eq!(
            why(&whose, false, 6),
            "no number, too short (6 voices held, 0 told anew)"
        );
        (whose.voice, whose.changed) = (Some(7), vec![("l-1".into(), Some(7))]);
        assert_eq!(
            why(&whose, true, 1),
            "a number (1 voices held, 1 told anew)"
        );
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
        let asks = Server::bind_private_for_test(&bus, service, of, NAME, allowed, caller);
        let asks = asks.unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let serves = {
            let (bus, stop) = (bus.clone(), Arc::clone(&stop));
            thread::spawn(move || serve(&bus, asks, print, &stop).unwrap())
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
            gate.publish_json(
                monotonic_us(),
                &GateSenses {
                    open,
                    why,
                    name: false,
                },
            )
            .unwrap();
        };
        let mut hears = Client::new_private(&bus, service, of, "hear").unwrap();
        let mut hears_too = Client::new_private(&bus, service, of, "hear").unwrap();
        let mut count = 0;
        let mut whose = |voice: i16, samples: usize| {
            count += 1;
            let mut sound = vec![0; samples];
            (sound[0], sound[1]) = (voice, count);
            let sound: Vec<u8> = sound
                .iter()
                .flat_map(|one: &i16| one.to_le_bytes())
                .collect();
            let id = format!("ask-{count}");
            let body = serde_json::json!({"of": format!("l-{count}")});
            let answer = hears.call_attached(&id, &body, Some(&sound), 0, Duration::from_secs(5));
            let answer: WhoseVoice = serde_json::from_value(answer.unwrap().0).unwrap();
            let of = format!("l-{count}");
            let alone = answer
                .beside
                .iter()
                .any(|one| one.of == of && one.voices.is_empty());
            assert_eq!(
                alone,
                answer.voice.is_some() && samples >= WhoseVoice::LEAST_SAMPLES,
                "one voice alone is told as that"
            );
            assert!(answer.sure.is_none() || answer.voice.is_some());
            assert_eq!(
                (answer.same, answer.same_unknown),
                (None, None),
                "not asked"
            );
            let changed = answer.changed.into_iter().map(|one| (one.of, one.voice));
            (answer.voice, changed.collect::<Vec<_>>())
        };
        let nobody = || (None, Vec::new());
        let long = WhoseVoice::ASKED_SAMPLES;
        assert_eq!(whose(1, long), nobody(), "the gate has said nothing");
        says(true);
        assert_eq!(whose(1, long), nobody(), "like nobody's yet");
        assert_eq!(whose(9, WhoseVoice::LEAST_SAMPLES), nobody());
        says(true);
        let (anna, changed) = whose(1, long);
        assert!(anna.is_some());
        assert_eq!(changed, [("l-2".to_owned(), anna)], "her first line");
        let (ben, changed) = whose(9, long);
        assert!(ben > anna, "{ben:?}");
        assert_eq!(changed, [("l-3".to_owned(), ben)]);
        assert_eq!(whose(1, long), (anna, Vec::new()));
        let short = whose(1, WhoseVoice::LEAST_SAMPLES - 1);
        assert_eq!(short, (anna, Vec::new()), "short, and hers");
        assert_eq!(whose(5, WhoseVoice::LIKE_SAMPLES), nobody());
        assert_eq!(
            whose(5, WhoseVoice::LIKE_SAMPLES),
            nobody(),
            "short ones begin no voice"
        );
        assert_eq!(
            whose(1, WhoseVoice::LIKE_SAMPLES - 1),
            nobody(),
            "too short"
        );
        says(false);
        assert_eq!(whose(1, long), nobody());
        says(true);
        assert_eq!(
            whose(1, long),
            nobody(),
            "nobody heard before the mute is known after it"
        );
        let (again, _) = whose(1, long);
        assert!(again > ben);
        let mut asks = 0;
        let mut against = |voice: i16, samples: usize, against: &str| {
            let mut sound = vec![0; samples];
            (sound[0], sound[1]) = (voice, 90);
            let sound: Vec<u8> = sound
                .iter()
                .flat_map(|one: &i16| one.to_le_bytes())
                .collect();
            let body = serde_json::json!({"of": "asked", "against": against});
            asks += 1;
            let id = format!("against-{asks}");
            let answer =
                hears_too.call_attached(&id, &body, Some(&sound), 0, Duration::from_secs(5));
            let answer: WhoseVoice = serde_json::from_value(answer.unwrap().0).unwrap();
            (answer.same, answer.same_unknown)
        };
        let short = WhoseVoice::LIKE_SAMPLES - 1;
        let gone = (None, Some(SameUnknown::NothingToCompare));
        // "l-13" was heard after the mute.
        let (same, why) = against(1, WhoseVoice::LIKE_SAMPLES, "l-13");
        assert!(
            same.is_some_and(|same| same > 50) && why.is_none(),
            "{same:?} {why:?}"
        );
        let too_short = (None, Some(SameUnknown::TooShort));
        assert_eq!(against(1, short, "l-13"), too_short);
        assert_eq!(against(1, long, "l-1"), gone, "from before the mute");
        says(false);
        assert_eq!(
            against(1, WhoseVoice::LIKE_SAMPLES, "l-13"),
            gone,
            "at mute"
        );
        says(true);
        assert_eq!(
            against(1, WhoseVoice::LIKE_SAMPLES, "l-13"),
            gone,
            "after it"
        );
        stop.store(true, Ordering::Relaxed);
        serves.join().unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }
}
