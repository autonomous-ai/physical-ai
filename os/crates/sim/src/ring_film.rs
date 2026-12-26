//! The ring as the lamp itself draws it, kept with its times
//! (`pai-sim run DIR --ring-film`): every frame that differs from the one
//! before goes to `DIR/ring-film.jsonl`, for a film of the scene.
//!
//! The pixels come from the face `pai-voice` draws (`pai_ring_loop::ring_face`),
//! told what the ring's own loop tells it: the light `ring.rs` settled, its
//! pattern, its ease and its pixels, the mood's breath and feeling, and what
//! the voice is doing. `DIR/ring.json` stays the stand-in's plain view.
//! With `--pads`, a hand on the head too, as `controls/touch_state` says it.
//! Not drawn: the eye, the buttons' warnings, an update's
//! breath, the night's asleep face and the output caps. Nor are the words
//! dimmed when the lamp's own mind turned its light down (`Face::dims_words`):
//! the film shows them brighter than the lamp draws them.
use crate::ring::Given;
use crate::scene::{Clock, LOOK_EVERY, clock_path};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{Voice, VoiceLevel, VoiceState};
use pai_ring_loop::ring_face::{Face, Mood};
use pai_ring_loop::ring_head::RingHead;
use pai_ring_loop::ring_light;
use pai_ring_loop::ring_mood::RingMood;
use serde_json::json;
use std::fs::File;
use std::io::{self, BufWriter, Write as _};
use std::path::Path;
use std::time::Duration;

/// The file in the lamp's folder.
pub const FILE: &str = "ring-film.jsonl";
/// The brightest a channel may be: the product's own (`--ring-channel-ceiling` in `pai-voice.service`; a test holds
/// the two together). `ring.json` goes up to 120.
const CEILING: u8 = 30;
/// How long a voice's loudness is said for (`VoiceLevel`'s declaration).
const LEVEL_LASTS_US: u64 = 250_000;

pub struct RingFilm {
    out: BufWriter<File>,
    face: Face,
    mood: RingMood,
    /// A hand on the head, read as the lamp's ring reads it.
    head: RingHead,
    /// A scene's clock, which the mood is stamped on in a scene.
    scene: Option<SceneNow>,
    voice: Subscriber,
    level: Subscriber,
    doing: Mood,
    loud: Option<(u8, u64)>,
    last: Option<String>,
}

impl RingFilm {
    pub fn on(bus: &Bus, bus_root: &Path, dir: &Path) -> io::Result<RingFilm> {
        let clock = Clock::attach(&clock_path(dir)).ok();
        Ok(RingFilm {
            out: BufWriter::new(File::create(dir.join(FILE))?),
            face: Face::new(),
            mood: match &clock {
                Some(clock) => RingMood::over(clock.bus(bus_root)?)?,
                None => RingMood::on(bus_root)?,
            },
            head: RingHead::on(bus_root)?,
            scene: clock.map(|clock| SceneNow { clock, last: None }),
            voice: bus.subscribe_typed(VoiceState::TOPIC, SOURCE, VoiceState::TYPE)?,
            level: bus.subscribe_typed(VoiceLevel::TOPIC, SOURCE, VoiceLevel::TYPE)?,
            doing: Mood::Resting,
            loud: None,
            last: None,
        })
    }

    /// The frame for `now_us`, kept if it isn't the one before.
    pub fn look(&mut self, given: &Given, now_us: u64) -> io::Result<()> {
        while let Some(message) = self.voice.recv(Duration::ZERO)? {
            if let Ok(said) = message.parse::<VoiceState>() {
                self.doing = doing(said.state);
            }
        }
        while let Some(message) = self.level.recv(Duration::ZERO)? {
            if let Ok(said) = message.parse::<VoiceLevel>() {
                self.loud = Some((said.level, now_us));
            }
        }
        let loud = self
            .loud
            .filter(|(_, at)| now_us.saturating_sub(*at) < LEVEL_LASTS_US)
            .map_or(0, |(level, _)| level);
        let mood_now = (self.scene.as_mut())
            .and_then(|scene| scene.at(now_us))
            .unwrap_or(now_us);
        let breath = self.mood.tick(mood_now);
        self.face.feels(self.mood.felt());
        self.face.breath(breath);
        self.face.hand(self.head.tick(now_us));
        let pixels = draw(&mut self.face, given, self.doing, loud, now_us);
        if self.last.as_ref() != Some(&pixels) {
            writeln!(
                self.out,
                "{}",
                json!({"at_unix_ms": unix_ms(), "pixels": pixels})
            )?;
            self.out.flush()?;
            self.last = Some(pixels);
        }
        Ok(())
    }
}

const SOURCE: &str = "ring_film";

/// A scene's time between two of its steps. The clock moves a look at a time, and a breath drawn on it would move in jumps: here
/// it goes on with the computer's time from the last step, never past the next one.
struct SceneNow {
    clock: Clock,
    /// The scene's time as last read, and the computer's then.
    last: Option<(u64, u64)>,
}

impl SceneNow {
    fn at(&mut self, now_us: u64) -> Option<u64> {
        let scene_us = self.clock.read().ok()?.monotonic_us;
        let (at, since) = match self.last {
            Some((at, since)) if at == scene_us => (at, since),
            _ => (scene_us, now_us),
        };
        self.last = Some((at, since));
        Some(
            at + now_us
                .saturating_sub(since)
                .min(LOOK_EVERY.as_micros() as u64),
        )
    }
}

/// The wall clock, as every message's header has it: a scene's joints are on the scene's own clock, so `at_us` wouldn't
/// put the arm and the light beside each other.
fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

