//! What pai-attention takes from the lamp's one picture (`world/state`), the
//! only thing it reads.
//!
//! `pai-world` says the picture at every change and once a second, and keeps
//! each signal in it until a newer one, so the same look, name and word of the
//! mind come many times: each is taken once, by when it was said. An open line
//! counts each time, as a mouth seen to move later still tells who says it.
//!
//! The mind's word said again can be a second old by the time it is read. How
//! long ago the mind chose what it attends to, and took the picture that shows
//! it, is counted once, as it comes: counted at each repeat, an old choice
//! would look newer than whoever came after it.
use crate::Attention;
use pai_msgs::{
    Actor, CallKind, MindState, Room, SaidBy, SaidTo, ThoughtAttends, TurnState, WorldSignals,
    WorldView,
};

/// How sure `pai-name` is, in percent, when the head turns to its name, once for each hearing. The light
/// lifts sooner; a turn of the head at nobody is seen by the whole room.
const TURNS_AT: u8 = 90;

/// What was taken from the pictures so far.
#[derive(Clone, Debug, Default)]
pub struct WorldIn {
    /// Whether a picture has come since this program began.
    begun: bool,
    /// When the newest look of the eyes, and the newest name, were said.
    look_at: Option<u64>,
    name_at: Option<u64>,
    /// The hearing that was surely the name last.
    called: Option<u64>,
    /// When the mind said the newest word taken (`MindState::at_us`).
    mind_at: Option<u64>,
    /// What it attends to, and on this part's own clock when it last chose that,
    /// when the picture it names was taken and when it first chose it.
    attends: Option<(ThoughtAttends, u64, Option<u64>, u64)>,
    /// The line settled as said to the lamp while it was still being said: who
    /// says it is let go of as it ends.
    said_to_it: Option<String>,
}

/// Whether what was said at `at_us`, or the hearing, is another than the last, which it becomes.
fn another(last: &mut Option<u64>, at_us: u64) -> bool {
    last.replace(at_us) != Some(at_us)
}

impl WorldIn {
    /// Gives `attention` what is new in `view`, read at `now_us` on this part's
    /// own clock. True if the eyes have looked again, at nobody too.
    pub fn feed(&mut self, attention: &mut Attention, view: &WorldView, now_us: u64) -> bool {
        attention.conversation(view.state.conversation_open);
        attention.room_busy(view.state.room == Room::Busy);
        attention.here(view.here.map(|here| here.someone));
        attention.lamp_speaks(view.lamp.as_ref().is_some_and(|lamp| {
            lamp.doing
                .iter()
                .any(|act| act.who == Actor::Voice && act.what == "speaking")
        }));
        let first = !std::mem::replace(&mut self.begun, true);
        let Some(signals) = &view.signals else {
            return false;
        };
        let looked = match &signals.faces {
            Some(look) if another(&mut self.look_at, look.at_us) => {
                attention.people(&view.people, now_us);
                attention.faces_aged(&look.it, now_us);
                true
            }
            _ => false,
        };
        // Where the head of someone whose face is out of the picture must be,
        // to look up at.
        attention.body(signals.body.as_ref().map(|body| (&body.it, body.at_us)));
        self.called(attention, signals, first, now_us);
        // Who said a line that called, by its own entry: it is told as the line ends, or once its last lips are read.
        for told in view.happened.iter().flat_map(|told| &told.entries) {
            let (Some(line), Some(heard)) = (&told.r#ref, &told.heard) else {
                continue;
            };
            match heard.said_by() {
                SaidBy::Somebody { face, .. } => attention.line_said(line, Some(face)),
                SaidBy::NobodyInView => attention.line_said(line, None),
                // Nobody can tell: the guess stays.
                SaidBy::CantTell => {}
            }
        }
        // A line as it begins, before any word of it is known: who says it is
        // looked at, which shows them the lamp heard.
        if let Some(turn) = &signals.turn {
            if turn.may_ask() {
                attention.line_heard(&turn.line, now_us);
            } else if turn.words == Some(false) || self.said_to_it.as_ref() == Some(&turn.line) {
                // Room sound, no words: nobody said a line. Or one to the
                // lamp, which is over now.
                attention.line_settled(&turn.line);
            }
        } else if let Some(line) = self.said_to_it.take() {
            // The voice is gone in the middle of it: its end is never told.
            attention.line_settled(&line);
        }
        if let Some(mind) = &signals.mind {
            self.attends(attention, mind, now_us);
        }
        looked
    }

