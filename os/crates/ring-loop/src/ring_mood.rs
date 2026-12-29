//! The lamp's one breath and what it feels, for the ring at rest and in speech (#1670, `docs/creature.md` "Its
//! inner state": "mood shows only as pace and warmth"). `pai-expression` holds both and `pai-world`
//! says them as `world/state`'s `self.mood`: the breath is a little quicker with energy, and the
//! plain 5.2 s when calm. The ring's resting breath and Expression's head (`alive.rs`) take their
//! phase from the one breath ([`pai_msgs::MoodBreath::phase_at`]), so the lamp breathes as one; with
//! no fresh world the ring breathes the plain breath on the boot clock.
//! A held feeling also shapes the speaking face. Listening, thinking and mute do not take it.
//!
//! It only shapes the face; it never decides whether the ring may show
//! anything. As with the
//! head's hand ([`crate::ring_head`]), the bus is read by a thread of its
//! own, never by the ring's loop.
use pai_bus::Bus;
use pai_msgs::{Dials, Felt, Mood, WorldState};
use std::{
    io,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

/// The world says a feeling as it changes; this looks four times a second.
const LOOK_EVERY_US: u64 = 250_000;

#[derive(Default)]
struct Found {
    /// The mood of the last fresh world: the ring moves its breath on to its own now.
    mood: Mutex<Option<Mood>>,
    stop: AtomicBool,
}

pub struct RingMood {
    found: Arc<Found>,
    /// The pace last said in the journal (`pai_msgs::MoodTaken`).
    said: pai_msgs::MoodTaken,
    /// What the lamp feels, from the mood the last tick took.
    felt: Option<Dials>,
}

impl RingMood {
    /// The mood on the bus under `root`, read by a thread of its own
    /// from now on.
    pub fn on(root: &Path) -> io::Result<Self> {
        Self::over(Bus::new(root)?)
    }

    /// [`Self::on`] a bus as it is given, whose clock says what is fresh: a
    /// virtual lamp's scene has its own. [`Self::tick`] takes the same clock.
    pub fn over(bus: Bus) -> io::Result<Self> {
        let found = Arc::new(Found::default());
        let reading = Arc::clone(&found);
        thread::Builder::new()
            .name("voice-ring-mood".into())
            .spawn(move || {
                while !reading.stop.load(Ordering::Acquire) {
                    // A bus that cannot be read is no mood.
                    let world = bus.latest(WorldState::TOPIC).ok().flatten();
                    let mood = world.as_ref().and_then(Mood::in_world);
                    if let Ok(mut slot) = reading.mood.lock() {
                        *slot = mood;
                    }
                    thread::sleep(Duration::from_micros(LOOK_EVERY_US));
                }
            })?;
        Ok(Self {
            found,
            said: pai_msgs::MoodTaken::default(),
            felt: None,
        })
    }

    /// Call from the ring's loop with its clock: the breath's phase and pace
    /// now, or `None` for the plain breath. It reads no bus and never waits.
    pub fn tick(&mut self, now_us: u64) -> Option<(f64, f32)> {
        let (breath, felt) = {
            let found = self.found.mood.lock().ok()?;
            let mood = found.as_ref();
            (
                mood.map(|mood| (mood.breath.phase_at(now_us), mood.breath.pace)),
                mood.and_then(|mood| mood.felt_at(now_us)).map(Felt::dials),
            )
        };
        self.felt = felt;
        if let Some(line) = taken_line(&mut self.said, breath, now_us) {
            eprintln!("{line}");
        }
        breath
    }

    /// What the lamp feels at the last [`Self::tick`], for the voice and the
    /// depth of the resting breath ([`crate::ring_face::Face::feels`]). It stays here: the
    /// ring tells no one.
    pub fn felt(&self) -> Option<Dials> {
        self.felt
    }
}

/// The journal's line when the ring takes the feeling's pace: only for a fresh
/// one, so without it it says nothing (`pai_msgs::MoodTaken`).
fn taken_line(
    said: &mut pai_msgs::MoodTaken,
    breath: Option<(f64, f32)>,
    now_us: u64,
) -> Option<String> {
    let Some((_, pace)) = breath else {
        said.gone();
        return None;
    };
    said.due(pace, now_us)
        .then(|| format!("pai-light ring: the ring breathes with the feeling: pace {pace:.2}"))
}

impl Drop for RingMood {
    /// The thread ends at its next look. It is not waited for: the ring's
    /// own end never waits on the bus.
    fn drop(&mut self) {
        self.found.stop.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{FeltKind, MOOD_BREATH_US, MOOD_PACE_QUICKEST};
    use serde_json::{Value, json};

    fn world(pace: f32, at_us: u64, felt: Value) -> Value {
        json!({"self": {"mood": {
            "energy": 0.3, "warmth": 0.6,
            "breath": {"phase": 0.25, "pace": pace, "at_us": at_us}, "felt": felt,
        }}})
    }

    /// The ring's line says the pace it took, first and on a change, and
    /// nothing with no fresh mood: Mood off writes nothing new.
    #[test]
    fn the_ring_says_the_pace_it_takes_and_nothing_with_mood_off() {
        let mut said = pai_msgs::MoodTaken::default();
        for at in [0, 60_000_000, 600_000_000] {
            assert_eq!(taken_line(&mut said, None, at), None);
        }
        assert_eq!(
            taken_line(&mut said, Some((0.4, 0.81)), 1).as_deref(),
            Some("pai-light ring: the ring breathes with the feeling: pace 0.81")
        );
        assert_eq!(taken_line(&mut said, Some((0.5, 0.81)), 120_000_000), None);
        assert!(taken_line(&mut said, Some((0.5, 1.1)), 120_000_000).is_some());
        // A change 59 s after the last line waits for the minute.
        assert_eq!(taken_line(&mut said, Some((0.5, 0.81)), 179_000_000), None);
        // Mood gone, then back at the same pace: said again after a minute.
        assert_eq!(taken_line(&mut said, None, 200_000_000), None);
        assert!(taken_line(&mut said, Some((0.5, 1.1)), 200_000_001).is_some());
    }

    /// What `read` gives once the thread has found it, within two seconds.
    fn soon<T: PartialEq + std::fmt::Debug>(wanted: T, mut read: impl FnMut() -> T) {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let found = read();
            if found == wanted {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "{found:?}, not {wanted:?}"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_breath_and_the_feeling_are_the_fresh_worlds_moved_on_to_now() {
        let root = std::path::PathBuf::from(format!("/tmp/lrm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut mood = RingMood::on(&root).unwrap();
        // Nothing said yet: the plain breath.
        assert_eq!(mood.tick(pai_ipc::monotonic_us()), None);
        let said_by = |source: &str| {
            let declared = WorldState::declaration();
            let mut out = bus
                .publisher_declared(WorldState::TOPIC, &declared, source)
                .unwrap();
            // As `pai-world` does: how old it is, is judged by the lamp's own clock.
            out.stamp_monotonic_clock();
            out
        };
        let mut said = said_by(WorldState::SOURCE);
        let at = pai_ipc::monotonic_us();
        let sad = json!({"kind": "sad", "until_us": at + 60_000_000});
        said.publish_json(at, &world(MOOD_PACE_QUICKEST, at, sad))
            .unwrap();
        soon(true, || mood.tick(at).is_some());
        // As it was said, the phase it said; a second on, moved on at its pace.
        assert_eq!(mood.tick(at), Some((0.25, MOOD_PACE_QUICKEST)));
        assert_eq!(mood.felt(), Some(FeltKind::Sad.dials()));
        let (later, _) = mood.tick(at + 1_000_000).unwrap();
        let moved = 1_000_000.0 / MOOD_BREATH_US as f64 * f64::from(MOOD_PACE_QUICKEST);
        assert!((later - (0.25 + moved)).abs() < 1e-6, "{later}");
        // The feeling ends by its own time; the breath goes on.
        assert!(mood.tick(at + 60_000_000).is_some());
        assert_eq!(mood.felt(), None);
        // A breath out of its bounds is no mood.
        let at = pai_ipc::monotonic_us();
        said.publish_json(at, &world(3.0, at, Value::Null)).unwrap();
        soon(None, || mood.tick(at));
        // Not from anyone but the world, nor from one gone quiet.
        for (source, ago) in [("replay", 0), (WorldState::SOURCE, 60_000_000)] {
            let now = pai_ipc::monotonic_us();
            said.publish_json(now, &world(1.0, now, Value::Null))
                .unwrap();
            soon(true, || mood.tick(now).is_some());
            said_by(source)
                .publish_json(now.saturating_sub(ago), &world(1.0, now, Value::Null))
                .unwrap();
            soon(None, || mood.tick(now));
        }
        drop(said);
        std::fs::remove_dir_all(root).unwrap();
    }
}