fn doing(voice: Voice) -> Mood {
    match voice {
        Voice::Resting => Mood::Resting,
        Voice::Listening => Mood::Listening,
        Voice::Thinking => Mood::Thinking,
        Voice::Speaking => Mood::Speaking,
    }
}

/// The 32 pixels, six hex digits each, in the ring's own order.
fn draw(face: &mut Face, given: &Given, doing: Mood, loud: u8, now_us: u64) -> String {
    if let Some(red) = given.privacy_red {
        return format!("{red:02x}0000").repeat(pai_ring::PIXEL_COUNT);
    }
    if let Some(lit) = ring_light::lit(&given.light)
        && lit != face.lit()
    {
        face.light(lit);
    }
    face.pattern(given.pattern);
    face.feeling(given.feeling);
    face.fade(given.fade_ms, now_us);
    face.pixels(given.pixels.as_deref());
    face.render(doing, loud, now_us, CEILING)
        .iter()
        .map(|p| format!("{:02x}{:02x}{:02x}", p.red, p.green, p.blue))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{Light, LightPattern, PatternKind, WorldState};

    #[test]
    fn physical_mute_covers_speech_and_drops_on_reopen() {
        let mut face = Face::new();
        let mut g = given(5, None);
        for (at, red) in [(0, 2), (2_000_000, 10), (4_000_000, 2)] {
            assert_eq!(pai_ring::privacy_red(at), red);
            g.privacy_red = Some(red);
            assert_eq!(
                draw(&mut face, &g, Mood::Speaking, 100, at),
                format!("{red:02x}0000").repeat(32)
            );
        }
        g.privacy_red = None;
        assert_ne!(
            draw(&mut face, &g, Mood::Speaking, 100, 4_100_000),
            "020000".repeat(32)
        );
    }

    fn given(level: u8, pattern: Option<LightPattern>) -> Given {
        Given {
            light: Light {
                on: true,
                colour: "white".to_owned(),
                level,
            },
            pattern: pattern.map(|pattern| (pattern, 0)),
            ..Given::default()
        }
    }

    /// The brightest channel over `seconds`, as the lamp's face draws it from rest.
    fn brightest(given: &Given, doing: Mood, seconds: u64) -> (u8, u8) {
        let mut face = Face::new();
        let mut seen = (u8::MAX, 0);
        for tick in 0..(seconds + 6) * 40 {
            let frame = draw(&mut face, given, doing, 0, 1_000_000 + tick * 25_000);
            let top = (0..frame.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(&frame[at..at + 2], 16).unwrap())
                .max()
                .unwrap();
            // Settled first: the face eases into its light.
            if tick >= 240 {
                seen = (seen.0.min(top), seen.1.max(top));
            }
        }
        seen
    }

    #[test]
    fn the_ceiling_is_the_products() {
        let unit = include_str!("../../../deploy/product/pai-voice.service");
        let said = unit
            .split_whitespace()
            .skip_while(|word| *word != "--ring-channel-ceiling")
            .nth(1);
        assert_eq!(said, Some(CEILING.to_string().as_str()));
    }

    #[test]
    fn the_frames_are_the_lamps_own_face() {
        let plain = given(3, None);
        let mut ours = Face::new();
        let mut lamps = Face::new();
        lamps.light(ring_light::lit(&plain.light).unwrap());
        for tick in 0..400u64 {
            let at = 1_000_000 + tick * 25_000;
            lamps.pattern(None);
            lamps.fade(None, at);
            lamps.pixels(None);
            let theirs: String = lamps
                .render(Mood::Resting, 0, at, CEILING)
                .iter()
                .map(|p| format!("{:02x}{:02x}{:02x}", p.red, p.green, p.blue))
                .collect();
            assert_eq!(draw(&mut ours, &plain, Mood::Resting, 0, at), theirs);
        }
    }

    /// In a scene the world says the mood on the scene's clock, not the computer's: the film's ring still feels it.
    #[test]
    fn a_feeling_said_on_a_scenes_clock_is_drawn() {
        let dir = crate::test_root().join(format!("ring-film-mood-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bus")).unwrap();
        // An hour from the computer's time.
        let at_us = pai_ipc::monotonic_us() + 3_600_000_000;
        let clock = Clock::create(&clock_path(&dir), at_us, 1_766_000_000_000).unwrap();
        let host = Bus::new(dir.join("bus")).unwrap();
        let mut film = RingFilm::on(&host, &dir.join("bus"), &dir).unwrap();
        let state = json!({"self": {"mood": {
            "energy": 0.5, "warmth": 0.5, "breath": {"phase": 0.0, "pace": 1.0, "at_us": at_us},
            "felt": {"kind": "sad", "until_us": at_us + 90_000_000},
        }}});
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut mood = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        mood.stamp_monotonic_clock();
        mood.publish_json(at_us, &state).unwrap();
        let given = given(3, None);
        let felt = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            film.look(&given, pai_ipc::monotonic_us()).unwrap();
            film.mood.felt().is_some()
        });
        assert!(felt, "the ring never felt it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_brighter_light_and_a_breath_show() {
        let (_, low) = brightest(&given(1, None), Mood::Resting, 6);
        let (_, high) = brightest(&given(5, None), Mood::Resting, 6);
        assert!(high > low, "level 5 at {high}, level 1 at {low}");
        let breath = LightPattern {
            kind: PatternKind::Breathe,
            period_ms: 4_000,
            low: 1,
        };
        let (down, up) = brightest(&given(5, Some(breath)), Mood::Resting, 8);
        assert!(up > down, "a breath from {down} to {up}");
    }
}
