//! A hand kept on the lamp's head, for the ring's countdown (#711,
//! `docs/creature.md` "Touch"): from one second the eye dims slowly, and at
//! three the lamp goes to sleep ([`crate::ring_face::Face::hand`]). The hand's
//! time is Controls' own (`controls/touch_state`, the head's `held_us`, from
//! `--touch` Controls), read from the bus by the ring's own worker. It only
//! shapes the face; it never decides whether the ring may show anything.
//!
//! A tap on the head is not read here. Its listening face at rest follows
//! the voice's "hm?" ([`crate::ring_face::Face::hum_frame`]), so a tap the
//! voice does not answer gets no face (First on #705, 17 Oct 07:26).
//!
//! Switched on with `PAI_HEAD_TOUCH=on`, which the voice passes to its ring
//! worker as `--head-touch`. Off unless set.
//!
//! The bus is read by a thread of its own, never by the ring's loop, so a
//! slow bus never stands between the loop and its Stop, Authority and
//! expiry (#849 review). The loop only reads what the thread last found.
use pai_bus::{Bus, Message};
use pai_msgs::{HeadPet, TOUCH_STATE_TTL_US, TouchSource, TouchState};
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

/// The ring worker's flag for it.
pub const FLAG: &str = "--head-touch";

/// Controls says the head's state when it changes, a held hand's time at
/// most every 20 ms, and every 100 ms otherwise (#1469), inside the 300 ms
/// it lasts. This hears each as it is said, and looks at least every 50.
const LOOK_EVERY_US: u64 = 50_000;

#[derive(Default)]
struct Found {
    /// The hand's time, and until when the state that said it holds, on
    /// the ring's monotonic clock: a stalled intake lets it expire.
    held: Mutex<Option<(u64, u64)>>,
    /// A touch began that [`RingHead::began`] hasn't told yet, over by now or not.
    began: AtomicBool,
    stop: AtomicBool,
}

pub struct RingHead {
    found: Arc<Found>,
}

impl RingHead {
    /// The head's state on the bus under `root`, read by a thread of its
    /// own from now on.
    pub fn on(root: &Path) -> io::Result<Self> {
        Self::on_source(root, TouchSource::Head)
    }

    /// The same for another of Controls' sources: the primary button, for
    /// the shutdown's warning while it is held (#3697, [`crate::ring_worker`]).
    pub fn on_source(root: &Path, source: TouchSource) -> io::Result<Self> {
        let bus = Bus::new(root)?;
        // A pet is said as it goes, not kept: heard from the start. Only the head is petted.
        let mut pets = match source {
            TouchSource::Head => {
                Some(bus.subscribe_typed(HeadPet::TOPIC, "ring_head", HeadPet::TYPE)?)
            }
            _ => None,
        };
        let mut said = bus.subscribe_typed(TouchState::TOPIC, "ring_touch", TouchState::TYPE)?;
        let found = Arc::new(Found::default());
        let reading = Arc::clone(&found);
        thread::Builder::new()
            .name("voice-ring-head".into())
            .spawn(move || {
                let (mut petted, mut before) = (None, None);
                let look = Duration::from_micros(LOOK_EVERY_US);
                while !reading.stop.load(Ordering::Acquire) {
                    while let Some(Ok(Some(message))) =
                        pets.as_mut().map(|pets| pets.recv(Duration::ZERO))
                    {
                        petted = pet_of(&message);
                    }
                    // As it is said, so that a press shorter than a look is felt too. A bus that cannot be read is no hand.
                    let next = said.recv(look);
                    if next.is_err() {
                        thread::sleep(look);
                    }
                    let message = next.ok().flatten();
                    let message = message.or_else(|| bus.latest(TouchState::TOPIC).ok().flatten());
                    let held = message.and_then(|message| held_of(&message, source));
                    let held = held.or(petted);
                    if held.is_some() && before.is_none() {
                        reading.began.store(true, Ordering::Release);
                    }
                    before = held;
                    if let Ok(mut slot) = reading.held.lock() {
                        *slot = held;
                    }
                }
            })?;
        Ok(Self { found })
    }

