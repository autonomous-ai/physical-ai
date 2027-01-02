//! What changed in the picture (`world/events`): the facts of one view set
//! beside the ones already told, and one event for each that is new. It
//! weighs nothing: a fact that differs is a change, whatever it means.
//!
//! Only facts with a few plain values are compared. A number that drifts
//! (the mood, the CO2, a time) is no change, and neither is what the lamp
//! itself is doing: its acts are told as they end, as outcomes. A camera's
//! reading flickers, so a face's facts are told once they have held a
//! moment ([`HELD_US`]).
use crate::contract::{WorldEventKind, WorldView};
use pai_msgs::{AirFeel, Room, SlideState};
use std::collections::BTreeMap;

/// A face's new reading is told once it has held this long: about one bad
/// frame or a blink is not a change.
pub const HELD_US: u64 = 500_000;
/// A face out of view this long has gone: a head turned away is lost for a
/// second and found again.
pub const GONE_US: u64 = 2_000_000;
/// The air's word and the lamp's health sit near a bar for a while when
/// they cross it: told once they have held this long.
pub const SLOW_US: u64 = 5_000_000;

/// One thing the picture says that has a few plain values. In the order
/// changes seen in one look are told: a face comes before what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    Face,
    Known,
    /// As `people[].facing` has it: what `world/events` tells, for the programs that read it.
    Facing,
    /// As it was seen (`people[].turned`): what the lamp itself goes by.
    Turned,
    Near,
    Talking,
    Conversation,
    Room,
    /// As it was read, not known too: what `world/events` tells.
    Air,
    /// As it is known to feel: what the lamp itself goes by.
    AirKnown,
    Tasks,
    Muted,
    Slide,
    QuietHours,
    Health,
}

/// Who is told of a change. A turn and the air have two answers. The programs that read `world/events` have always been
/// told "can't tell" as a change: of a turn as "away", of the air as a value of its own. The lamp itself goes by what
/// was seen and what is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Told {
    Everywhere,
    EventsAlone,
    LampAlone,
}

/// A change: what, of which face or to which value, since when, and who is told. The second is a face's track, or a
/// value fact's new value as `world/events` tells it in `ref` ([`Value::told`]).
pub(crate) type Changed = (WorldEventKind, Option<String>, u64, Told, bool);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    Is(bool),
    Many(u16),
    Room(Room),
    Air(AirFeel),
    Code(String),
}

impl Value {
    /// The value as its event's `ref` says it, for a fact whose event alone doesn't: the air's feel (`stuffy`), the
    /// health's code. A yes or no, a room and a count are said by the event's kind.
    fn told(&self) -> Option<String> {
        match self {
            Value::Air(feel) => serde_json::to_value(feel)
                .ok()
                .and_then(|word| word.as_str().map(str::to_owned)),
            Value::Code(code) => Some(code.clone()),
            Value::Is(_) | Value::Many(_) | Value::Room(_) => None,
        }
    }
}

/// A fact, and the face it is of, if of one.
type Key = (Fact, Option<String>);

/// The facts told so far, and the ones that differ and are not told yet.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    begun: bool,
    told: BTreeMap<Key, Value>,
    /// The new value, and since when it has held.
    waiting: BTreeMap<Key, (Value, u64)>,
    /// Since when what is told of a face has been read with the head at rest. After a move of the lamp's own each face is
    /// found anew: it sees them from elsewhere.
    stood: BTreeMap<Key, u64>,
    /// Of whom the eyes once couldn't tell which way they are turned: since when they can again, if they can.
    lost: BTreeMap<String, Option<u64>>,
}

impl Changes {
    /// Since when the eyes can tell again which way `track` is turned, after they couldn't.
    pub(crate) fn again_us(&self, track: &str) -> Option<u64> {
        self.lost.get(track).copied().flatten()
    }

    /// Which way the eyes can tell in this look, and which not. Whoever is told as here is remembered, as their turns are.
    fn look(&mut self, view: &WorldView, now_us: u64) {
        for person in &view.people {
            // Under a number of their own before, they are the same person.
            let known = |id: &&String| self.lost.contains_key(*id);
            let was = [&person.track]
                .into_iter()
                .chain(person.ids.iter().rev())
                .find(known);
            let was = was.map(|id| self.lost[id]);
            let now = match person.turned {
                None => Some(None),
                Some(_) => was.map(|again| again.or(Some(now_us))),
            };
            if let Some(now) = now {
                self.lost.insert(person.track.clone(), now);
            }
        }
        let (told, people) = (&self.told, &view.people);
        self.lost.retain(|track, _| {
            people.iter().any(|person| person.track == *track)
                || told.contains_key(&(Fact::Face, Some(track.clone())))
        });
    }

