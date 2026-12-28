//! What it does at once for a hand on its head: a "hm?" to a tap, a breath while a hand that stays puts
//! it to sleep, a sound of its waking to the button. Each is an act of the library, asked of `pai-act` as every
//! act is; its file says what it is. How it holds its head meanwhile, looking up or sinking, is
//! [`crate::alive`]'s.
//!
//! It goes by what `world/state` tells. A person did it, so the ask names the hand: no hold on the
//! lamp's own acts is on it. It answers now or not at all, so it is asked only while nothing else has
//! the head. Who puts it to sleep or wakes it from elsewhere, by a word, the app or the slide, gets no
//! sound, nor does a hand on its head that wakes it: somebody had sent it to sleep (contract 0.470).
use pai_msgs::{
    ActFrom, ActRequest, ActionKind, HEAD_SLEEP_US, OwnSound, SlideSaid, StepAction, StopBy,
    TouchEvent, TouchGesture, TouchIntent, TouchSource, VoiceMute, WorldView,
};

pub const HM: &str = "hm";
pub const FALLING_ASLEEP: &str = "falling_asleep";
pub const WAKING: &str = "waking";

/// The breath is asked for when a hand has been there this long: it is out as the sleep comes. Once the
/// sleep is there the lamp is mute, and what sounds ends too.
const BREATHES_US: u64 = HEAD_SLEEP_US - OwnSound::BREATH_MS as u64 * 1_000 - TO_THE_SPEAKER_US;
/// From the ask to the loudspeaker, through `pai-act`, the act's script and `pai-speak`. The old voice
/// began its breath as long before.
const TO_THE_SPEAKER_US: u64 = 100_000;

/// What the world says that these go by.
#[derive(Clone, Debug, Default)]
pub struct Told {
    touch: Option<TouchEvent>,
    mute: Option<VoiceMute>,
    /// When the newest stop was asked.
    stop_us: Option<u64>,
    /// Somebody is in the middle of a line to the lamp. A television's is none.
    talks: bool,
    slide_closed: bool,
    /// Since when a hand that counts towards its sleep is on its head: none that has stopped it, as `pai-controls` counts that
    /// one no further.
    held_us: Option<u64>,
}

impl Told {
    pub fn of(view: &WorldView) -> Option<Self> {
        let signals = view.signals.as_ref()?;
        let held = signals.held.iter();
        let stop = (signals.stop.as_ref()).filter(|stop| stop.by == StopBy::Touch);
        Some(Self {
            touch: signals.touch.clone(),
            mute: signals.mute,
            stop_us: signals.stop.as_ref().map(|stop| stop.at_us),
            talks: view.turn.as_ref().is_some_and(|turn| turn.of_a_talk),
            slide_closed: signals.slide == Some(SlideSaid::Closed),
            held_us: (held.filter(|hand| hand.source == TouchSource::Head))
                .find_map(|hand| hand.began_us)
                .filter(|came| stop.is_none_or(|stop| stop.said_us != *came)),
        })
    }
}

/// Whether `touch` is the button that lifts a sleep, as `pai-controls` asks it: a short press.
fn wakes(touch: &TouchEvent) -> bool {
    touch.source == TouchSource::Primary && touch.when_quiet == TouchIntent::Stop
}

#[derive(Clone, Debug, Default)]
pub struct Reflexes {
    /// The newest touch it has seen, by when it was told. None before the first look.
    touch_us: Option<u64>,
    /// Whether a person put the lamp to sleep. None before the first word of it.
    asleep: Option<bool>,
    /// When the button was pressed that lifts the sleep it is in.
    woken_by_us: Option<u64>,
    /// When it was last woken.
    woken_us: Option<u64>,
    /// It looked up at the last look, from a tap before.
    looked_up: bool,
    /// The newest hand on its head: when it came, and whether it looked up already then.
    hand: Option<(u64, bool)>,
    /// The newest hand that counts towards its sleep: when it came, and whether it may still breathe out for it.
    held: Option<(u64, bool)>,
}

