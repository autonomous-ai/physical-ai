//! What the planner takes from the lamp's one picture (`world/state`): each
//! fact as the input it already is to the engine, so the engine weighs it as
//! it did when the sense said it.
//!
//! `pai-world` says the picture at every change and once a second, and keeps
//! what happened in it until the next: a look, a name, a touch, a sound or the
//! end of a line is given once. What goes on (a line being said, a hand on the
//! head, the voice's mute) is given for as long as the picture has it
//! ([`WorldIn::going_on`]).
use crate::Input;
use pai_msgs::{
    ClockStamp, HandHeld, HearingTurn, Light, NameHeard, NameSaid, RoomState, TouchSource,
    TurnState, WorldSignals, WorldView,
};

/// How sure `pai-name` is, in percent, when its name wakes the lamp's own small moves.
const WAKES_AT: u8 = 90;

/// What was taken from the pictures so far.
#[derive(Clone, Debug, Default)]
pub struct WorldIn {
    /// Take the head's touches and the hand on it (`serve --head-touch`).
    pub head: bool,
    /// Take the voice's mute: with the head, or with skills' rests.
    pub mute: bool,
    /// Whether a picture has come since this program began: what happened
    /// before the first is over.
    begun: bool,
    /// The newest of each that happened, by its own time or identity.
    look: Option<u64>,
    name: Option<u64>,
    /// The hearing that was surely the name last.
    called: Option<u64>,
    sudden: Option<u64>,
    press: Option<(String, u64)>,
    touch: Option<(String, u64)>,
    ended: Option<HearingTurn>,
    light: Option<Light>,
    /// When what goes on was last given: it is never given an earlier time.
    given_us: u64,
}

/// Whether `new` is another than the last, which it becomes.
fn another<T: PartialEq>(last: &mut Option<T>, new: T) -> bool {
    last.as_ref() != Some(&new) && {
        *last = Some(new);
        true
    }
}

impl WorldIn {
    /// Whether `name` is the moment a hearing is surely the lamp's name: once for each, though it is
    /// told again as it gets surer and when it is over.
    fn is_called(&mut self, name: &NameSaid) -> bool {
        let whole = name.hearing == 0;
        name.sure_percent >= WAKES_AT && (whole || another(&mut self.called, name.hearing))
    }

    /// The inputs new in `view`, stamped as it was, what goes on in it, and
    /// the view itself last.
    pub fn inputs(&mut self, stamp: ClockStamp, view: WorldView) -> Vec<Input> {
        let mut inputs = vec![Input::Room {
            stamp: stamp.clone(),
            value: RoomState {
                state: view.state.room,
                another_voice: None,
            },
        }];
        if let Some(signals) = &view.signals {
            self.happened(&stamp, signals, &mut inputs);
        }
        inputs.extend(self.going_on(stamp.clone(), &view));
        inputs.push(Input::World {
            stamp,
            value: Box::new(view),
        });
        inputs
    }

    fn happened(&mut self, stamp: &ClockStamp, signals: &WorldSignals, inputs: &mut Vec<Input>) {
        let first = !std::mem::replace(&mut self.begun, true);
        let stamp = || stamp.clone();
        if let Some(look) = &signals.faces
            && another(&mut self.look, look.at_us)
        {
            inputs.push(Input::Faces {
                stamp: stamp(),
                value: look.it.faces.clone(),
            });
        }
        // The person's own setting, once read, holds until another.
        if let Some(light) = &signals.own_light
            && another(&mut self.light, light.clone())
        {
            inputs.push(Input::Light {
                stamp: stamp(),
                value: light.clone(),
            });
        }
        // Once for each hearing, as soon as it is surely the name.
        if let Some(name) = &signals.name
            && another(&mut self.name, name.at_us)
            && self.is_called(name)
            && !first
        {
            let ago_ms = name.at_us.saturating_sub(name.began_us) / 1_000;
            inputs.push(Input::Name {
                stamp: stamp(),
                value: NameHeard {
                    hearing: name.hearing,
                    score: f32::from(name.sure_percent) / 100.0,
                    ago_ms: u32::try_from(ago_ms).unwrap_or(u32::MAX),
                    rising: false,
                    greeted: None,
                },
            });
        }
        if let Some(sudden) = &signals.sudden
            && another(&mut self.sudden, sudden.at_us)
            && !first
        {
            inputs.push(Input::Sudden {
                stamp: stamp(),
                value: sudden.it,
            });
        }
        if let Some(press) = &signals.press
            && another(
                &mut self.press,
                (press.session_id.clone(), press.stamp.sequence),
            )
            && !first
        {
            inputs.push(Input::Touch {
                stamp: stamp(),
                value: press.clone(),
            });
        }
        if let Some(touch) = &signals.touch
            && another(
                &mut self.touch,
                (touch.session_id.clone(), touch.stamp.sequence),
            )
            && !first
            && self.head
        {
            inputs.push(Input::HeadTouch {
                stamp: stamp(),
                value: touch.clone(),
            });
        }
        if let Some(turn) = &signals.turn
            && turn.state == TurnState::Ended
            && another(&mut self.ended, turn.clone())
            && !first
        {
            inputs.push(Input::Turn {
                stamp: self.no_earlier(stamp()),
                value: turn.clone(),
            });
        }
    }

    /// `stamp`, no earlier than what goes on was last given: the engine takes
    /// each kind of input in order.
    fn no_earlier(&mut self, mut stamp: ClockStamp) -> ClockStamp {
        self.given_us = self.given_us.max(stamp.at_us);
        stamp.at_us = self.given_us;
        stamp
    }

    /// What goes on in `view`, the newest picture, at `stamp`: the line being
    /// said, the hands on the lamp and the voice's mute. `pai-world` says them
    /// again only once a second, and the engine lets each go within half a
    /// second of its last word.
    pub fn going_on(&mut self, stamp: ClockStamp, view: &WorldView) -> Vec<Input> {
        let stamp = self.no_earlier(stamp);
        let Some(signals) = &view.signals else {
            return Vec::new();
        };
        let mut inputs = Vec::new();
        if let Some(turn) = &signals.turn
            && turn.may_ask()
        {
            inputs.push(Input::Turn {
                stamp: stamp.clone(),
                value: turn.clone(),
            });
        }
        if self.head {
            let mut value = signals.held.clone();
            // A hand told apart as a pet has no time of its own any more, so that nothing counts it down to
            // sleep, and is not among the held; it is there all the same until the pet ends.
            value.extend(signals.pat.map(|pat| HandHeld {
                source: TouchSource::Head,
                name: "head".into(),
                contact_id: Some(pat.contact_id),
                began_us: Some(pat.began_us),
            }));
            inputs.push(Input::Held {
                stamp: stamp.clone(),
                value,
                strokes: signals.pat.map(|pat| pat.contact_id),
            });
        }
        if let Some(mute) = signals.mute.filter(|_| self.mute) {
            inputs.push(Input::VoiceMute { stamp, value: mute });
        }
        inputs
    }
}