    /// What is new in `view`, as of `now_us`. The first view is what there
    /// is, not a change; a fact not known is not a change either way.
    /// `person_in` is whether a person has a part in the talk now: they
    /// called, or a line of theirs is open. The lamp's own words open the
    /// window too, and that alone is its doing, no conversation yet. With each
    /// change comes when its new value was first read, and whether it is only what a face was found with.
    /// `moved_us` is when the lamp's own head moved last, and `sits` is whose body is there, face or none.
    pub(crate) fn take(
        &mut self,
        view: &WorldView,
        person_in: bool,
        moved_us: u64,
        sits: Option<&str>,
        now_us: u64,
    ) -> Vec<Changed> {
        self.look(view, now_us);
        self.stood.retain(|_, since| *since >= moved_us);
        let mut now = facts(view);
        let conversation = (Fact::Conversation, None);
        let going = self.told.get(&conversation) == Some(&Value::Is(true));
        now.insert(
            conversation,
            Value::Is(view.state.conversation_open && (going || person_in)),
        );
        if !std::mem::replace(&mut self.begun, true) {
            self.told = now;
            return Vec::new();
        }
        self.known_again(view);
        for (key, _) in self.told.range((Fact::Face, None)..(Fact::Known, None)) {
            now.entry(key.clone()).or_insert(Value::Is(false));
        }
        // Someone just arrived: the held presence vouches for the face, and
        // told later it would cut the thought their arrival began.
        let arriving = view
            .here
            .is_some_and(|here| here.someone && now_us.saturating_sub(here.since_us) < HELD_US);
        let someone = view.here.is_some_and(|here| here.someone);
        // A reading that went before it was told was never a change.
        self.waiting.retain(|key, _| now.contains_key(key));
        let mut events = Vec::new();
        for (key, value) in now {
            let new_face = key.1.is_some() && !self.told.contains_key(&key);
            let was = match self.told.get(&key) {
                Some(was) => was.clone(),
                // A face not seen before: nothing was true of it.
                None if key.1.is_some() => Value::Is(false),
                None => {
                    self.told.insert(key, value);
                    continue;
                }
            };
            // Whom it recognised stays that one for as long as their face is told: the eyes in doubt
            // for a moment, and sure again, is no second time.
            let doubt = key.0 == Fact::Known && was == Value::Is(true);
            if doubt || (was == value && !new_face) {
                self.waiting.remove(&key);
                self.stood.entry(key).or_insert(now_us);
                continue;
            }
            let since = match self.waiting.get(&key) {
                Some((waiting, since)) if *waiting == value => *since,
                _ => {
                    self.waiting.insert(key.clone(), (value.clone(), now_us));
                    now_us
                }
            };
            // So from the start, and no news. Once it has held it is known of them, and what comes after it is a change.
            if was == value {
                if now_us.saturating_sub(since) >= holds(key.0, &value) {
                    self.waiting.remove(&key);
                    self.stood.insert(key.clone(), since.max(moved_us));
                    self.told.insert(key, value);
                }
                continue;
            }
            let vouched = arriving && new_face;
            // While someone is still here, a face out of view is not gone yet: found again within the
            // stay it is the same person's, whoever else is in view, and neither is news.
            // Nor for as long as their body is seen: they sit there with their head down.
            let sits = key.1.is_some() && key.1.as_deref() == sits;
            let hold = match (key.0, &value) {
                (Fact::Face, Value::Is(false)) if someone && sits => {
                    continue;
                }
                (Fact::Face, Value::Is(false)) if someone => crate::view::STAY_US,
                (fact, value) => holds(fact, value),
            };
            if !vouched && now_us.saturating_sub(since) < hold {
                continue;
            }
            self.waiting.remove(&key);
            let stood = (self.stood).insert(key.clone(), since.max(moved_us));
            let found = stood.is_none_or(|at| since.saturating_sub(at) < holds(key.0, &was));
            if let Some(kind) = kind(key.0, &was, &value) {
                let told = match key.0 {
                    Fact::Facing | Fact::Air => Told::EventsAlone,
                    Fact::Turned | Fact::AirKnown => Told::LampAlone,
                    _ => Told::Everywhere,
                };
                let about = key.1.clone().or_else(|| value.told());
                events.push((kind, about, since, told, found));
            }
            if key.0 == Fact::Face && value == Value::Is(false) {
                self.told.retain(|(_, track), _| *track != key.1);
                self.stood.retain(|(_, track), _| *track != key.1);
            } else {
                self.told.insert(key, value);
            }
        }
        events
    }

    /// Somebody told under a number of their own is the one from before (`people[].ids` has both):
    /// what was told of them stands under the number they have now, and the other one isn't gone.
    fn known_again(&mut self, view: &WorldView) {
        for person in &view.people {
            let old = |track: &Option<String>| {
                (track.as_ref()).is_some_and(|old| *old != person.track && person.ids.contains(old))
            };
            let told: Vec<Key> = (self.told.keys())
                .filter(|(_, track)| old(track))
                .cloned()
                .collect();
            for key in told {
                let value = self.told.remove(&key);
                if let Some(since) = self.stood.remove(&key) {
                    let now = (key.0, Some(person.track.clone()));
                    self.stood.entry(now).or_insert(since);
                }
                if let Some(value) = value {
                    let now = (key.0, Some(person.track.clone()));
                    self.told.entry(now).or_insert(value);
                }
            }
        }
    }
}