    /// The lamp's name, at the first word that is sure of it, still being said or
    /// over, and a line called by it, as `pai-call` judged it. Who called is the
    /// face seen as it is read. In the `first` picture both are from before this
    /// program began, and nobody is turned to for them.
    fn called(
        &mut self,
        attention: &mut Attention,
        signals: &WorldSignals,
        first: bool,
        now_us: u64,
    ) {
        if let Some(name) = &signals.name
            && another(&mut self.name_at, name.at_us)
            && name.sure_percent >= TURNS_AT
        {
            // Each sure word of a name still being said may move the pick: a mouth is seen a
            // moment later. The last word turns the head only where none of its hearing has.
            // 0 is a writer that doesn't say which hearing.
            let unheard = name.hearing != 0 && another(&mut self.called, name.hearing);
            if (name.rising || unheard) && !first {
                let ago_ms = name.at_us.saturating_sub(name.began_us) / 1_000;
                attention.name_rising(u32::try_from(ago_ms).unwrap_or(u32::MAX), now_us);
            }
        }
        if let Some(verdict) = &signals.verdict {
            if verdict.kind == Some(CallKind::Start) {
                if first {
                    attention.line_called_before(&verdict.line);
                } else {
                    attention.line_called(&verdict.line, now_us);
                }
            }
            // Open before it is settled is the lamp's already; for whom else it was is told as it settles.
            let the_lamp = if verdict.called.open {
                Some(true)
            } else {
                use SaidTo::{Person, Pet, Phone, Themselves};
                let others = matches!(verdict.said_to, Some(Person | Phone | Themselves | Pet));
                (verdict.settled && others).then_some(false)
            };
            attention.line_was_for(&verdict.line, the_lamp);
            if verdict.settled {
                // The lamp's name settles a line before the rest of it is said.
                let goes_on = signals.turn.as_ref().is_some_and(|turn| {
                    turn.line == verdict.line && turn.state != TurnState::Ended
                });
                if verdict.called.open && goes_on {
                    self.said_to_it = Some(verdict.line.clone());
                } else {
                    attention.line_settled(&verdict.line);
                }
            }
        }
    }

    fn attends(&mut self, attention: &mut Attention, mind: &MindState, now_us: u64) {
        // The same word again is no sign that the mind still speaks.
        if !another(&mut self.mind_at, mind.at_us) {
            return;
        }
        let Some(said) = &mind.attends else {
            self.attends = None;
            attention.attends_to_nothing();
            return;
        };
        if self.attends.as_ref().is_none_or(|(was, ..)| was != said) {
            // Both on the mind's own clock, so the age is right on any other.
            let at = |at: u64| now_us.saturating_sub(mind.at_us.saturating_sub(at));
            self.attends = Some((
                said.clone(),
                at(said.said_at_us.unwrap_or(said.since_us)),
                said.seen_at_us.map(at),
                at(said.since_us),
            ));
        }
        if let Some((said, chosen, taken, named)) = &self.attends {
            attention.attends_aged(
                said,
                taken.map(|at| now_us.saturating_sub(at)),
                Some(now_us.saturating_sub(*chosen)),
                Some(now_us.saturating_sub(*named)),
                now_us,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::Faces;
    use serde_json::json;

    const S: u64 = 1_000_000;
    const T0: u64 = 1_000 * S;
    /// The mind's clock is behind this part's, as on a desk.
    const BEHIND: u64 = 900 * S;

    /// The picture with `signals` in it.
    fn picture(signals: serde_json::Value) -> WorldView {
        let view: WorldView = serde_json::from_value(json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1, "signals": signals,
        }))
        .unwrap();
        view.check().unwrap();
        view
    }

    /// The picture with the mind's word of `at_us`, its own clock's time, in it.
    fn view(at_us: u64, attends: Option<serde_json::Value>) -> WorldView {
        picture(json!({ "mind": {
            "at_us": at_us, "thinking": true, "since_us": 1, "attends": attends,
        } }))
    }

    fn mug(since_us: u64) -> Option<serde_json::Value> {
        Some(json!({
            "step": "s-1", "to": "thing", "since_us": since_us, "seen_at_us": since_us,
            "at": { "x": 0.75, "y": 0.5 },
        }))
    }

    fn look(attention: &mut Attention, at: u64) {
        let faces: Faces = serde_json::from_value(json!({ "faces": [{
            "id": "a", "xmin": 0.4, "ymin": 0.3, "xmax": 0.6, "ymax": 0.5,
            "confidence": 0.9, "looking": true,
        }] }))
        .unwrap();
        attention.faces(&faces, at);
    }

    /// Somebody comes 500 ms after the stream chose the mug, and its word comes
    /// again a second later, read late: they are still news to it.
    #[test]
    fn a_choice_said_again_stays_older_than_whoever_came_after_it() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let its = T0 - BEHIND;
        world.feed(&mut attention, &view(its, mug(its)), T0);
        let aim = attention.aim(T0);
        assert_eq!(aim.thing.map(|thing| thing.look), Some(1));
        look(&mut attention, T0 + S / 2);
        assert!(!attention.aim(T0 + S / 2).let_go, "they have just come");
        for second in 1..=5 {
            let read = T0 + second * S + 900_000;
            world.feed(&mut attention, &view(its + second * S, mug(its)), read);
            look(&mut attention, read);
            let aim = attention.aim(read);
            assert!(!aim.let_go, "second {second}");
            assert_eq!(aim.thing, None, "second {second}");
        }
    }

