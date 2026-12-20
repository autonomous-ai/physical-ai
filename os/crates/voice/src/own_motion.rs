//! The lamp's own movement, for the duplex rule's cut-ins (#11876).
//!
//! The Brain v3 contract's line ("The lamp's own movement is not a
//! person's cut-in", `docs/brain-v3-contract.md`): while the body moves a
//! joint, and for [`TAIL_US`] after, sound heard over the lamp's answer may
//! pause it, as before, but never ends it; a word heard over it does, and
//! speech that goes on past the tail is judged as before. The voice leaves
//! the motors' sound out of a cut-in as its canceller leaves out its own
//! voice (`pai_audio::duplex::Interruption::own_motion`).
//!
//! The body says how it moves on `body/joint_states` (`pai-body`, one of
//! its 20 ms steps in four, 12.5 a second, each joint's speed worked out
//! over 80 ms). The coordinator drains it without waiting before the capture
//! blocks it hears, at most each [`LOOK_EVERY_US`], and keeps only when a
//! joint was last seen turning: one number. Nothing here blocks the
//! microphone's or the speaker's path. Without the bus, or with no body
//! saying anything, nothing is ever in force and the rule is the one before.

use std::time::Duration;

/// A joint turning at least this fast, in radians a second, moves: the
/// voice's own bar for the lamp's motion (`second_provider::same_caller`),
/// three of a servo's 4,096 counts in the body's 80 ms, over the one or two
/// a joint at rest jitters by (`pai_msgs::head_settle::STILL_RADIANS_A_SECOND`,
/// two counts, 0.038).
pub const MOVING_RAD_S: f64 = 0.05;

/// How long after the last reading of a turning joint the lamp's own
/// movement is still in force: 500 ms. The body's stop is seen one or two
/// of its 80 ms periods late (`pai_msgs::head_settle::FRESH_MS`, 160 ms),
/// the microphone takes up to 270 ms to fall to its floor once a sound
/// stops (`pai_audio::duplex::Hearing::EVALUATED`'s 300 ms
/// `clear_after_blocks`), and `pai-posture` holds `moving` 400 ms through a
/// pause inside a move (`SETTLE_US`).
pub const TAIL_US: u64 = 500_000;

/// A reading older than this, by the wall clock it carries, says nothing of
/// the lamp now: `pai-body`'s own `LASTS`.
pub const LASTS_MS: u64 = 1_000;

/// The topic is looked at no more often than this: two capture blocks, a
/// quarter of the body's period.
pub const LOOK_EVERY_US: u64 = 20_000;

/// The most messages taken in one look: the body says 12.5 a second.
const MOST_A_LOOK: usize = 16;

/// The bus name it subscribes under, the voice's own.
pub const SUBSCRIBER: &str = "voice";

/// When the lamp last moved, from what the body says.
#[derive(Default)]
pub struct OwnMotion {
    joints: Option<pai_bus::Subscriber>,
    looked_at_us: Option<u64>,
    /// On the voice's monotonic clock, when the newest reading of a
    /// turning joint was made.
    moved_at_us: Option<u64>,
    /// The body has said its joints at least once.
    heard: bool,
}

impl OwnMotion {
    /// Read `body/joint_states` with the bus switched on (`PAI_BUS=on`, the
    /// product's); a bus that cannot be used reads nothing.
    pub fn from_environment() -> Self {
        if pai_env::var(crate::bus_out::ENVIRONMENT).ok().as_deref() != Some("on") {
            return Self::default();
        }
        pai_bus::Bus::from_environment()
            .map(|bus| Self::on_bus(&bus))
            .unwrap_or_default()
    }

    /// Read `body/joint_states` on `bus`; nothing if it can't be subscribed.
    pub fn on_bus(bus: &pai_bus::Bus) -> Self {
        Self {
            joints: bus
                .subscribe_typed(
                    pai_msgs::JointState::TOPIC,
                    SUBSCRIBER,
                    pai_msgs::JointState::TYPE,
                )
                .ok(),
            ..Self::default()
        }
    }

    /// Whether the body's topic is read at all.
    pub fn reads(&self) -> bool {
        self.joints.is_some()
    }