/// The facts `view` holds alone. One it does not know is left out.
fn facts(view: &WorldView) -> BTreeMap<Key, Value> {
    let state = &view.state;
    let mut facts = BTreeMap::from([
        ((Fact::Talking, None), Value::Is(state.someone_talking)),
        ((Fact::Tasks, None), Value::Many(state.tasks_running)),
        ((Fact::Muted, None), Value::Is(state.muted)),
        ((Fact::QuietHours, None), Value::Is(state.quiet_hours)),
    ]);
    for person in &view.people {
        let track = Some(person.track.clone());
        facts.insert((Fact::Face, track.clone()), Value::Is(true));
        // Each of them, not the nearest alone: by the face the eyes matched.
        let known = person.known || person.person.is_some();
        facts.insert((Fact::Known, track.clone()), Value::Is(known));
        facts.insert((Fact::Facing, track.clone()), Value::Is(person.facing));
        // Which way the eyes can't tell is no turn, and what was told of them stands till they can.
        if let Some(turned) = person.turned {
            let to = turned == pai_msgs::SeenTurned::To;
            facts.insert((Fact::Turned, track.clone()), Value::Is(to));
        }
        facts.insert((Fact::Near, track), Value::Is(person.near));
    }
    if state.room != Room::Unknown {
        facts.insert((Fact::Room, None), Value::Room(state.room));
    }
    if state.privacy != SlideState::Unknown {
        let shut = state.privacy == SlideState::Closed;
        facts.insert((Fact::Slide, None), Value::Is(shut));
    }
    if let Some(air) = &view.air {
        facts.insert((Fact::Air, None), Value::Air(air.feel));
        // Not knowing is no way the air feels: nothing turns to it, nor from it.
        if air.feel != pai_msgs::AirFeel::Unknown {
            facts.insert((Fact::AirKnown, None), Value::Air(air.feel));
        }
    }
    if let Some(health) = view.lamp.as_ref().and_then(|lamp| lamp.health.clone()) {
        facts.insert((Fact::Health, None), Value::Code(health));
    }
    facts
}

/// How long a fact's new value holds before it is told.
fn holds(fact: Fact, value: &Value) -> u64 {
    match fact {
        Fact::Face if *value == Value::Is(false) => GONE_US,
        Fact::Face | Fact::Known | Fact::Facing | Fact::Turned | Fact::Near => HELD_US,
        Fact::Air | Fact::AirKnown | Fact::Health => SLOW_US,
        _ => 0,
    }
}

/// The event that says `fact` went from `was` to `now`.
fn kind(fact: Fact, was: &Value, now: &Value) -> Option<WorldEventKind> {
    use WorldEventKind as Kind;
    let yes = *now == Value::Is(true);
    let either = |on, off| Some(if yes { on } else { off });
    match fact {
        Fact::Face => either(Kind::FaceCame, Kind::FaceGone),
        // Who it is being lost is the eyes' doubt, not news of the person.
        Fact::Known => yes.then_some(Kind::Known),
        Fact::Facing | Fact::Turned => either(Kind::Facing, Kind::FacingAway),
        Fact::Near => either(Kind::Near, Kind::MovedBack),
        Fact::Talking => either(Kind::Talking, Kind::TalkingOver),
        Fact::Conversation => either(Kind::Conversation, Kind::ConversationOver),
        Fact::Muted => either(Kind::Muted, Kind::Unmuted),
        Fact::Slide => either(Kind::SlideShut, Kind::SlideOpen),
        Fact::QuietHours => either(Kind::QuietHours, Kind::QuietHoursOver),
        Fact::Room => match now {
            Value::Room(Room::Busy) => Some(Kind::RoomBusy),
            _ => Some(Kind::RoomQuiet),
        },
        Fact::Tasks => match (was, now) {
            (Value::Many(was), Value::Many(now)) if now > was => Some(Kind::TaskBegan),
            _ => Some(Kind::TaskEnded),
        },
        Fact::Air | Fact::AirKnown => Some(Kind::Air),
        Fact::Health => health_news(was, now).then_some(Kind::Health),
    }
}

/// Whether the health's code going from `was` to `now` is news: its level changed (`ok`, `warn`, `error`, `stale`), or at
/// `error` or `stale` another part is the worst, one that failed. The worst of two parts at `warn` trading places is neither:
/// each still works. On Alex on 2 Jan the body and the board took turns as the worst at `warn`, each turn was told as news,
/// and `not-feeling-well` was picked 5 times with no part failed (E23, #13317).
fn health_news(was: &Value, now: &Value) -> bool {
    let level = |value: &Value| match value {
        Value::Code(code) => code.split(':').next().unwrap_or_default().to_owned(),
        _ => String::new(),
    };
    let level_now = level(now);
    level(was) != level_now || matches!(level_now.as_str(), "error" | "stale")
}