impl Reflexes {
    /// The act to ask for at `now_us`, if one is due. `looks_up`: it looks up from a tap now. `free`:
    /// nothing has the head.
    pub fn step(
        &mut self,
        now_us: u64,
        told: &Told,
        looks_up: bool,
        free: bool,
    ) -> Option<ActRequest> {
        let looked_up = std::mem::replace(&mut self.looked_up, looks_up);
        let told_us = told.touch.as_ref().map_or(0, |touch| touch.stamp.at_us);
        let before_us = self.touch_us.replace(told_us);
        let touch = (told.touch.as_ref()).filter(|touch| {
            // What was so when this program began is no news.
            before_us.is_some_and(|before| before < told_us) && touch.enabled
        });
        let on_head = touch.filter(|touch| touch.source == TouchSource::Head);
        // Its touch and its tap can come in one picture: the hand counts from the first seen of it.
        if let Some(touch) = on_head
            && self.hand.is_none_or(|(came, _)| came != touch.began_us)
        {
            self.hand = Some((touch.began_us, looked_up));
        }
        let muted = told.mute.is_some_and(|mute| mute.muted);
        // A lamp that was muted or asleep as the hand came isn't put to sleep by it.
        // Kept over a gap in the hand's word: it is the same hand.
        if let Some(came) = told.held_us
            && self.held.is_none_or(|(before, _)| before != came)
        {
            self.held = Some((came, !muted));
        }
        let asleep = told.mute.map(|mute| mute.asleep());
        let was = match asleep {
            Some(asleep) => self.asleep.replace(asleep),
            None => self.asleep,
        };
        if was == Some(true)
            && let Some(hand) = touch.filter(|touch| wakes(touch) && !told.slide_closed)
        {
            self.woken_by_us = Some(hand.began_us);
        }
        match (was, asleep) {
            (Some(false), Some(true)) => self.woken_by_us = None,
            (Some(true), Some(false)) => {
                let hand_us = self.woken_by_us.take();
                // A plain mute in the sleep's place is no waking.
                if !muted {
                    self.woken_us = Some(now_us);
                    let hand_us = hand_us.filter(|_| free)?;
                    return Some(ask(WAKING, hand_us, now_us));
                }
            }
            _ => {}
        }
        if let Some((came, breathes @ true)) = &mut self.held {
            let there_us = now_us.saturating_sub(*came);
            let there = told.held_us == Some(*came);
            if free && !muted && there && (BREATHES_US..HEAD_SLEEP_US).contains(&there_us) {
                *breathes = false;
                return Some(ask(FALLING_ASLEEP, *came, now_us));
            }
        }
        let tap = on_head.filter(|touch| touch.gesture == TouchGesture::Tap)?;
        let since = |at_us: Option<u64>| at_us.is_some_and(|at_us| at_us >= tap.began_us);
        // The hand that woke it, or that stopped it, has its answer.
        let answered = since(self.woken_us) || since(told.stop_us);
        let looks_already = self.hand.is_some_and(|(_, already)| already);
        (free && !muted && !told.talks && !answered && !looks_already)
            .then(|| ask(HM, tap.began_us, now_us))
    }
}