    /// Said again it is the same look, its picture older each time.
    #[test]
    fn a_thing_said_again_is_one_look_and_its_picture_ages() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let its = T0 - BEHIND;
        for second in 0..4 {
            let read = T0 + second * S;
            world.feed(&mut attention, &view(its + second * S, mug(its - S)), read);
            let thing = attention.aim(read).thing.unwrap();
            assert_eq!(
                (thing.look, u64::from(thing.age_ms)),
                (1, 1_000 + 1_000 * second)
            );
        }
    }

    /// Named again with a newer picture it is another look at the thing the stream turned to
    /// then: the aim says since when.
    #[test]
    fn a_thing_named_again_says_when_the_stream_turned_to_it() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let its = T0 - BEHIND;
        for second in 0..4 {
            let read = T0 + second * S;
            let mut mug = mug(its - S).unwrap();
            mug["said_at_us"] = json!(its + second * S);
            mug["seen_at_us"] = json!(its + second * S);
            world.feed(&mut attention, &view(its + second * S, Some(mug)), read);
            let thing = attention.aim(read).thing.unwrap();
            assert_eq!(u64::from(thing.look), 1 + second);
            assert_eq!(thing.named_ms.map(u64::from), Some(1_000 + 1_000 * second));
        }
    }

    /// A mind that can't think, or attends to nothing it has named, lets the
    /// head go at once; one that speaks no more does as its last word runs out,
    /// however often the picture repeats it.
    #[test]
    fn a_mind_that_stops_holds_the_head_on_nothing() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let its = T0 - BEHIND;
        world.feed(&mut attention, &view(its, mug(its)), T0);
        assert!(attention.aim(T0).thing.is_some());
        world.feed(&mut attention, &view(its + S, None), T0 + S);
        assert_eq!(attention.aim(T0 + S).thing, None);
        world.feed(&mut attention, &view(its + 2 * S, mug(its)), T0 + 2 * S);
        assert!(attention.aim(T0 + 2 * S).thing.is_some());
        for second in 3..=6 {
            let read = T0 + second * S;
            world.feed(&mut attention, &view(its + 2 * S, mug(its)), read);
        }
        assert_eq!(attention.aim(T0 + 6 * S).thing, None);
    }

    /// Somebody at the desk who looks at the lamp, in a look of `at_us`.
    fn someone(at_us: u64) -> serde_json::Value {
        json!({ "at_us": at_us, "faces": [{
            "id": "a", "xmin": 0.4, "ymin": 0.3, "xmax": 0.6, "ymax": 0.5,
            "confidence": 0.9, "looking": true,
        }], "age_ms": 120 })
    }

    /// One look is taken once, however often the picture is said, and a look at
    /// nobody is a look too: the head is aimed after each.
    #[test]
    fn a_look_is_taken_once_however_often_the_picture_is_said() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let mut feed = |signals, now_us| world.feed(&mut attention, &picture(signals), now_us);
        assert!(feed(json!({ "faces": someone(T0) }), T0));
        for again in 1..=3 {
            assert!(!feed(json!({ "faces": someone(T0) }), T0 + again * 50_000));
        }
        assert!(feed(
            json!({ "faces": { "at_us": T0 + S, "faces": [] } }),
            T0 + S
        ));
        assert!(!feed(json!({}), T0 + 2 * S));
        assert!(!feed(json!({}), T0 + 3 * S));
    }

    /// A call the picture held when this program began was before it, and turns
    /// the head to nobody; the next line's does, once. Kept in the picture, it
    /// makes nobody the caller a second time.
    #[test]
    fn a_call_from_before_it_began_is_not_answered_and_the_next_is_once() {
        let called = |line: &str| {
            json!({ "line": line, "called": { "open": true, "why": "name" }, "waited_ms": 0,
                    "at_us": T0, "kind": "start", "settled": true })
        };
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let mut why = |line: &str, now_us| {
            let said = json!({ "faces": someone(now_us), "verdict": called(line) });
            world.feed(&mut attention, &picture(said), now_us);
            attention.focus(now_us).why
        };
        assert_ne!(why("l1", T0), Some(crate::Why::Called));
        assert_ne!(why("l1", T0 + S), Some(crate::Why::Called));
        assert_eq!(why("l2", T0 + 2 * S), Some(crate::Why::Called));
        let over = T0 + 3 * S + crate::CALLED_US;
        assert_ne!(why("l2", over), Some(crate::Why::Called));
    }

    /// The first sure word of a hearing makes the caller the focus, whether the name is
    /// still being said or over, and no later word of it does; one the picture held before
    /// this program began does not.
    #[test]
    fn a_hearing_is_taken_once_at_its_first_sure_word_and_not_from_before_it_began() {
        let name = |at_us: u64, hearing: u64, percent: u8, rising: bool| json!({ "hearing": hearing, "began_us": at_us - 100_000, "at_us": at_us, "sure_percent": percent, "rising": rising });
        let called = Some(crate::Why::Called);
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let mut why = |at_us, hearing, percent, rising, now_us| {
            let said =
                json!({ "faces": someone(now_us), "name": name(at_us, hearing, percent, rising) });
            world.feed(&mut attention, &picture(said), now_us);
            attention.focus(now_us).why
        };
        assert_ne!(why(T0, 1, 95, true, T0), called);
        // Told again when it is over: the same hearing as before this began.
        assert_ne!(why(T0 + S, 1, 95, false, T0 + S), called);
        // Only like the name while it was said, sure once it is over.
        assert_ne!(why(T0 + 2 * S, 2, 50, true, T0 + 2 * S), called);
        assert_eq!(why(T0 + 3 * S, 2, 95, false, T0 + 3 * S), called);
        // Its last word makes no second glance.
        let over = T0 + 4 * S + crate::RISING_US;
        assert_ne!(why(T0 + 3 * S + 1, 2, 99, false, over), called);
        assert_eq!(why(over, 3, 95, true, over), called);
        let past = over + crate::RISING_US + S;
        assert_ne!(why(over + 1, 3, 95, false, past), called);
        // Today's ear, as before: a first sign that is sure and a surer word of it still being
        // said each turn the head; its last word doesn't.
        let (a, b, c) = (
            past + S,
            past + S + crate::RISING_US + 1,
            past + 2 * S + 2 * crate::RISING_US,
        );
        assert_eq!(why(a, 4, 92, true, a), called);
        assert_eq!(why(a + 1, 4, 99, true, b), called);
        assert_ne!(why(a + 2, 4, 99, false, c), called);
        // Something only like it, for which the light lifts, turns no head.
        let like =
            json!({ "began_us": over, "at_us": over + 1, "sure_percent": 89, "rising": true });
        let said = json!({ "faces": someone(over + 1), "name": like });
        world.feed(&mut attention, &picture(said), over + 1);
        assert_ne!(attention.focus(over + 1).why, called);
    }

    /// "Hey Lamp, ..." is called and settled by its name, in the first picture
    /// that has the line or in the middle of it. Who says it is held to the
    /// line's end, also when another word of the lamp's has taken the verdict's
    /// place by then. One settled as not for the lamp lets them go at once.
    #[test]
    fn a_line_to_the_lamp_keeps_who_says_it_until_it_ends() {
        let mut faces = someone(T0);
        faces["faces"][0]["speaking"] = json!({ "state": "yes", "score": 0.05 });
        let turn = |state: &str| json!({ "line": "l1", "state": state, "since_us": T0 });
        let settled = |line: &str, open: bool| {
            let called = if open {
                json!({ "open": true, "why": "name" })
            } else {
                json!({ "open": false })
            };
            let mut verdict = json!({ "line": line, "called": called, "waited_ms": 0,
                                      "at_us": T0, "settled": true });
            if open {
                verdict["kind"] = json!("start");
            }
            verdict
        };
        for heard_first in [true, false] {
            for verdict_stays in [true, false] {
                let (mut attention, mut world) = (Attention::new(), WorldIn::default());
                let mut line = |signals, now_us| {
                    world.feed(&mut attention, &picture(signals), now_us);
                    attention.focus(now_us).line
                };
                line(json!({ "faces": faces }), T0);
                if heard_first {
                    let said = json!({ "faces": faces, "turn": turn("speaking") });
                    assert_eq!(line(said, T0).as_deref(), Some("l1"));
                }
                for state in ["speaking", "pausing", "resumed"] {
                    let said = json!({ "faces": faces, "turn": turn(state),
                                       "verdict": settled("l1", true) });
                    assert_eq!(line(said, T0).as_deref(), Some("l1"), "{state}");
                }
                let mut over = json!({ "faces": faces, "turn": turn("ended") });
                if verdict_stays {
                    over["verdict"] = settled("l1", true);
                }
                assert_eq!(line(over, T0), None);
            }
        }
        // A radio that goes on beside whoever asked is nobody to look at.
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let said = json!({ "faces": faces, "turn": turn("goes_on") });
        world.feed(&mut attention, &picture(said), T0);
        assert_eq!(attention.focus(T0).line, None);
        // The voice goes in the middle of one: no turn is told any more.
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        for (turn, holds) in [(Some(turn("speaking")), true), (None, false)] {
            let mut said = json!({ "faces": faces });
            if let Some(turn) = turn {
                said["turn"] = turn;
                said["verdict"] = settled("l1", true);
            }
            world.feed(&mut attention, &picture(said), T0);
            assert_eq!(attention.focus(T0).line.is_some(), holds);
        }
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        for (verdict, holds) in [(None, true), (Some(settled("l1", false)), false)] {
            let mut said = json!({ "faces": faces, "turn": turn("speaking") });
            if let Some(verdict) = verdict {
                said["verdict"] = verdict;
            }
            world.feed(&mut attention, &picture(said), T0);
            assert_eq!(attention.focus(T0).line.is_some(), holds);
        }
    }

    /// A line is heard as it begins, and a mouth seen to move only later in it
    /// still tells who says it, though the picture has said the line before.
    #[test]
    fn an_open_line_counts_each_time_and_a_room_sound_holds_nobody() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let mut why = |state: &str, words: Option<bool>, now_us, speaks| {
            let mut faces = someone(now_us);
            faces["faces"][0]["looking"] = json!(false);
            if speaks {
                faces["faces"][0]["speaking"] = json!({ "state": "yes", "score": 0.05 });
            }
            let mut turn = json!({ "line": "l1", "state": state, "since_us": T0 });
            if let Some(words) = words {
                turn["words"] = json!(words);
            }
            world.feed(
                &mut attention,
                &picture(json!({ "faces": faces, "turn": turn })),
                now_us,
            );
            attention.focus(now_us).why
        };
        let heard = Some(crate::Why::Heard);
        assert_ne!(why("speaking", None, T0, false), heard);
        assert_eq!(why("speaking", None, T0 + 200_000, true), heard);
        assert_ne!(why("ended", Some(false), T0 + 400_000, false), heard);
    }

    /// Someone comes as the picture's `here` turns from nobody to someone, and
    /// a face that is back while it stays so has not.
    #[test]
    fn someone_comes_as_here_says_so() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let mut asks = |someone: Option<bool>, seen: bool, now_us: u64| {
            let faces = if seen {
                self::someone(now_us)
            } else {
                json!({ "at_us": now_us, "faces": [] })
            };
            let mut view = picture(json!({ "faces": faces }));
            view.here = someone.map(|someone| pai_msgs::WorldHere {
                someone,
                since_us: 1,
                nobody_since_us: None,
                unwatched: false,
                heard_us: None,
                felt_us: None,
                unseen_since_us: None,
                last_sign_us: None,
                last_heard_us: None,
                seen_empty: false,
            });
            world.feed(&mut attention, &view, now_us);
            attention.ask(now_us, "boot").is_some()
        };
        assert!(!asks(Some(false), false, T0));
        assert!(asks(Some(true), true, T0 + S));
        assert!(!asks(Some(true), false, T0 + 10 * S));
        assert!(!asks(Some(true), true, T0 + 13 * S));
        assert!(!asks(Some(false), false, T0 + 80 * S));
        assert!(asks(Some(true), true, T0 + 81 * S));
    }

    /// Somebody too far off to be at the desk, who neither looks at the lamp nor
    /// speaks, calls it, and calls again 20 s later: the head turns each time, by
    /// the name as it is said and by the line it calls in. In between they are
    /// nobody's focus: a call that is over is no reason (Reviewer 5 on #12831).
    #[test]
    fn somebody_far_off_who_calls_a_second_time_is_turned_to_again() {
        for rising in [true, false] {
            let (mut attention, mut world) = (Attention::new(), WorldIn::default());
            let mut asks = |call: Option<u64>, now_us: u64| {
                let mut faces = someone(now_us);
                faces["faces"][0]["looking"] = json!(false);
                let mut signals = json!({ "faces": faces });
                if let Some(at_us) = call {
                    let line = format!("l{at_us}");
                    if rising {
                        signals["name"] = json!({ "began_us": at_us - 100_000, "at_us": at_us, "sure_percent": 95, "rising": true });
                        signals["turn"] =
                            json!({ "line": line, "state": "speaking", "since_us": at_us });
                    } else {
                        signals["verdict"] = json!({
                            "line": line, "called": { "open": true, "why": "name" },
                            "waited_ms": 0, "at_us": at_us, "kind": "start", "settled": true });
                    }
                }
                let mut view = picture(signals);
                view.here = Some(pai_msgs::WorldHere {
                    someone: true,
                    since_us: 1,
                    nobody_since_us: None,
                    unwatched: false,
                    heard_us: None,
                    felt_us: None,
                    unseen_since_us: None,
                    last_sign_us: None,
                    last_heard_us: None,
                    seen_empty: false,
                });
                view.people = serde_json::from_value(json!([{
                    "track": "a", "ids": ["a"], "known": false, "near": false,
                    "facing": false, "speaking": false, "here_s": 1 }]))
                .unwrap();
                world.feed(&mut attention, &view, now_us);
                let asked = attention.ask(now_us, "boot").is_some();
                (asked, attention.focus(now_us).why)
            };
            let called = Some(crate::Why::Called);
            assert_eq!(asks(None, T0), (false, None));
            assert_eq!(asks(Some(T0 + S), T0 + S), (true, called), "{rising}");
            for second in 2..=16 {
                assert!(!asks(None, T0 + second * S).0, "{rising} {second}");
            }
            for second in 17..=20 {
                assert_eq!(asks(None, T0 + second * S), (false, None), "{rising}");
            }
            let again = T0 + 21 * S;
            assert_eq!(asks(Some(again), again), (true, called), "{rising}");
        }
    }

    /// The world's word that the room is busy is what leaves people alone.
    #[test]
    fn a_busy_room_is_taken_from_the_world() {
        for room in ["quiet", "busy"] {
            let (mut world, mut attention) = (WorldIn::default(), Attention::new());
            let mut view = picture(json!({}));
            view.state.room = serde_json::from_value(json!(room)).unwrap();
            let face = json!({ "faces": [{ "id": "a", "xmin": 0.2, "ymin": 0.3, "xmax": 0.4, "ymax": 0.6,
                "confidence": 0.9, "speaking": { "state": "yes", "score": 0.05 } }] });
            attention.faces(&serde_json::from_value(face).unwrap(), T0);
            world.feed(&mut attention, &view, T0);
            assert_eq!(attention.focus(T0).why.is_some(), room == "quiet");
        }
    }

    /// Who said a line that called is told by its own entry, late or early: nobody in view, and who was turned to is let
    /// go of; somebody else, and it is theirs; them after all, and they are turned to again. Another line of the same
    /// talk takes nothing from who called, and where nobody can tell the guess stays.
    #[test]
    fn who_said_the_line_that_called_is_who_is_turned_to() {
        let nobody = || json!({ "unseen": true, "seen_by": "nobody_in_view" });
        let by = |face: &str| json!({ "face": face, "seen_by": "face" });
        for (case, told, who) in [
            ("nobody", vec![("l-1", nobody())], None),
            ("another line", vec![("l-2", nobody())], Some("a")),
            ("can't tell", vec![("l-1", json!({}))], Some("a")),
            ("somebody else", vec![("l-1", by("b"))], Some("b")),
            ("her", vec![("l-1", by("a"))], Some("a")),
            (
                "her after all",
                vec![("l-1", nobody()), ("l-1", by("a"))],
                Some("a"),
            ),
        ] {
            let (mut world, mut attention) = (WorldIn::default(), Attention::new());
            let mut calls = |verdict: Option<&str>, heard: Option<serde_json::Value>, at: u64| {
                let face = |id: &str, x: f64, looking: bool| {
                    json!({ "id": id, "xmin": x - 0.1, "ymin": 0.3, "xmax": x + 0.1, "ymax": 0.6,
                            "confidence": 0.9, "looking": looking })
                };
                let faces = json!({ "faces": [face("a", 0.3, true), face("b", 0.8, false)] });
                attention.faces(&serde_json::from_value(faces).unwrap(), at);
                let verdict = verdict.map(|line| {
                    json!({ "line": line, "called": { "open": true, "why": "name" }, "waited_ms": 0,
                            "at_us": at, "settled": true, "kind": "start" })
                });
                let mut view = picture(json!({ "verdict": verdict }));
                view.happened = heard.map(|entry| serde_json::from_value(entry).unwrap());
                world.feed(&mut attention, &view, at);
                let focus = attention.focus(at);
                let who = focus
                    .track
                    .filter(|_| focus.why == Some(crate::Why::Called));
                (who, attention.ask(at, "boot").is_some())
            };
            calls(None, None, T0);
            assert_eq!(
                calls(Some("l-1"), None, T0 + S),
                (Some("a".into()), true),
                "{case}"
            );
            let mut last = (None, false);
            for (n, (line, mut heard)) in told.into_iter().enumerate() {
                heard["words"] = json!("hey lamp");
                heard["faced"] = json!(true);
                let at = T0 + (3 + n as u64) * S;
                let entry = json!({ "n": n + 1, "entries": [{ "n": n + 1, "kind": "heard", "at_us": at,
                    "since_us": at, "ref": line, "heard": heard }] });
                last = calls(None, Some(entry), at);
            }
            assert_eq!(last.0.as_deref(), who, "{case}");
            assert_eq!(
                last.1,
                who == Some("b") || case == "her after all",
                "{case}: a turn"
            );
        }
    }

    /// Somebody comes back under a new id and is the focus. A look later the eyes know who it is, and
    /// the world gives them the track they had before. They are looked at all the while, and whoever
    /// is beside them isn't taken for them.
    #[test]
    fn who_is_known_again_stays_the_focus() {
        for beside in [false, true] {
            let (mut attention, mut world) = (Attention::new(), WorldIn::default());
            let mut looks = |track: &str, ids: &[&str], now_us: u64| {
                let face = |id: &str, x: f64, facing: bool| {
                    json!({ "id": id, "xmin": x - 0.1, "ymin": 0.3, "xmax": x + 0.1, "ymax": 0.6,
                            "confidence": 0.9, "facing": facing })
                };
                let person = |track: &str, ids: &[&str], facing: bool| {
                    json!({ "track": track, "ids": ids, "known": false, "near": true,
                            "facing": facing, "speaking": false, "here_s": 1 })
                };
                let mut faces = vec![face("f2", 0.3, true)];
                let mut people = vec![person(track, ids, true)];
                if beside {
                    faces.push(face("f9", 0.7, false));
                    people.push(person("f9", &["f9"], false));
                }
                let mut view = picture(json!({ "faces": { "at_us": now_us, "faces": faces } }));
                view.people = serde_json::from_value(json!(people)).unwrap();
                world.feed(&mut attention, &view, now_us);
                let focus = attention.focus(now_us);
                let aim = focus.aim.map(|aim| (aim.x * 10.0).round());
                (focus.track, focus.why, aim)
            };
            let facing = Some(crate::Why::Facing);
            let aim = Some(3.0);
            for ms in [0, 200] {
                let seen = looks("f2", &["f2"], T0 + ms * 1_000);
                assert_eq!(seen, (Some("f2".to_owned()), facing, aim), "{beside} {ms}");
            }
            for ms in [400, 600, 800, 1_000, 1_200] {
                let seen = looks("f1", &["f1", "f2"], T0 + ms * 1_000);
                assert_eq!(seen, (Some("f1".to_owned()), facing, aim), "{beside} {ms}");
            }
        }
    }

    /// Two people at the desk, neither looking at the lamp. One reads, their
    /// face is lost, and the eyes find it under another id: the world says it is
    /// the same person's, so nobody has come and the head isn't turned. Somebody
    /// it says is new and near, beside them, has (Reviewer 5 on #12831). The faces
    /// that pass far behind them, each new, haven't: 407 in half an hour of the test
    /// lamp's office, 24 Dec.
    #[test]
    fn one_of_two_who_looks_up_again_has_not_come_and_a_third_person_has() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        // Each face in view: the eyes' id for it, whose it is, where, and since when.
        let mut asks = |someone: bool, faces: &[(&str, &[&str], f64, u64)], now_us: u64| {
            let seen: Vec<_> = faces
                .iter()
                .map(|(id, _, x, _)| {
                    json!({ "id": id, "xmin": x - 0.1, "ymin": 0.3, "xmax": x + 0.1,
                            "ymax": 0.5, "confidence": 0.9 })
                })
                .collect();
            let mut view = picture(json!({ "faces": { "at_us": now_us, "faces": seen } }));
            view.here = Some(pai_msgs::WorldHere {
                someone,
                since_us: 1,
                nobody_since_us: None,
                unwatched: false,
                heard_us: None,
                felt_us: None,
                unseen_since_us: None,
                last_sign_us: None,
                last_heard_us: None,
                seen_empty: false,
            });
            view.people = serde_json::from_value(
                faces
                    .iter()
                    .map(|(_, ids, _, since_us)| {
                        let near = !ids[0].starts_with("far");
                        json!({ "track": ids[0], "ids": ids, "known": false, "near": near,
                                "facing": false, "speaking": false,
                                "here_s": (now_us - since_us) / S })
                    })
                    .collect(),
            )
            .unwrap();
            world.feed(&mut attention, &view, now_us);
            let asked = attention.ask(now_us, "boot").is_some();
            (asked, attention.focus(now_us).track)
        };
        let reads = ("f1", &["f1"][..], 0.3, T0 + S);
        let stays = ("f2", &["f2"][..], 0.7, T0 + S);
        assert!(!asks(false, &[], T0).0);
        assert!(asks(true, &[reads, stays], T0 + S).0, "they came");
        // One face is lost for 3 s, then for 20 s, each time back with a new id.
        let mut at = T0 + S;
        for (gone_s, back) in [
            (3, ("f3", &["f1", "f3"][..], 0.3, T0 + S)),
            (20, ("f4", &["f1", "f3", "f4"][..], 0.3, T0 + S)),
        ] {
            for _ in 0..gone_s {
                at += S;
                assert!(!asks(true, &[stays], at).0, "{gone_s}");
            }
            for _ in 0..4 {
                at += S / 4;
                let (asked, _) = asks(true, &[back, stays], at);
                assert!(!asked, "{gone_s}: back, not come");
            }
        }
        let passers: Vec<_> = (0..20).map(|n| format!("far{n}")).collect();
        for far in &passers {
            at += S / 2;
            let ids = [far.as_str()];
            let (asked, track) = asks(true, &[stays, (ids[0], &ids, 0.9, at)], at);
            // Whom it was with is gone once a second has passed without them (`GONE_US`).
            let with = if far == "far0" { "f1" } else { "f2" };
            assert_eq!((asked, track.as_deref()), (false, Some(with)), "{far}");
        }
        let third = ("f5", &["f5"][..], 0.5, at + S);
        let (asked, track) = asks(true, &[stays, third], at + S);
        assert!(asked, "somebody new");
        assert_eq!(track.as_deref(), Some("f5"));
        // The focus names them as the world does, whatever the eyes call the face now.
        let (asked, track) = asks(
            true,
            &[stays, ("f6", &["f5", "f6"][..], 0.5, at + S)],
            at + 2 * S,
        );
        assert_eq!((asked, track.as_deref()), (false, Some("f5")));
    }

    /// Somebody near reads, and one look misses their face: they are there all the same, for the second in which nobody is gone. The
    /// world tells of those in its newest look alone, and they were let go of and taken up again (#13080, 29 Dec).
    #[test]
    fn whom_one_look_missed_is_still_near() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        // Beside them, somebody across the room.
        let mut told = |there: bool, now_us: u64| {
            let who: &[(&str, f64, bool)] = &[("far", 0.8, false), ("f1", 0.3, true)];
            let who = &who[..1 + usize::from(there)];
            let faces: Vec<_> = (who.iter())
                .map(|(id, x, _)| {
                    json!({ "id": id, "xmin": x, "ymin": 0.3, "xmax": x + 0.1, "ymax": 0.5, "confidence": 0.9 })
                })
                .collect();
            let people = who.iter().map(|(id, _, near)| {
                json!({ "track": id, "ids": [id], "known": false, "near": near, "facing": false, "speaking": false, "here_s": 5 })
            });
            let mut view = picture(json!({ "faces": { "at_us": now_us, "faces": faces } }));
            view.people = serde_json::from_value(people.collect()).unwrap();
            world.feed(&mut attention, &view, now_us);
            attention.focus(now_us).track
        };
        assert_eq!(told(true, T0).as_deref(), Some("f1"));
        assert_eq!(told(false, T0 + S / 4).as_deref(), Some("f1"));
        assert_eq!(told(true, T0 + S / 2).as_deref(), Some("f1"));
        assert_eq!(told(false, T0 + S).as_deref(), Some("f1"));
        assert_eq!(told(false, T0 + 2 * S), None, "gone");
    }

    /// Whom a line was for comes from the judge: one said to somebody else, once it is settled, and one for the lamp as soon as
    /// it is known. Nobody's, or nobody could tell, says nothing of who talks with whom.
    #[test]
    fn whom_a_line_was_for_is_taken_from_its_verdict() {
        let mut face = someone(T0);
        face["faces"][0]["looking"] = json!(false);
        face["faces"][0]["speaking"] = json!({ "state": "yes", "score": 0.05 });
        for (open, said_to, settled, looks) in [
            (false, Some("person"), true, false),
            (false, Some("phone"), true, false),
            (false, Some("person"), false, true),
            (false, Some("radio"), true, true),
            (false, Some("not_known"), true, true),
            (false, None, true, true),
            (true, None, true, true),
        ] {
            let (mut attention, mut world) = (Attention::new(), WorldIn::default());
            let turn = |line: &str, state: &str, at: u64| json!({ "line": line, "state": state, "since_us": at, "at_us": at, "words": true });
            let verdict = json!({ "line": "l1", "called": { "open": open }, "waited_ms": 0, "at_us": T0 + S,
                "settled": settled, "said_to": said_to });
            let mut at = T0;
            for signals in [
                json!({ "faces": face }),
                json!({ "turn": turn("l1", "speaking", T0) }),
                json!({ "turn": turn("l1", "ended", T0 + S), "verdict": verdict }),
                json!({ "turn": turn("l2", "speaking", T0 + 2 * S), "verdict": verdict }),
            ] {
                at += 100_000;
                let mut now = signals;
                now["faces"] = face.clone();
                now["faces"]["at_us"] = json!(at);
                world.feed(&mut attention, &picture(now), at);
            }
            let line = attention.focus(at).line;
            assert_eq!(
                line.as_deref() == Some("l2"),
                looks,
                "{open} {said_to:?} {settled}: {line:?}"
            );
        }
    }
}