    /// Call from the ring's loop with its clock: how long a hand has been
    /// on the head, as Controls counts it towards sleep (0 for one that pets
    /// it), or `None`. It reads no bus and
    /// never waits. A hand whose state has outlived Controls' 300 ms is no
    /// hand, whatever the head's thread last found (#849 review).
    pub fn tick(&mut self, now_us: u64) -> Option<u64> {
        let held = *self.found.held.lock().ok()?;
        held.filter(|(_, until)| now_us < *until)
            .map(|(held, _)| held)
    }

    /// Whether a touch began since this was last asked, over by now or not.
    pub fn began(&mut self) -> bool {
        self.found.began.swap(false, Ordering::AcqRel)
    }

    /// [`Self::tick`] carried on to `now_us` from Controls' stamp, for a cue
    /// that must mark a moment within a frame (#9208: the button's 2 s): the
    /// thread looks every 50 ms and Controls says a held time every 20, so
    /// the time as found can be up to 70 ms behind.
    pub fn tick_now(&mut self, now_us: u64) -> Option<u64> {
        let (held, until) = (*self.found.held.lock().ok()?)?;
        (now_us < until).then(|| {
            held.saturating_add(now_us.saturating_sub(until.saturating_sub(TOUCH_STATE_TTL_US)))
        })
    }
}

impl Drop for RingHead {
    /// The thread ends at its next look. It is not waited for: the ring's
    /// own end never waits on the bus.
    fn drop(&mut self) {
        self.found.stop.store(true, Ordering::Release);
    }
}

/// The head's hand time in a fresh, valid, enabled state from Controls, and
/// until when that state holds (its stamp and [`TOUCH_STATE_TTL_US`], on the
/// same monotonic clock as the ring's). None for a hand a push from the body
/// spoiled: Controls gives it no time.
pub fn held(message: &Message) -> Option<(u64, u64)> {
    held_of(message, TouchSource::Head)
}

/// [`held`] for any of Controls' sources.
pub fn held_of(message: &Message, source: TouchSource) -> Option<(u64, u64)> {
    if message.expired || message.header.source != "controls" {
        return None;
    }
    let state = message.parse::<TouchState>().ok()?;
    (state.check().is_ok() && state.enabled).then_some(())?;
    let held = state
        .sources
        .iter()
        .find(|found| found.source == source)?
        .held_us?;
    Some((held, state.stamp.at_us.saturating_add(TOUCH_STATE_TTL_US)))
}