    /// Take what the body said since the last look, without waiting, at
    /// `now_us` (the voice's monotonic clock) and `now_unix_ms` (the wall
    /// clock the body stamps with). Whether the body was heard for the first
    /// time.
    pub fn look(&mut self, now_us: u64, now_unix_ms: u64) -> bool {
        if self
            .looked_at_us
            .is_some_and(|at| now_us.saturating_sub(at) < LOOK_EVERY_US)
        {
            return false;
        }
        self.looked_at_us = Some(now_us);
        let Some(joints) = self.joints.as_mut() else {
            return false;
        };
        let mut readings = Vec::new();
        for _ in 0..MOST_A_LOOK {
            let Ok(Some(message)) = joints.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(state) = message.parse::<pai_msgs::JointState>() {
                readings.push((state, message.header.at_unix_ms));
            }
        }
        let was = self.heard;
        for (state, at_unix_ms) in readings {
            self.took(&state, at_unix_ms, now_us, now_unix_ms);
        }
        self.heard && !was
    }

    /// One reading of the joints, stamped `at_unix_ms`, taken at `now_us`
    /// and `now_unix_ms`: one older than [`LASTS_MS`] says nothing; one of
    /// a turning joint is when the lamp last moved, as long ago as it is
    /// old.
    pub fn took(
        &mut self,
        joints: &pai_msgs::JointState,
        at_unix_ms: u64,
        now_us: u64,
        now_unix_ms: u64,
    ) {
        let age_ms = now_unix_ms.saturating_sub(at_unix_ms);
        if age_ms > LASTS_MS {
            return;
        }
        self.heard = true;
        if moving(joints) {
            let at = now_us.saturating_sub(age_ms * 1_000);
            self.moved_at_us = Some(self.moved_at_us.map_or(at, |was| was.max(at)));
        }
    }

    /// Whether a block heard at `at_us` comes while the body moves a joint,
    /// or within [`TAIL_US`] of the last reading that said one turned.
    pub fn in_force(&self, at_us: u64) -> bool {
        self.moved_at_us
            .is_some_and(|moved| at_us <= moved.saturating_add(TAIL_US))
    }
}

