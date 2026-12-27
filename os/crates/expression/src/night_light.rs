//! A hand that touches a sleeping lamp for a moment: a little light, and it sleeps on. The next one puts it out.
//!
//! Somebody sent the lamp to sleep, so a short touch is no wish for its company: it opens neither its eyes nor its ears,
//! says nothing and moves nothing. A hand that stays on its head, or the button, wakes it (`pai-controls`). Whether it is
//! dark nobody knows, as its eyes are shut, so a touch means the same by day.
//!
//! The light is lent. It is asked for anew for as long as it is to stand and is gone with the asking, so the light the
//! person has, and one they put out, are as they were.
use crate::{glow, reflexes::Told};
use pai_msgs::{ActRequest, Light, TouchGesture, TouchSource};

/// What it is asked for.
pub const CAUSE: &str = "hand";

/// The light a hand asked for of a lamp asleep.
#[derive(Clone, Debug, Default)]
pub struct NightLight {
    /// The newest touch it has seen, by when it was told. None before the first look: what was so then is no news.
    touch_us: Option<u64>,
    /// The ask that stands, and when it was last said.
    lent: Option<(ActRequest, u64)>,
}

impl NightLight {
    /// What to ask of the ring at `now_us`, over the light the person `has`.
    pub fn step(
        &mut self,
        now_us: u64,
        clock_id: &str,
        told: &Told,
        has: Option<&Light>,
    ) -> Option<ActRequest> {
        let told_us = told.touch.as_ref().map_or(0, |touch| touch.stamp.at_us);
        let news = (self.touch_us.replace(told_us)).is_some_and(|before| before < told_us);
        if !told.put_to_sleep() {
            self.lent = None;
            return None;
        }
        let touch = told.touch.as_ref().filter(|touch| {
            let on_head = touch.source == TouchSource::Head;
            news && touch.enabled && on_head && touch.gesture == TouchGesture::Tap
        });
        if let Some(touch) = touch {
            if self.lent.take().is_some() {
                return None;
            }
            let id = glow::ask_id(CAUSE, clock_id, now_us);
            let lit = has.is_some_and(|light| light.on);
            let light = Light {
                on: !lit,
                colour: "warm".to_owned(),
                level: 1,
            };
            let mut ask = glow::ask(id, CAUSE, now_us, &light, None, None, glow::HOLDS_US);
            if lit {
                ask.action.what = "off".to_owned();
                ask.action.args.remove("level");
            }
            ask.asked_by = Some(format!("touch-{}", touch.began_us));
            self.lent = Some((ask, 0));
        }
        let (ask, said_us) = self.lent.as_mut()?;
        if now_us.saturating_sub(*said_us) < glow::RENEW_US {
            return None;
        }
        (*said_us, ask.at_us) = (now_us, now_us);
        Some(ask.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::WorldView;
    use serde_json::{Value, json};

    const S: u64 = 1_000_000;

    struct Lamp {
        night: NightLight,
        view: Value,
        now_us: u64,
        has: Option<Light>,
    }

    impl Lamp {
        fn asleep() -> Self {
            let mut lamp = Self {
                night: NightLight::default(),
                view: json!({"people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                    "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                    "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                    "privacy": "open", "muted": true, "quiet_hours": false, "room": "quiet",
                    "at_ms": 1, "seq": 1, "people": [],
                    "signals": {"mute": {"muted": true, "reason": "sleep"}}}),
                now_us: 10 * S,
                has: None,
            };
            assert_eq!(lamp.look(), None);
            lamp
        }

        fn look(&mut self) -> Option<ActRequest> {
            self.now_us += 100_000;
            let view: WorldView = serde_json::from_value(self.view.clone()).unwrap();
            let told = Told::of(&view).unwrap();
            let ask = (self.night).step(self.now_us, "boot", &told, self.has.as_ref());
            if let Some(ask) = &ask {
                ask.check().unwrap();
                assert!(ask.asked_by.is_some(), "a person's");
            }
            ask
        }

        /// What it asks for in the look after `gesture` of `source`, and in the five seconds after that.
        fn hand(&mut self, source: &str, gesture: &str) -> (Option<String>, usize) {
            let at_us = self.now_us + 1;
            let quiet = if source == "head" { "attend" } else { "stop" };
            self.view["signals"]["touch"] = json!({
                "stamp": {"clock_id": "boot", "at_us": at_us, "sequence": 1}, "session_id": "controls",
                "reader_session_id": "reader", "enabled": true, "source": source, "name": source,
                "contact_id": 1, "gesture": gesture, "when_speaking": quiet, "when_quiet": quiet,
                "when_asleep": null, "began_us": at_us - 300_000, "observed_us": at_us,
                "released_us": at_us, "active_mask": 0, "active_names": [], "position": null,
                "toward_pad": null, "distance": 0.0, "speed": 0.0,
            });
            let first = self.look();
            let first = first.map(|ask| {
                format!(
                    "{} {}",
                    ask.action.what,
                    ask.action.args.contains_key("level")
                )
            });
            (first, (0..50).filter(|_| self.look().is_some()).count())
        }
    }

    #[test]
    fn a_short_touch_lends_a_little_light_and_the_next_takes_it_back() {
        let mut lamp = Lamp::asleep();
        for _ in 0..3 {
            let (light, again) = lamp.hand("head", "tap");
            assert_eq!(light.as_deref(), Some("warm true"));
            assert!(
                again >= 8,
                "{again}: it stands for as long as nobody touches it"
            );
            assert_eq!(lamp.hand("head", "tap"), (None, 0));
        }
        // A light that burns goes out, and theirs is back with the next.
        lamp.has = Some(Light {
            on: true,
            colour: "white".into(),
            level: 4,
        });
        assert_eq!(lamp.hand("head", "tap").0.as_deref(), Some("off false"));
        assert_eq!(lamp.hand("head", "tap"), (None, 0));
    }

    #[test]
    fn no_other_hand_and_no_lamp_that_is_awake_lends_one() {
        let mut lamp = Lamp::asleep();
        for (source, gesture) in [("head", "touch"), ("head", "stroke"), ("primary", "tap")] {
            assert_eq!(lamp.hand(source, gesture), (None, 0), "{source} {gesture}");
        }
        for mute in [
            json!({"muted": false}),
            json!({"muted": true, "muted_by": "button"}),
        ] {
            lamp.view["signals"]["mute"] = json!({"muted": true, "reason": "sleep"});
            assert!(lamp.hand("head", "tap").0.is_some());
            lamp.view["signals"]["mute"] = mute.clone();
            assert_eq!(
                (0..20).filter_map(|_| lamp.look()).count(),
                0,
                "gone as it wakes: {mute}"
            );
            assert_eq!(lamp.hand("head", "tap"), (None, 0), "{mute}");
        }
        lamp.view["signals"]["mute"] = json!({"muted": true, "reason": "sleep"});
        lamp.view["signals"]["slide"] = json!("closed");
        assert_eq!(lamp.hand("head", "tap"), (None, 0), "the slide");
    }
}