/// The ring worker's argument with the head's pads `on` (`PAI_HEAD_TOUCH`).
pub fn arguments(on: bool) -> Vec<String> {
    if on {
        vec![FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

/// A pet that goes on (`controls/pet`), and until when its word holds. Controls gives a pet no time, for it never
/// leads to sleep; the hand is there all the same, so its time towards sleep is none: 0.
pub fn pet_of(message: &Message) -> Option<(u64, u64)> {
    if message.expired || message.header.source != "controls" {
        return None;
    }
    let pet = message.parse::<HeadPet>().ok()?;
    let lasts_us = HeadPet::declaration().lifespan_ms? * 1_000;
    (pet.check().is_ok() && pet.enabled && !pet.ended)
        .then(|| (0, pet.stamp.at_us.saturating_add(lasts_us)))
}

/// Take a leading `--head-touch` off the ring worker's flags.
pub fn take(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == FLAG => (true, rest),
        _ => (false, flags),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `read` gives once the head's thread has found it, within a
    /// second.
    fn soon<T: PartialEq + std::fmt::Debug>(wanted: T, mut read: impl FnMut() -> T) {
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        loop {
            let found = read();
            if found == wanted {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "{found:?}, not {wanted:?}"
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn the_heads_hand_time_is_read_from_controls_state_and_nothing_else() {
        let root = std::path::PathBuf::from(format!("/tmp/lrh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut head = RingHead::on(&root).unwrap();
        assert_eq!(head.tick(pai_ipc::monotonic_us()), None);
        let mut said = bus
            .publisher_declared(TouchState::TOPIC, &TouchState::declaration(), "controls")
            .unwrap();
        // Controls' state holds 300 ms from its stamp, and the bus marks it
        // expired 300 ms after it is sent, so each check below must run
        // inside that. An attempt in which the host stalled past it says
        // nothing either way, and is made again with a new state, up to five
        // times (#1569).
        let window = Duration::from_micros(TOUCH_STATE_TTL_US);
        let mut attempts = 0;
        let state = loop {
            attempts += 1;
            assert!(
                attempts <= 5,
                "the hand's time was not read inside the state's 300 ms in 5 of 5 attempts"
            );
            // The hand's last 10 ms tick is 30 ms after `touched`: stamped now.
            let (state, _) =
                crate::test_rig::test_head_touch("boot", pai_ipc::monotonic_us() - 30_000);
            let held_us = state.sources[0].held_us;
            assert!(held_us.is_some());
            let sent = std::time::Instant::now();
            said.publish_json(1, &state).unwrap();
            // Looked at every 50 ms by the head's thread: the hand's time, as
            // the ring asks inside the state's 300 ms.
            let stamped = state.stamp.at_us;
            let mut seen = head.tick(stamped);
            while seen != held_us && sent.elapsed() < window {
                thread::sleep(Duration::from_millis(2));
                seen = head.tick(stamped);
            }
            // Past 300 ms from its stamp the hand is gone, though the head's
            // thread has nothing newer (#849 review).
            let edges = (
                head.tick(stamped + TOUCH_STATE_TTL_US - 1),
                head.tick(stamped + TOUCH_STATE_TTL_US),
            );
            if sent.elapsed() >= window {
                // Nothing yet, or the right hand: a wrong one still fails.
                assert!(
                    seen.is_none() || seen == held_us,
                    "{seen:?}, not {held_us:?}"
                );
                continue;
            }
            assert_eq!(seen, held_us);
            assert_eq!(edges, (held_us, None));
            break state;
        };
        // Not from anyone but Controls.
        let mut other = bus
            .publisher_declared(TouchState::TOPIC, &TouchState::declaration(), "replay")
            .unwrap();
        other.publish_json(2, &state).unwrap();
        soon(None, || head.tick(pai_ipc::monotonic_us()));
        drop((said, other));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A stroked head has a hand on it for as long as the pet goes on, with no time towards sleep.
    #[test]
    fn a_pet_is_a_hand_that_never_counts_towards_sleep() {
        let root = std::path::PathBuf::from(format!("/tmp/lrp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut head = RingHead::on(&root).unwrap();
        let mut button = RingHead::on_source(&root, TouchSource::Primary).unwrap();
        let mut said = bus
            .publisher_declared(HeadPet::TOPIC, &HeadPet::declaration(), "controls")
            .unwrap();
        let mut say = |sequence: u64, ended: bool| {
            let now_us = pai_ipc::monotonic_us();
            let pet = HeadPet {
                stamp: pai_msgs::ClockStamp {
                    clock_id: "boot".into(),
                    at_us: now_us,
                    sequence,
                },
                session_id: "controls".into(),
                reader_session_id: "reader".into(),
                enabled: true,
                contact_id: 1,
                began_us: now_us - 1_200_000,
                petted_us: now_us,
                observed_us: now_us,
                swaps: 3,
                swaps_per_second: 2.5,
                resting: ended,
                ended,
            };
            pet.check().unwrap();
            said.publish_json(now_us, &pet).unwrap();
            now_us
        };
        let at = say(1, false);
        soon(Some(0), || head.tick(at));
        assert_eq!(button.tick(at), None);
        // Its word runs out with a Controls that stopped, and its end is said.
        assert_eq!(head.tick(at + 500_000), None);
        let at = say(2, true);
        soon(None, || head.tick(at));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_flag_comes_first_or_not_at_all() {
        let flags = [FLAG.to_owned(), "x".to_owned()];
        assert_eq!(take(&flags), (true, &flags[1..]));
        let none = ["x".to_owned()];
        assert_eq!(take(&none), (false, &none[..]));
    }
}