/// `act`, for the hand that came at `hand_us`.
fn ask(act: &str, hand_us: u64, now_us: u64) -> ActRequest {
    ActRequest {
        id: format!("{act}-{hand_us}"),
        at_us: now_us,
        cause: None,
        asked_by: Some(format!("touch-{hand_us}")),
        from: ActFrom::Expression,
        action: StepAction {
            kind: ActionKind::Act,
            what: act.to_owned(),
            args: Default::default(),
            answers: None,
        },
        when: None,
        forgot_us: None,
        drawn: None,
        said_us: None,
        caller: None,
        task: None,
        piece: None,
        withheld: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const S: u64 = 1_000_000;

    struct Lamp {
        reflexes: Reflexes,
        view: Value,
        now_us: u64,
        looks_up: bool,
        free: bool,
    }

    impl Lamp {
        fn new() -> Self {
            let view = json!({"people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1, "people": [], "signals": {}});
            let mut lamp = Self {
                reflexes: Reflexes::default(),
                view,
                now_us: 10 * S,
                looks_up: false,
                free: true,
            };
            lamp.mute(false, false);
            assert_eq!(lamp.step(), None);
            lamp
        }

        fn step(&mut self) -> Option<String> {
            self.now_us += 20_000;
            let view: WorldView = serde_json::from_value(self.view.clone()).unwrap();
            let told = Told::of(&view).unwrap();
            let ask = self
                .reflexes
                .step(self.now_us, &told, self.looks_up, self.free)?;
            ask.check().unwrap();
            assert!(ask.asked_by.is_some(), "a person's");
            Some(ask.action.what)
        }

        fn mute(&mut self, muted: bool, asleep: bool) {
            let reason = if asleep { json!("sleep") } else { Value::Null };
            self.view["signals"]["mute"] = json!({"muted": muted, "reason": reason});
        }

        /// The hand came at `began_us`.
        fn hand(&mut self, gesture: &str, began_us: u64) -> Option<String> {
            self.touch(gesture, began_us);
            self.step()
        }

        fn touch(&mut self, gesture: &str, began_us: u64) {
            let at = self.now_us;
            let tap = gesture == "tap";
            self.view["signals"]["touch"] = json!({
                "stamp": {"clock_id": "c", "at_us": at, "sequence": at}, "session_id": "s",
                "reader_session_id": "r", "enabled": true, "source": "head", "name": "head",
                "contact_id": 1, "gesture": gesture, "when_speaking": "stop",
                "when_quiet": if tap { "attend" } else { "notice" }, "when_asleep": null,
                "began_us": began_us, "observed_us": at,
                "released_us": if tap { json!(at) } else { Value::Null }, "active_mask": 0,
                "active_names": [], "position": null, "toward_pad": null, "distance": 0.0,
                "speed": 0.0});
        }

        /// The button on its base, pressed and let go.
        fn button(&mut self, began_us: u64) -> Option<String> {
            self.touch("tap", began_us);
            let touch = &mut self.view["signals"]["touch"];
            (touch["source"], touch["name"]) = (json!("primary"), json!("primary"));
            touch["when_quiet"] = json!("stop");
            self.step()
        }

        /// A hand comes to its head and stays: when.
        fn holds(&mut self) -> u64 {
            let came = self.now_us;
            self.view["signals"]["held"] =
                json!([{"source": "head", "name": "head", "contact_id": 7, "began_us": came}]);
            came
        }

        /// What it asks for until `at_us`, and when.
        fn until(&mut self, at_us: u64) -> Vec<(String, u64)> {
            let mut asked = Vec::new();
            while self.now_us + 20_000 <= at_us {
                asked.extend(self.step().map(|act| (act, self.now_us)));
            }
            asked
        }

        /// It looks up at the hand from its touch on, as its head does.
        fn taps(&mut self) -> Option<String> {
            let began_us = self.now_us;
            let already = std::mem::replace(&mut self.looks_up, true);
            assert_eq!(self.hand("touch", began_us), None);
            self.now_us += 100_000;
            let asked = self.hand("tap", began_us);
            self.looks_up |= already;
            asked
        }
    }

    #[test]
    fn a_tap_gets_one_hm_until_it_has_looked_down_again() {
        let mut lamp = Lamp::new();
        assert_eq!(lamp.taps().as_deref(), Some(HM));
        assert_eq!(lamp.step(), None, "told once");
        assert_eq!(lamp.taps(), None, "it looks up already");
        lamp.looks_up = false;
        lamp.step();
        assert_eq!(lamp.taps().as_deref(), Some(HM));
    }

    #[test]
    fn a_tap_gets_none_that_has_its_answer_or_comes_beside_something_else() {
        let mut talks = Lamp::new();
        talks.view["turn"] = json!({"state": "speaking", "since_us": 1, "of_a_talk": true});
        assert_eq!(talks.taps(), None);
        // A television talks on: nobody's line to the lamp.
        let mut television = Lamp::new();
        television.view["turn"] = json!({"state": "speaking", "since_us": 1});
        assert_eq!(television.taps().as_deref(), Some(HM));
        let mut plays = Lamp::new();
        plays.free = false;
        assert_eq!(plays.taps(), None);
        let mut muted = Lamp::new();
        muted.mute(true, false);
        assert_eq!(muted.taps(), None);
        // The hand that stopped its words.
        let mut stopped = Lamp::new();
        let began_us = stopped.now_us;
        stopped.hand("touch", began_us);
        stopped.view["signals"]["stop"] =
            json!({"id": "touch-1", "by": "touch", "said_us": began_us, "at_us": stopped.now_us});
        assert_eq!(stopped.hand("tap", began_us), None);
        stopped.now_us += S;
        assert_eq!(stopped.taps().as_deref(), Some(HM));
    }

    /// The world can tell a hand's touch and its tap in one picture: whether the lamp looked up already
    /// is this hand's, not the one's before.
    #[test]
    fn a_tap_whose_touch_was_never_told_goes_by_its_own_hand() {
        let mut lamp = Lamp::new();
        assert_eq!(lamp.taps().as_deref(), Some(HM));
        assert_eq!(lamp.taps(), None, "it looks up already");
        lamp.looks_up = false;
        lamp.step();
        let began_us = lamp.now_us;
        assert_eq!(lamp.hand("tap", began_us).as_deref(), Some(HM));
        lamp.looks_up = true;
        lamp.step();
        let began_us = lamp.now_us;
        assert_eq!(lamp.hand("tap", began_us), None, "it looks up already");
    }

    #[test]
    fn it_breathes_out_while_the_hand_still_puts_it_to_sleep() {
        let mut lamp = Lamp::new();
        let came = lamp.holds();
        assert_eq!(lamp.until(came + BREATHES_US - 20_000), []);
        let asked = lamp.until(came + HEAD_SLEEP_US - 20_000);
        assert_eq!(asked, [(FALLING_ASLEEP.to_owned(), came + BREATHES_US)]);
        lamp.mute(true, true);
        assert_eq!(lamp.until(came + 5 * S), [], "and not as the sleep comes");
    }

    /// It had stopped the lamp's words, and `pai-controls` asks no sleep for it. A stop that was said meanwhile is no hand's.
    #[test]
    fn no_breath_for_the_hand_that_stopped_it() {
        for (by, breathes) in [("touch", 0), ("said", 1)] {
            let mut lamp = Lamp::new();
            let came = lamp.holds();
            lamp.until(came + 100_000);
            lamp.view["signals"]["stop"] =
                json!({"id": "touch-1", "by": by, "said_us": came, "at_us": came + 60_000});
            assert_eq!(lamp.until(came + 5 * S).len(), breathes, "{by}");
        }
    }

    #[test]
    fn no_breath_for_a_hand_that_puts_nothing_to_sleep() {
        // Let go before, or told apart as a pet.
        let mut lamp = Lamp::new();
        let came = lamp.holds();
        lamp.until(came + 2 * S);
        lamp.view["signals"]["held"] = json!([]);
        assert_eq!(lamp.until(came + 5 * S), []);
        // The hand that woke it stays, and its word has a gap.
        let mut woken = Lamp::new();
        woken.mute(true, true);
        woken.step();
        let came = woken.holds();
        woken.until(came + S);
        assert_eq!(woken.hand("stroke", came), None);
        woken.mute(false, false);
        assert_eq!(woken.step(), None);
        let held = woken.view["signals"]["held"].take();
        woken.view["signals"]["held"] = json!([]);
        woken.step();
        woken.view["signals"]["held"] = held;
        assert_eq!(woken.until(came + 5 * S), []);
        // Muted, or in a move.
        let mut muted = Lamp::new();
        muted.mute(true, false);
        let came = muted.holds();
        assert_eq!(muted.until(came + 5 * S), []);
        let mut moves = Lamp::new();
        moves.free = false;
        let came = moves.holds();
        assert_eq!(moves.until(came + 5 * S), []);
        // Another hand than the head's.
        let mut button = Lamp::new();
        let came = button.holds();
        button.view["signals"]["held"][0]["source"] = json!("primary");
        assert_eq!(button.until(came + 5 * S), []);
    }

    /// The button is somebody's plain wish that it be awake, and gets a sound. A hand that woke it gets none, however long it
    /// stays, nor does anybody who wakes it from elsewhere: somebody had sent it to sleep (contract 0.470).
    #[test]
    fn the_button_that_wakes_it_gets_one_sound_and_nobody_else_does() {
        let asleep = || {
            let mut lamp = Lamp::new();
            lamp.mute(true, true);
            assert_eq!(lamp.step(), None);
            lamp
        };
        let mut lamp = asleep();
        let began_us = lamp.now_us;
        assert_eq!(lamp.button(began_us), None, "not awake yet");
        lamp.mute(false, false);
        assert_eq!(lamp.step().as_deref(), Some(WAKING));
        assert_eq!(lamp.step(), None);
        assert_eq!(lamp.button(began_us), None);
        // Told in one picture with its waking.
        let mut lamp = asleep();
        let began_us = lamp.now_us;
        lamp.mute(false, false);
        assert_eq!(lamp.button(began_us).as_deref(), Some(WAKING));
        // By a hand on its head, short or staying. It has its answer by that, and the next one gets its "hm?" again.
        for gesture in ["tap", "stroke"] {
            let mut lamp = asleep();
            let began_us = lamp.now_us;
            assert_eq!(lamp.hand(gesture, began_us), None, "asleep");
            lamp.mute(false, false);
            assert_eq!(lamp.step(), None, "{gesture}: awake");
            assert_eq!(lamp.hand("tap", began_us), None, "{gesture}: the same hand");
            lamp.now_us += S;
            assert_eq!(lamp.hand("tap", lamp.now_us).as_deref(), Some(HM));
        }
        // By the app, or by a word of the gate's alone.
        let mut lamp = asleep();
        lamp.mute(false, false);
        assert_eq!(lamp.step(), None);
        // By the slide, also after a press that could not wake it.
        let mut lamp = asleep();
        lamp.view["signals"]["slide"] = json!("closed");
        let began_us = lamp.now_us;
        assert_eq!(lamp.button(began_us), None);
        lamp.view["signals"]["slide"] = json!("open");
        lamp.mute(false, false);
        assert_eq!(lamp.step(), None);
        // Muted in the sleep's place it isn't awake.
        let mut lamp = asleep();
        lamp.button(lamp.now_us);
        lamp.mute(true, false);
        assert_eq!(lamp.step(), None);
        lamp.mute(false, false);
        assert_eq!(lamp.step(), None);
    }

    /// `pai-gate` begins again at night: for a moment the world tells no mute.
    #[test]
    fn a_word_that_is_missing_for_a_moment_wakes_nobody() {
        let mut lamp = Lamp::new();
        lamp.mute(true, true);
        lamp.step();
        lamp.view["signals"].as_object_mut().unwrap().remove("mute");
        assert_eq!(lamp.step(), None);
        lamp.mute(true, true);
        assert_eq!(lamp.step(), None);
    }

    #[test]
    fn what_was_so_as_it_began_is_no_news() {
        let mut lamp = Lamp::new();
        lamp.reflexes = Reflexes::default();
        lamp.mute(true, true);
        assert_eq!(lamp.hand("tap", 1), None);
        assert_eq!(lamp.step(), None);
    }
}