/// Whether any joint turns at [`MOVING_RAD_S`] or faster. A reading with
/// no speeds (the body's first) says nothing moves.
pub fn moving(joints: &pai_msgs::JointState) -> bool {
    joints
        .velocity
        .iter()
        .any(|speed| speed.is_finite() && speed.abs() >= MOVING_RAD_S)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW_MS: u64 = 1_797_000_000_000;

    fn joints(speeds: &[f64]) -> pai_msgs::JointState {
        let names = ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"];
        pai_msgs::JointState {
            name: names.map(str::to_owned).to_vec(),
            position: vec![0.0; 5],
            velocity: speeds.to_vec(),
            effort: Vec::new(),
            commanded: vec![0.0; 5],
        }
    }

    #[test]
    fn a_joint_turning_at_the_bar_moves_and_jitter_does_not() {
        let count = std::f64::consts::TAU / 4_096.0;
        // Two counts in the body's 80 ms is a joint at rest's jitter.
        assert!(!moving(&joints(&[2.0 * count / 0.08, 0.0, 0.0, 0.0, 0.0])));
        // Three is a move, either way, on any joint.
        assert!(moving(&joints(&[0.0, 0.0, 0.0, 0.0, -3.0 * count / 0.08])));
        assert!(moving(&joints(&[0.0, MOVING_RAD_S, 0.0, 0.0, 0.0])));
        // No speeds, or none that are numbers, say nothing moves.
        assert!(!moving(&joints(&[])));
        assert!(!moving(&joints(&[f64::NAN, f64::INFINITY, 0.0, 0.0, 0.0])));
    }

    #[test]
    fn the_movement_is_in_force_through_its_tail_and_not_after() {
        let mut motion = OwnMotion::default();
        assert!(!motion.in_force(0));
        // A turning joint said at 10 s, taken 30 ms after it was stamped.
        motion.took(
            &joints(&[0.4, 0.0, 0.0, 0.0, 0.0]),
            NOW_MS - 30,
            10_030_000,
            NOW_MS,
        );
        assert!(motion.in_force(10_030_000));
        assert!(motion.in_force(10_000_000 + TAIL_US));
        assert!(!motion.in_force(10_000_000 + TAIL_US + 1));
        // A still reading after it changes nothing: the tail runs from the
        // last turning one.
        motion.took(&joints(&[0.0; 5]), NOW_MS + 80, 10_110_000, NOW_MS + 80);
        assert!(motion.in_force(10_000_000 + TAIL_US));
        // Another turning one later carries it on.
        motion.took(
            &joints(&[0.0, 0.0, 0.2, 0.0, 0.0]),
            NOW_MS + 160,
            10_160_000,
            NOW_MS + 160,
        );
        assert!(motion.in_force(10_160_000 + TAIL_US));
        assert!(!motion.in_force(10_160_000 + TAIL_US + 1));
    }

    #[test]
    fn an_old_reading_says_nothing_of_the_lamp_now() {
        let mut motion = OwnMotion::default();
        motion.took(
            &joints(&[0.4, 0.0, 0.0, 0.0, 0.0]),
            NOW_MS - LASTS_MS - 1,
            10_000_000,
            NOW_MS,
        );
        assert!(!motion.in_force(10_000_000));
        // A reading stamped ahead of the voice's wall clock is now.
        motion.took(
            &joints(&[0.4, 0.0, 0.0, 0.0, 0.0]),
            NOW_MS + 5,
            10_000_000,
            NOW_MS,
        );
        assert!(motion.in_force(10_000_000 + TAIL_US));
    }

    /// Read off a bus as the coordinator reads it: nothing while the body
    /// is still, the movement once a turning joint is said, without waiting.
    #[test]
    fn the_body_s_joints_are_read_off_the_bus_without_waiting() {
        let root = std::env::temp_dir().join(format!("om-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(root.join("bus")).unwrap();
        let mut motion = OwnMotion::on_bus(&bus);
        assert!(motion.reads());
        let body = pai_bus::Bus::new(root.join("bus")).unwrap();
        let mut out = body
            .publisher_declared(
                pai_msgs::JointState::TOPIC,
                &pai_msgs::JointState::declaration(),
                "body",
            )
            .unwrap();
        let mut now_us = 1_000_000_000;
        let mut look = |motion: &mut OwnMotion, speeds: &[f64]| {
            out.publish_json(pai_ipc::monotonic_us(), &joints(speeds))
                .unwrap();
            now_us += LOOK_EVERY_US;
            let started = std::time::Instant::now();
            motion.look(now_us, pai_msgs::head_settle::unix_ms());
            assert!(started.elapsed() < Duration::from_millis(50));
            now_us
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        let mut first = false;
        while !motion.heard && std::time::Instant::now() < deadline {
            look(&mut motion, &[0.0; 5]);
            first |= motion.heard;
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(first, "the body was heard");
        let still = look(&mut motion, &[0.0; 5]);
        assert!(!motion.in_force(still));
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        let mut at = still;
        while !motion.in_force(at) && std::time::Instant::now() < deadline {
            at = look(&mut motion, &[0.0, 0.0, 0.0, 0.3, 0.0]);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(motion.in_force(at), "a turning joint was read");
        assert!(!motion.in_force(at + 2 * TAIL_US));
        drop(out);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_lamps_own_words_heard_back_are_no_word_of_anyone_s() {
        use crate::stop_words::others_words;
        let lamp = "It's five o'clock, and it is raining.";
        assert_eq!(others_words("It is five", lamp), 0);
        assert_eq!(others_words("it\u{2019}s raining", lamp), 0);
        assert_eq!(others_words("What time is it?", lamp), 2);
        assert_eq!(others_words("...", lamp), 0);
        assert_eq!(others_words("Wait", ""), 1);
    }

    #[test]
    fn with_no_body_nothing_is_ever_in_force() {
        let mut motion = OwnMotion::default();
        assert!(!motion.reads());
        for at in [0, 10_000, 1_000_000, u64::MAX] {
            assert!(!motion.look(at, NOW_MS));
            assert!(!motion.in_force(at));
        }
    }
}
