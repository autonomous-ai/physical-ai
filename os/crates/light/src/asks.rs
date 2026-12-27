//! What is asked of the light, and what is shown for it: `light/command`,
//! `light/request`, what the ring drew (`light/reached`) and a person's stop in, `light/show`,
//! `light/outranked` and each ask's end (`act/progress`) out.
use crate::{
    SOURCE, SceneClock,
    calls::{Above, Lit},
    jobs::Until,
    requests::{End, Requests, SDK, sent_by_its_own},
};
use pai_bus::{Bus, Message, Publisher, Subscriber};
use pai_ipc::act_ends::ActEnds;
use pai_msgs::{
    ActProgress, ActRequest, Actor, Claim, DrawnLight, GateHold, GateStop, Light, LightOutranked,
    LightPattern, LightReached, LightRequest, LightShow, RobotOutcome, WorldState, WorldView,
    is_code,
};
use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
    time::Duration,
};

/// At most this many messages of a topic are taken in one look, so that a
/// flood of one never holds the other back.
const MOST_AT_ONCE: usize = 8;

/// How often a drawn light moves on: as a drawn move's shortest step.
const DRAWS_EVERY: Duration = Duration::from_millis(DrawnLight::LEAST_STEP_MS as u64);

/// The verb of a light's act, as `light.<colour>`, or `light.off`.
const LIT: &str = "light";

/// What was read and what was not, for `diagnostics`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub commands: u64,
    pub requests: u64,
    /// Not a message there is, or not a light there is on this clock.
    pub unreadable: u64,
    /// A message that could not be sent.
    pub unsaid: u64,
    /// A request from a service of the lamp's that asks `pai-act` ([`sent_by_its_own`]), refused.
    pub not_theirs: u64,
}

/// A light asked for by the `light` tool to end by itself: held by this program, which renews its
/// claim, since the call that asked for it is answered as it begins.
struct ForAWhile {
    request: LightRequest,
    /// None: it ends by its `until` alone.
    for_us: Option<u64>,
    /// When the ring was first seen to show it: its time counts from then, so the talk's own face,
    /// drawn over it, uses none of it up.
    shown_us: Option<u64>,
    /// When a person asked for it ([`Lit::said_us`]).
    said_us: Option<u64>,
    /// It ends by who is there ([`Lit::until`]).
    until: Option<Until>,
    /// Somebody has been in view while it stood.
    was_seen: bool,
}

/// Who is there, as `world/state`'s `here` has it.
#[derive(Clone, Copy, Debug)]
struct Here {
    someone: bool,
    /// The eyes have looked and found the place empty. `someone` false alone also stands for one who sleeps there.
    seen_empty: bool,
    /// The eyes see somebody.
    in_view: bool,
}

impl ForAWhile {
    /// Whether it is over by who is `here`. While that isn't known it errs on the person's side: none stays out on
    /// one the lamp doesn't see, and none grows bright on one who may still be there.
    fn over(&mut self, here: Option<Here>) -> bool {
        match self.until {
            None => false,
            Some(Until::Someone) => here.is_none_or(|here| here.someone),
            Some(Until::Nobody) => here.is_some_and(|here| {
                // Who asked from their bed never was in the place: that it is empty says nothing of them.
                self.was_seen |= here.in_view;
                self.was_seen && here.seen_empty && !here.someone
            }),
        }
    }
}

/// A light the lamp chose by itself is part of its mood: what it feels breathes in it, as it would in the light at
/// rest, and isn't covered by it. `request` so, one of those `held`: with the pace and depth of what it `feels`, down from
/// its own level. At the lowest there is nothing under it: it is said one up, and the ring keeps it under the light as
/// chosen; its colour stays as chosen. None for one that a person,
/// their computer, a skill or an agent asked for, one that is out and one that moves by itself: they stay as they are.
fn breathing(
    held: &[ForAWhile],
    feels: Option<&(Light, LightPattern)>,
    request: &LightRequest,
) -> Option<LightRequest> {
    let (glow, breath) = feels?;
    // The lamp's own mind asks under this program's name (`calls.rs`), and a person who said it is known. An agent's
    // light, a skill's and a computer's come under names of their own: they are for something, and stay steady.
    let own = request.claim.source == SOURCE
        && held.iter().any(|held| {
            let one = &held.request;
            one.claim.source == SOURCE && one.id == request.id && held.said_us.is_none()
        });
    if !own || !request.light.on || request.pattern.is_some() {
        return None;
    }
    let deep = glow.level.saturating_sub(breath.low).max(1);
    let mut felt = request.clone();
    felt.light.level = request.light.level.max(2);
    felt.pattern = Some(LightPattern {
        low: felt.light.level.saturating_sub(deep).max(1),
        ..*breath
    });
    Some(felt)
}

/// How long a light takes to go out while nobody is there: slowly, as something falling asleep (the owner,
/// 19 Oct, #1677).
const GOES_OUT_MS: u32 = 30_000;

/// The light as asked for: the person's own, and the requests over it.
pub struct Asks {
    commands: Subscriber,
    asked: Subscriber,
    /// What the ring drew: whether an ask's light was ever shown.
    reached: Subscriber,
    show: Publisher,
    outranked: Publisher,
    outcomes: Outcomes,
    requests: Requests,
    /// One for each asker, as every request is.
    for_a_while: Vec<ForAWhile>,
    /// A person's stop, from `pai-gate` alone.
    stops: Subscriber,
    /// What the gate holds (`gate/hold`), from `pai-gate` alone.
    holds: Subscriber,
    /// The world as `pai-world` has it: whether anybody is there.
    world: Subscriber,
    /// Who is there by the world's last word, and until when that holds.
    here: Option<(Here, u64)>,
    /// When the gate last said that the lamp may have been told to stop, while that is its last word.
    maybe_stop_us: Option<u64>,
    clock_id: String,
    /// The person's own light and its wall-clock stamp, once asked for.
    person: Option<(Light, u64)>,
    /// What was last said on `light/show`, and when.
    said: Option<(LightShow, u64)>,
    /// The light last said with what the lamp feels breathing in it: whose, as it was asked for, and as it was said.
    breathes: Option<(String, Light, Light)>,
    pub counts: Counts,
}

impl Asks {
    /// The asks on `bus`, whose claims are on the monotonic clock `clock_id`
    /// (the host's boot). The person's light begins as the one last asked
    /// for, if the bus keeps it.
    pub fn on(bus: &Bus, clock_id: &str) -> io::Result<Self> {
        let heard = (stops(bus)?, holds(bus)?, world(bus)?);
        Self::with(bus, clock_id, Outcomes::on(bus)?, heard)
    }

    /// [`Self::on`], each ask's outcome told, and a stop taken, at `scene`'s time and as its
    /// boot's. The claims are still on `clock_id`.
    pub fn on_scene(bus: &Bus, clock_id: &str, scene: &SceneClock) -> io::Result<Self> {
        let gate = scene.bus(bus.clone());
        let heard = (stops(&gate)?, holds(&gate)?, world(&gate)?);
        Self::with(bus, clock_id, Outcomes::on_scene(bus, scene)?, heard)
    }

    fn with(
        bus: &Bus,
        clock_id: &str,
        outcomes: Outcomes,
        (stops, holds, world): (Subscriber, Subscriber, Subscriber),
    ) -> io::Result<Self> {
        let commands = bus.subscribe_typed(Light::TOPICS[0], SOURCE, Light::TYPE)?;
        // With each sender as the kernel names it (`requests::sent_by_its_own`).
        let asked =
            bus.subscribe_typed_passing_callers(LightRequest::TOPIC, SOURCE, LightRequest::TYPE)?;
        let reached = bus.subscribe_typed(LightReached::TOPIC, SOURCE, LightReached::TYPE)?;
        let mut show =
            bus.publisher_declared(LightShow::TOPIC, &LightShow::declaration(), SOURCE)?;
        show.expires_after(Some(Duration::from_millis(LightShow::LASTS_MS)));
        let outranked = bus.publisher_declared(
            LightOutranked::TOPIC,
            &LightOutranked::declaration(),
            SOURCE,
        )?;
        let last = bus.latest(Light::TOPICS[0]).ok().flatten();
        let person = last.and_then(|message| {
            let light = message.parse::<Light>().ok()?;
            light.check().ok()?;
            Some((light, message.header.at_unix_ms))
        });
        Ok(Self {
            commands,
            asked,
            reached,
            show,
            outranked,
            outcomes,
            requests: Requests::new(clock_id),
            for_a_while: Vec::new(),
            stops,
            holds,
            world,
            here: None,
            maybe_stop_us: None,
            clock_id: clock_id.to_owned(),
            person,
            said: None,
            breathes: None,
            counts: Counts::default(),
        })
    }

    /// Hold `light` for its `seconds`, if it has any, from when the ring first shows it, for the ask `id`; a newer one
    /// of the same asker's takes its place. It ends as every ask does: at its time, or as the person asks for their own
    /// light, and at a person's stop, unless it is theirs; one with an `until`, also by who is there ([`ForAWhile::over`]).
    /// One the ring never shows lapses with its first claim.
    pub fn light_for(&mut self, mut lit: Lit, now_us: u64) {
        if self.a_moment(&lit, now_us) {
            lit.source = LightRequest::MOMENT.to_owned();
        }
        let goes_out = lit.until == Some(Until::Someone) && !lit.light.on;
        // For no one: for whoever is there, with nobody there, it would stand until they come and go again; for while
        // nobody is there, with somebody there or nobody known, it would be over in the first look.
        let someone = self.here.map(|(here, _)| here.someone);
        let late = match lit.until {
            None => false,
            Some(Until::Someone) => someone != Some(false),
            Some(Until::Nobody) => someone == Some(false),
        };
        let request = LightRequest {
            claim: Claim {
                source: lit.source,
                priority: lit.priority,
                clock_id: self.clock_id.clone(),
                until_us: now_us + if late { 0 } else { Claim::MOST_US },
            },
            light: lit.light,
            pattern: lit.pattern,
            fade_ms: goes_out.then_some(GOES_OUT_MS),
            pixels: None,
            drawn: None,
            id: Some(lit.id),
            cause: lit.cause,
        };
        self.requests.take(request.clone(), now_us, false);
        if late {
            // It ended there. What its asker had before goes on, and is renewed for its own time.
            return;
        }
        let source = &request.claim.source;
        self.for_a_while
            .retain(|held| held.request.claim.source != *source);
        self.for_a_while.push(ForAWhile {
            request,
            for_us: lit.seconds.map(|seconds| seconds * 1_000_000),
            shown_us: None,
            said_us: lit.said_us,
            until: lit.until,
            was_seen: self.here.is_some_and(|(here, _)| here.in_view),
        });
    }

    /// Whether `lit` is a moment in a light that somebody asked for before: another light, over sooner than that one. The same
    /// light with less time is that one's new time.
    fn a_moment(&self, lit: &Lit, now_us: u64) -> bool {
        let Some(over_us) = lit.seconds.filter(|_| lit.until.is_none()) else {
            return false;
        };
        let over_us = now_us + over_us * 1_000_000;
        lit.source == LightRequest::THEIRS
            && self.for_a_while.iter().any(|held| {
                let request = &held.request;
                let ends_us = (held.for_us).map(|for_us| held.shown_us.unwrap_or(now_us) + for_us);
                request.claim.source == lit.source
                    && (&request.light, request.pattern) != (&lit.light, lit.pattern)
                    && ends_us.is_none_or(|ends_us| over_us < ends_us)
            })
    }

    /// A person's stop ends each light held for a while but the ones a person or their computer
    /// asked for: those are theirs, as their own light is (the PM, 10:45 25 Dec on #12831). One that stays for as
    /// long as they are there stays through it too: a stop ends what goes on, and a light that stands there doesn't.
    fn stops(&mut self) {
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.stops.recv(Duration::ZERO) else {
                break;
            };
            if GateStop::read(&message).is_none() {
                continue;
            }
            let requests = &mut self.requests;
            self.for_a_while.retain(|held| {
                let source = &held.request.claim.source;
                let stands = held.until == Some(Until::Nobody);
                let stays = stands || held.said_us.is_some() || source.starts_with(SDK);
                if let Some(id) = held.request.id.as_deref().filter(|_| !stays) {
                    requests.stop(id);
                }
                stays
            });
        }
    }

    /// While the lamp may have been told to stop, what is drawn on the ring stands still, as the body
    /// does, and goes on from there when the gate lets go. A gate gone silent lets go too.
    fn holds(&mut self, now_us: u64) {
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.holds.recv(Duration::ZERO) else {
                break;
            };
            if let Some(hold) = message
                .parse::<GateHold>()
                .ok()
                .filter(|hold| hold.check().is_ok())
            {
                let maybe = hold.why.as_deref() == Some(GateHold::MAYBE_STOP);
                self.maybe_stop_us = maybe.then_some(now_us);
            }
        }
        self.maybe_stop_us = self.maybe_stop_us.filter(|&at| now_us < lets_go(at));
        self.requests
            .stand_still(self.maybe_stop_us.is_some(), now_us);
    }

    /// The light held at `now_us` over the person's own for as long as they are there, while the ring shows it.
    pub fn lives_by(&self, now_us: u64) -> Option<Light> {
        let theirs = |held: &&ForAWhile| {
            let request = &held.request;
            let goes_on = (request.id.as_deref()).and_then(|id| self.requests.goes_on(id));
            held.until == Some(Until::Nobody)
                && goes_on == Some(true)
                && now_us < request.claim.until_us
        };
        let held = self.for_a_while.iter().rev().find(theirs)?;
        Some(held.request.light.clone())
    }

    /// What shows over the person's own light at `now_us`.
    pub fn above(&self, now_us: u64) -> Above {
        Above {
            lives_by: self.lives_by(now_us),
            light: self.requests.over_theirs(now_us).cloned(),
        }
    }

    /// The light held for a while for `source` is taken back: the ask `of`, or none, whichever it
    /// is. Whether there was one.
    pub fn take_back(&mut self, source: &str, of: Option<&str>) -> bool {
        let its = |held: &ForAWhile| {
            let id = held.request.id.as_deref();
            held.request.claim.source == source && of.is_none_or(|of| id == Some(of))
        };
        let Some(at) = self.for_a_while.iter().position(its) else {
            return false;
        };
        let held = self.for_a_while.swap_remove(at);
        let id = held.request.id.unwrap_or_default();
        let goes = self.requests.goes_on(&id).is_some();
        self.requests.withdraw(&id);
        goes
    }

    /// Who is there, for as long as the world's word holds.
    fn world(&mut self, now_us: u64) {
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.world.recv(Duration::ZERO) else {
                break;
            };
            if message.header.source != WorldState::SOURCE {
                continue;
            }
            let view = message.parse::<WorldView>().ok();
            self.here = view.and_then(|view| {
                let here = view.here?;
                let here = Here {
                    someone: here.someone,
                    seen_empty: here.seen_empty,
                    in_view: view.state.people_in_view > 0,
                };
                Some((here, now_us + WorldState::LASTS.as_micros() as u64))
            });
        }
        self.here = self.here.filter(|(_, until)| now_us < *until);
    }

    /// Renew the claim of each light held for a while, until its time is up.
    fn renew(&mut self, now_us: u64) {
        let here = self.here.map(|(here, _)| here);
        let requests = &mut self.requests;
        self.for_a_while.retain_mut(|held| {
            if held.over(here) {
                // Its claim ends here, as at its time: it did what it was for.
                held.request.claim.until_us = now_us;
                requests.take(held.request.clone(), now_us, false);
                return false;
            }
            let id = held.request.id.as_deref().unwrap_or_default();
            let Some(shown) = requests.goes_on(id) else {
                return false;
            };
            let first_shown = shown && held.shown_us.is_none();
            if first_shown {
                held.shown_us = Some(now_us);
            }
            let Some(shown_us) = held.shown_us else {
                return true;
            };
            let ends_us = (held.for_us).map_or(u64::MAX, |for_us| shown_us + for_us);
            let claim = &mut held.request.claim;
            let half_over = claim.until_us.saturating_sub(now_us) < Claim::MOST_US / 2;
            if first_shown || (half_over && claim.until_us < ends_us) {
                claim.until_us = ends_us.min(now_us + Claim::MOST_US);
                requests.take(held.request.clone(), now_us, false);
            }
            true
        });
    }

    /// The sockets to wait on for the next ask.
    pub fn sockets(&self) -> [BorrowedFd<'_>; 6] {
        [
            self.commands.as_fd(),
            self.asked.as_fd(),
            self.reached.as_fd(),
            self.stops.as_fd(),
            self.holds.as_fd(),
            self.world.as_fd(),
        ]
    }

    /// Take what was asked since the last look, at `now_us` on the claims'
    /// clock, tell each asker that lost and how each ask that is over went,
    /// and say what is shown: when it changes and once a second.
    pub fn look(&mut self, now_us: u64) {
        // First, for what the ring drew it drew before what is asked now.
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.reached.recv(Duration::ZERO) else {
                break;
            };
            match message.parse::<LightReached>() {
                Ok(shown) => {
                    let asked = (self.breathes.as_ref())
                        .filter(|(whose, _, said)| *whose == shown.source && *said == shown.light)
                        .map_or(&shown.light, |(_, asked, _)| asked);
                    self.requests.reached(&shown.source, asked);
                }
                Err(_) => self.counts.unreadable += 1,
            }
        }
        for (id, cause, light, asked_us) in self.requests.begun() {
            let ask = (id.as_str(), cause.as_deref());
            let told = self.outcomes.started(ask, named(&light), asked_us, now_us);
            self.counts.unsaid += u64::from(!told);
        }
        self.stops();
        self.holds(now_us);
        self.world(now_us);
        // The newest wall-clock stamp of a person's light read in this look,
        // if one was: a light read is the person asking, whatever its stamp
        // says after the clock was set back.
        let mut person_in_look: Option<u64> = None;
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.commands.recv(Duration::ZERO) else {
                break;
            };
            let Some(light) = message
                .parse::<Light>()
                .ok()
                .filter(|light| light.check().is_ok())
            else {
                self.counts.unreadable += 1;
                continue;
            };
            let at = message.header.at_unix_ms;
            self.counts.commands += 1;
            self.person = Some((light, at));
            person_in_look = Some(person_in_look.map_or(at, |newest| newest.max(at)));
        }
        if person_in_look.is_some() {
            self.requests.person_asked(now_us);
        }
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some((message, caller))) = self.asked.recv_from(Duration::ZERO) else {
                break;
            };
            let unit = caller.and_then(|caller| caller.unit);
            self.asked_one(&message, unit.as_deref(), now_us, person_in_look);
        }
        self.renew(now_us);
        let (outcomes, unsaid) = (&mut self.outcomes, &mut self.counts.unsaid);
        self.requests.ends(now_us, |end| {
            *unsaid += u64::from(!tell(outcomes, end, now_us))
        });
        self.requests
            .answer_over(now_us, self.person.as_ref().map(|(light, _)| light));
        let outranked = &mut self.outranked;
        self.requests.outranked(now_us, |source, by| {
            let told = LightOutranked {
                source: source.to_owned(),
                by: by.to_owned(),
            };
            *unsaid += u64::from(outranked.publish_json(now_us, &told).is_err());
        });
        self.say(now_us);
    }

    /// One `light/request` read at `now_us`, sent by the system service
    /// `unit` as the kernel named it, if it named one.
    fn asked_one(
        &mut self,
        message: &Message,
        unit: Option<&str>,
        now_us: u64,
        person_in_look: Option<u64>,
    ) {
        let Ok(request) = message.parse::<LightRequest>() else {
            self.counts.unreadable += 1;
            return;
        };
        if message.expired {
            return;
        }
        if !sent_by_its_own(&request, unit) {
            self.counts.not_theirs += 1;
            self.requests.refuse_sender(&request, now_us);
            return;
        }
        let known = self.requests.knows(&request);
        if known {
            self.counts.requests += 1;
        } else {
            self.counts.unreadable += 1;
        }
        // Sent at or before a person's light read in this same look: a
        // tie goes to the person. Wall clocks order only what one look
        // reads, so a clock set back cannot hold a later request off;
        // across looks, reading order is.
        let before_person = person_in_look.is_some_and(|at| message.header.at_unix_ms <= at);
        // A new ask stands on the light's list before it is taken. One asked again is there, or over.
        let new = (request.id.as_ref()).filter(|id| known && self.requests.is_new(id));
        let ask = new.map(|id| pai_msgs::ActHeldAsk {
            id: id.clone(),
            cause: request.cause.clone(),
            who: Actor::Light,
            what: named(&request.light),
            at_us: now_us,
        });
        if let Some(ask) = ask
            && !self.outcomes.keeps(ask)
        {
            self.requests.refuse(&request, "busy", now_us);
            return;
        }
        self.requests.take(request, now_us, before_person);
    }

    /// Tell how each ask still held went, as the program stops.
    pub fn stop(&mut self, now_us: u64) {
        let (outcomes, unsaid) = (&mut self.outcomes, &mut self.counts.unsaid);
        self.requests.stopped(now_us, |end| {
            *unsaid += u64::from(!tell(outcomes, end, now_us))
        });
    }

    fn say(&mut self, now_us: u64) {
        let (mut request, taken_at_us) = self.requests.shown_taken(now_us).unzip();
        let feels = self.requests.feels(now_us);
        let felt = (request.as_ref())
            .and_then(|request| breathing(&self.for_a_while, feels.as_ref(), request));
        self.breathes = felt.and_then(|felt| {
            let said = felt.light.clone();
            let asked = request.replace(felt)?;
            Some((asked.claim.source, asked.light, said))
        });
        let (person, person_at_ms) = self.person.clone().unzip();
        let show = LightShow {
            person,
            person_at_ms,
            request,
            taken_at_us,
            chosen: (self.breathes.as_ref()).map(|(_, chosen, _)| chosen.clone()),
        };
        if self.said.as_ref().is_some_and(|(said, at)| {
            *said == show && now_us.saturating_sub(*at) < LightShow::EVERY_MS * 1_000
        }) {
            return;
        }
        self.counts.unsaid += u64::from(self.show.publish_json(now_us, &show).is_err());
        self.said = Some((show, now_us));
    }

    /// How long nothing is due after `now_us` unless something is asked: until
    /// the next claim lapses, the light is to be said again, or a drawn one has moved on.
    pub fn rest(&self, now_us: u64) -> Duration {
        let say = self
            .said
            .as_ref()
            .map_or(now_us, |(_, at)| at + LightShow::EVERY_MS * 1_000);
        let lapse = self.requests.next_lapse(now_us).unwrap_or(u64::MAX);
        if self.requests.plays(now_us) {
            return DRAWS_EVERY;
        }
        let lets_go = self.maybe_stop_us.map_or(u64::MAX, lets_go);
        Duration::from_micros(say.min(lapse).min(lets_go).saturating_sub(now_us))
    }
}

/// `act/request` from `pai-gate` alone, which asks a person's stop there.
fn stops(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_from(
        ActRequest::TOPIC,
        SOURCE,
        ActRequest::TYPE,
        GateStop::WRITERS,
    )
}

/// The world as `pai-world` says it, each second and on change.
fn world(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_typed(WorldState::TOPIC, SOURCE, WorldState::TYPE)
}

/// Until when the gate's hold said at `at_us` is good.
fn lets_go(at_us: u64) -> u64 {
    at_us + GateHold::LASTS.as_micros() as u64
}

/// `gate/hold` from `pai-gate` alone.
fn holds(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_from(GateHold::TOPIC, SOURCE, GateHold::TYPE, GateStop::WRITERS)
}

/// Where the asks' outcomes go: `act/progress`, stamped on the host's clock,
/// or on a scene's.
pub(crate) struct Outcomes {
    ends: ActEnds,
    scene: Option<SceneClock>,
}

impl Outcomes {
    pub(crate) fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            ends: ActEnds::on(bus, SOURCE)?,
            scene: None,
        })
    }

    pub(crate) fn on_scene(bus: &Bus, scene: &SceneClock) -> io::Result<Self> {
        let mut outcomes = Self::on(&scene.bus(bus.clone()))?;
        outcomes.ends.stamp_monotonic_clock();
        outcomes.scene = Some(scene.clone());
        Ok(outcomes)
    }

    /// The outcome `made` for the time it is told at: `now_us`, or the
    /// scene's. Whether it was sent.
    pub(crate) fn publish(&mut self, now_us: u64, made: impl FnOnce(u64) -> RobotOutcome) -> bool {
        let at_us = self.scene.as_ref().map_or(now_us, SceneClock::now_us);
        let outcome = made(at_us.max(1));
        outcome.check().is_ok() && self.ends.tell(at_us, &outcome).is_ok()
    }

    /// `ask` is the light's until its end is told. Whether its asker still waits, until `deadline`.
    pub(crate) fn takes(&self, ask: pai_msgs::ActHeldAsk, deadline: std::time::Instant) -> bool {
        self.keeps(ask) && std::time::Instant::now() < deadline
    }

    /// The same for an ask on the topic, which has no yes for anybody to wait for.
    fn keeps(&self, mut ask: pai_msgs::ActHeldAsk) -> bool {
        let at_us = self.scene.as_ref().map_or(ask.at_us, SceneClock::now_us);
        ask.at_us = at_us.max(1);
        self.ends.holds().keeps(ask)
    }

    /// The light `what` of the ask `(id, cause)` shows, first asked at `asked_us`. Whether it was sent.
    fn started(
        &mut self,
        ask: (&str, Option<&str>),
        what: String,
        asked_us: u64,
        now_us: u64,
    ) -> bool {
        let at_us = self.scene.as_ref().map_or(now_us, SceneClock::now_us);
        let took_ms = now_us.saturating_sub(asked_us) / 1_000;
        let act = ActProgress::started(ask, pai_msgs::ActSort::Light, what, at_us.max(1), took_ms);
        act.check().is_ok() && self.ends.goes_on(&act).is_ok()
    }
}

/// A light as an act is named by it. One refused may name a colour there is not.
fn named(light: &Light) -> String {
    let colour = if light.on { &light.colour } else { "off" };
    RobotOutcome::act(LIT, Some(colour)).unwrap_or_else(|| LIT.to_owned())
}

/// An ask's one end, and whether it was sent. How long it took is
/// on the claims' clock, `now_us`'s, in a scene too.
fn tell(outcomes: &mut Outcomes, end: End, now_us: u64) -> bool {
    let what = named(&end.light);
    outcomes.publish(now_us, |at_us| RobotOutcome {
        ask: end.id,
        cause: end.cause,
        who: Actor::Light,
        what,
        outcome: end.went,
        effect: None,
        changes: Vec::new(),
        why: end.why.map(str::to_owned),
        by: end.by.filter(|by| is_code(by)),
        by_ask: None,
        from: None,
        at_us,
        took_ms: now_us.saturating_sub(end.asked_us) / 1_000,
        undone: Vec::new(),
        heard: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{Writer, caller::Caller};
    use pai_msgs::ActStatus;
    use pai_msgs::{Priority, StopBy, Went};

    const S: u64 = 1_000_000;
    const GATE_AS_ROOT: &[Writer] = &[Writer::new("pai-gate.service", "root")];

    /// What a person does while a light for a while is held, and at which second.
    enum Then {
        Nothing,
        OwnLight(u64),
        /// A stop, when a person asked for the light, if one did, and whose it is.
        Stop(StopBy, u64, Option<u64>, &'static str),
        /// For whoever is there, or while nobody is, and who is there at each second by the world, which may say
        /// nothing.
        Until(Until, Says),
        /// For as long as they are there, and they say or press a stop.
        StopWhileThere(StopBy, u64),
        /// For as long as they are there, and they set another light of their own.
        OwnWhileThere(u64),
        /// For while nobody is there, and somebody asks for their own light from where they aren't seen.
        OwnUnseen(u64),
    }

    type Says = fn(u64) -> Option<Here>;

    /// Somebody is in the place, before its eyes.
    const IN_VIEW: Here = Here {
        someone: true,
        seen_empty: false,
        in_view: true,
    };

    /// Nobody in view, whether somebody counts as there, and whether the place was seen empty.
    fn unseen(someone: bool, seen_empty: bool) -> Here {
        Here {
            someone,
            seen_empty,
            in_view: false,
        }
    }

    /// `world/state` with `here`, by its own type.
    fn world_with(here: Here) -> WorldView {
        let view = serde_json::json!({
            "people_in_view": u8::from(here.in_view), "known_in_view": 0, "facing_lamp": 0,
            "someone_talking": false, "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1,
            "here": {"someone": here.someone, "since_us": 1, "seen_empty": here.seen_empty},
        });
        serde_json::from_value(view).unwrap()
    }

    /// A light for a while on a bus of its own, looked at each second, first shown at `shown_s`:
    /// when it was last shown, and its ends.
    fn a_while(
        name: &str,
        seconds: Option<u64>,
        shown_s: u64,
        then: Then,
    ) -> (u64, Vec<RobotOutcome>) {
        let root = std::path::PathBuf::from(format!("/tmp/pl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let mut told = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let mut ring = bus
            .publisher_declared(LightReached::TOPIC, &LightReached::declaration(), "voice")
            .unwrap();
        let mut app = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "cloud")
            .unwrap();
        let mut world = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        let gate = || Caller {
            unit: Some("pai-gate.service".into()),
            uid: 0,
            pid: std::process::id(),
        };
        asks.stops = bus
            .subscribe_from_naming(
                ActRequest::TOPIC,
                "stops",
                ActRequest::TYPE,
                GATE_AS_ROOT,
                Box::new(move |_| Some(gate())),
            )
            .unwrap();
        let mut asking = bus
            .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
            .unwrap();
        let light = Light::new(true, "blue", 3).unwrap();
        let source = match then {
            Then::Stop(.., source) => source,
            _ => SOURCE,
        };
        let lit = Lit {
            id: "a-1".into(),
            source: source.into(),
            cause: Some("l-1".into()),
            light: light.clone(),
            pattern: None,
            seconds,
            priority: Priority::Conversation,
            said_us: match then {
                Then::Stop(_, _, light_s, _) => light_s.map(|at| at * S),
                _ => None,
            },
            until: match then {
                Then::Until(until, _) => Some(until),
                Then::StopWhileThere(..) | Then::OwnWhileThere(..) => Some(Until::Nobody),
                Then::OwnUnseen(..) => Some(Until::Someone),
                _ => None,
            },
        };
        let mut says = |at: u64| {
            let says = match then {
                Then::Until(_, says) => says(at),
                Then::OwnUnseen(..) => Some(unseen(false, false)),
                Then::StopWhileThere(..) | Then::OwnWhileThere(..) => Some(IN_VIEW),
                _ => None,
            };
            if let Some(here) = says {
                world.publish_json(at * S, &world_with(here)).unwrap();
            }
        };
        says(0);
        asks.look(0);
        asks.light_for(lit, S);
        let mut last = 0;
        for at in 1..=120 {
            says(at);
            if at == shown_s {
                let reached = LightReached {
                    source: source.into(),
                    light: light.clone(),
                };
                ring.publish_json(at * S, &reached).unwrap();
            }
            match then {
                Then::OwnLight(own_s) | Then::OwnUnseen(own_s) | Then::OwnWhileThere(own_s)
                    if own_s == at =>
                {
                    let own = Light::new(true, "pink", 2).unwrap();
                    app.publish_json(at * S, &own).unwrap();
                }
                Then::Stop(by, stop_s, ..) | Then::StopWhileThere(by, stop_s) if stop_s == at => {
                    let stop = GateStop {
                        id: "l-2".into(),
                        by,
                        at_us: at * S,
                        said_us: None,
                    };
                    asking.publish_json(at * S, &stop.asks()).unwrap();
                }
                _ => {}
            }
            asks.look(at * S);
            let shows = asks.requests.shown(at * S).is_some();
            if shows {
                last = at;
            }
            // The light they live by, for as long as the ring shows it, and only one that stays while they do.
            let stays = matches!(
                then,
                Then::Until(Until::Nobody, _) | Then::StopWhileThere(..) | Then::OwnWhileThere(..)
            );
            let lives_by = (shows && stays && at >= shown_s).then(|| light.clone());
            assert_eq!(asks.lives_by(at * S), lives_by, "{name} at {at}");
        }
        let mut ends = Vec::new();
        while let Some(message) = told.recv(Duration::from_millis(20)).unwrap() {
            ends.push(message.parse().unwrap());
        }
        let _ = std::fs::remove_dir_all(&root);
        (last, ends)
    }

    /// Told as the ring first shows it and never again, then its end.
    #[test]
    fn an_ask_starts_once_as_the_ring_shows_it() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-began-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let mut told = bus
            .subscribe_typed(ActProgress::TOPIC, "test", ActProgress::TYPE)
            .unwrap();
        let light = Light::new(true, "blue", 3).unwrap();
        let lit = Lit {
            id: "a-1".into(),
            source: SOURCE.into(),
            cause: Some("l-1".into()),
            light: light.clone(),
            pattern: None,
            seconds: Some(4),
            priority: Priority::Conversation,
            said_us: None,
            until: None,
        };
        asks.light_for(lit, S);
        asks.look(S);
        for at in 3..=9 {
            if at < 6 {
                asks.requests.reached(SOURCE, &light);
            }
            asks.look(at * S);
        }
        let told: Vec<ActProgress> = std::iter::from_fn(|| told.recv(Duration::ZERO).unwrap())
            .map(|message| message.parse().unwrap())
            .collect();
        let _ = std::fs::remove_dir_all(&root);
        let told: Vec<_> = (told.iter())
            .map(|act| {
                act.check().unwrap();
                (act.id.as_str(), act.status, act.at_us, act.took_ms)
            })
            .collect();
        let (started, done) = (ActStatus::Started, ActStatus::Done);
        assert_eq!(told[0], ("a-1", started, 3 * S, 2_000));
        assert_eq!((told.len(), told[1].1), (2, done), "{told:?}");
    }

    /// Its time counts from when the ring first shows it, longer than one claim lasts, and it ends
    /// once.
    #[test]
    fn a_light_for_a_while_lasts_its_time_from_when_it_is_seen() {
        let (last, ends) = a_while("while", Some(70), 20, Then::Nothing);
        assert_eq!(last, 89, "70 s from 20");
        let [end] = &ends[..] else { panic!("{ends:?}") };
        assert_eq!((end.ask.as_str(), end.outcome), ("a-1", Went::Did));
        assert_eq!(end.what, "light.blue");
    }

    /// A light for while nobody is there holds past a claim and ends in the look somebody is there, having done
    /// what it was for. So it does once nobody can tell, and it never shows to one who is there already.
    #[test]
    fn a_light_for_while_nobody_is_there_ends_as_somebody_comes() {
        let cases: [(&str, Says, u64, Went); 4] = [
            (
                "comes",
                |at| {
                    Some(if at < 50 {
                        unseen(false, true)
                    } else {
                        IN_VIEW
                    })
                },
                49,
                Went::Did,
            ),
            ("speaks", |at| Some(unseen(at >= 50, true)), 49, Went::Did),
            (
                "silent",
                |at| (at < 50).then_some(unseen(false, true)),
                51,
                Went::Did,
            ),
            ("there", |_| Some(IN_VIEW), 0, Went::Dropped),
        ];
        for (name, says, lasts_s, went) in cases {
            let (last, ends) = a_while(name, Some(100), 2, Then::Until(Until::Someone, says));
            assert_eq!(last, lasts_s, "{name}");
            let [end] = &ends[..] else {
                panic!("{name}: {ends:?}")
            };
            assert_eq!(end.outcome, went, "{name}");
        }
        // Their own light shows as they ask for it, though nobody is seen, and it doesn't go out again.
        let (last, ends) = a_while("unseen", Some(100), 2, Then::OwnUnseen(10));
        assert_eq!((last, ends[0].outcome), (9, Went::Cut));
        // Its time ends it too, with nobody there still. With none it goes on until they come.
        let nobody = Then::Until(Until::Someone, |_| Some(unseen(false, false)));
        assert_eq!(a_while("empty", Some(70), 2, nobody).0, 71);
        let comes = Then::Until(Until::Someone, |at| Some(unseen(at >= 100, false)));
        let (last, ends) = a_while("comes", None, 2, comes);
        assert_eq!((last, ends[0].outcome), (99, Went::Did));
    }

    /// A light that is dimmed for the night stays for as long as they do, and ends once they have left the place
    /// and it is seen empty. It never grows bright on one who may be there still.
    #[test]
    fn a_light_for_whoever_is_there_stays_until_they_have_gone() {
        let cases: [(&str, Says, u64); 8] = [
            // Out of view, then no longer counted, then the place seen empty.
            (
                "gone",
                |at| {
                    Some(if at < 40 {
                        IN_VIEW
                    } else {
                        unseen(at < 50, at >= 60)
                    })
                },
                59,
            ),
            ("stays", |_| Some(IN_VIEW), 101),
            // Face down on the desk, in the dark or behind a camera that was shut: nobody counts, and the place
            // was not seen empty.
            (
                "sleeps",
                |at| {
                    Some(if at < 10 {
                        IN_VIEW
                    } else {
                        unseen(at < 30, false)
                    })
                },
                101,
            ),
            // Gone by the morning.
            (
                "morning",
                |at| {
                    Some(if at < 10 {
                        IN_VIEW
                    } else {
                        unseen(at < 30, at >= 80)
                    })
                },
                79,
            ),
            ("quiet", |at| (at < 50).then_some(IN_VIEW), 101),
            // Asked for from bed: the desk was empty all along.
            ("bed", |at| Some(unseen(at < 30, true)), 101),
            // The same, and the world begins again in the night.
            (
                "again",
                |at| (!(50..60).contains(&at)).then_some(unseen(at < 30, true)),
                101,
            ),
            // Then they come to the desk, and leave it.
            (
                "up",
                |at| {
                    Some(match at {
                        50..60 => IN_VIEW,
                        60.. => unseen(at < 70, at >= 80),
                        _ => unseen(at < 30, true),
                    })
                },
                79,
            ),
        ];
        for (name, says, lasts_s) in cases {
            let (last, ends) = a_while(name, Some(100), 2, Then::Until(Until::Nobody, says));
            assert_eq!(last, lasts_s, "{name}");
            let [end] = &ends[..] else {
                panic!("{name}: {ends:?}")
            };
            assert_eq!(end.outcome, Went::Did, "{name}");
        }
        // Another light of their own is the one a step goes from in the very next look.
        let (last, ends) = a_while("other", Some(100), 2, Then::OwnWhileThere(10));
        assert_eq!((last, ends[0].outcome), (9, Went::Cut));
        // Asked for with nobody there it never shows: it would wait for whoever comes home.
        let alone = Then::Until(Until::Nobody, |at| {
            Some(if at < 50 {
                unseen(false, false)
            } else {
                IN_VIEW
            })
        });
        let (last, ends) = a_while("alone", Some(100), 2, alone);
        assert_eq!((last, ends.len(), ends[0].outcome), (0, 1, Went::Dropped));
    }

    /// Without a time limit, silence and a stop still leave the evening light alone.
    #[test]
    fn the_evening_light_without_seconds_waits_for_an_empty_place() {
        let back = Then::Until(Until::Nobody, |at| match at {
            0..=9 => Some(IN_VIEW),
            10..=69 => None,
            _ => Some(unseen(false, true)),
        });
        let (last, ends) = a_while("seeagain", None, 2, back);
        let [end] = &ends[..] else { panic!("{ends:?}") };
        assert_eq!((last, end.outcome), (69, Went::Did));

        for (name, by) in [("saidstop", StopBy::Said), ("pressedstop", StopBy::Touch)] {
            let (last, ends) = a_while(name, None, 2, Then::StopWhileThere(by, 10));
            assert_eq!(last, 120, "{name}");
            assert!(ends.is_empty(), "{name}: {ends:?}");
        }
    }

    /// The person's own light ends it, and it doesn't come back.
    #[test]
    fn the_persons_own_light_ends_a_light_for_a_while() {
        let (last, ends) = a_while("own", Some(70), 2, Then::OwnLight(10));
        assert_eq!(last, 9);
        let [end] = &ends[..] else { panic!("{ends:?}") };
        assert_eq!(
            (end.outcome, end.by.as_deref()),
            (Went::Cut, Some("person"))
        );
    }

    /// A person's stop, said or pressed, ends a light of the lamp's own and a skill's. It
    /// leaves the one a person asked for, and their computer's.
    #[test]
    fn a_persons_stop_leaves_only_the_lights_for_a_while_that_are_theirs() {
        let (said, press) = (StopBy::Said, StopBy::Touch);
        let ended = [
            (said, None, SOURCE),
            (press, None, SOURCE),
            (said, None, "skill:tea"),
        ];
        for (n, (by, light_s, source)) in ended.into_iter().enumerate() {
            let then = Then::Stop(by, 10, light_s, source);
            let (last, ends) = a_while(&format!("stop{n}"), Some(70), 2, then);
            assert_eq!(last, 9);
            let [end] = &ends[..] else { panic!("{ends:?}") };
            assert_eq!(
                (end.outcome, end.why.as_deref(), end.by.as_deref()),
                (Went::Cut, Some("stop"), Some("person"))
            );
        }
        for (n, (light_s, source)) in [(Some(1), SOURCE), (None, "control:c_1")]
            .into_iter()
            .enumerate()
        {
            let then = Then::Stop(said, 10, light_s, source);
            let (last, _) = a_while(&format!("theirs{n}"), Some(70), 2, then);
            assert_eq!(last, 71);
        }
        // The evening's light only stands there: a stop of what the lamp says doesn't make the room bright.
        for (name, by) in [("evening", said), ("evening2", press)] {
            let (last, ends) = a_while(name, Some(70), 2, Then::StopWhileThere(by, 10));
            assert_eq!((last, ends[0].outcome), (71, Went::Did), "{name}");
        }
    }

    /// Two askers' lights with a time don't end each other: the one that ranks higher shows, and the
    /// other after it. A newer one of the same asker's takes its place.
    #[test]
    fn each_asker_has_a_light_for_a_while_of_its_own() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-askers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut asks = Asks::on(&Bus::new(&root).unwrap(), "boot").unwrap();
        let mut ask = |id: &str, source: &str, colour: &str, seconds, priority, at: u64| {
            let lit = Lit {
                id: id.into(),
                source: source.into(),
                cause: None,
                light: Light::new(true, colour, 3).unwrap(),
                pattern: None,
                seconds: Some(seconds),
                priority,
                said_us: None,
                until: None,
            };
            asks.light_for(lit, at * S);
            let light = Light::new(true, colour, 3).unwrap();
            asks.requests.reached(source, &light);
            asks.look(at * S);
        };
        ask("a-1", SOURCE, "green", 60, Priority::Conversation, 1);
        ask("a-2", "skill:focus", "blue", 60, Priority::Skill, 2);
        ask("a-3", SOURCE, "pink", 10, Priority::Conversation, 3);
        let shown = |asks: &Asks, at: u64| {
            let shown = asks.requests.shown(at * S);
            shown.map(|request| request.light.colour.clone())
        };
        assert_eq!(asks.for_a_while.len(), 2);
        assert_eq!(shown(&asks, 4).as_deref(), Some("pink"));
        asks.look(14 * S);
        assert_eq!(shown(&asks, 14).as_deref(), Some("blue"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A light for whoever is there, asked with nobody there, ends at once. The one its asker had before stays for its
    /// whole time, longer than one claim, and is done only then.
    #[test]
    fn a_light_for_no_one_leaves_the_one_before_it_its_whole_time() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-no-one-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut told = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let lit = |colour: &str, seconds, until| Lit {
            id: colour.into(),
            source: SOURCE.into(),
            cause: None,
            light: Light::new(true, colour, 3).unwrap(),
            pattern: None,
            seconds,
            priority: Priority::Conversation,
            said_us: Some(S),
            until,
        };
        let green = lit("green", Some(100), None);
        let light = green.light.clone();
        asks.light_for(green, S);
        asks.requests.reached(SOURCE, &light);
        asks.look(S);
        let nobody = Here {
            someone: false,
            seen_empty: true,
            in_view: false,
        };
        let mut last = 0;
        for at in 2..=120 {
            asks.here = Some((nobody, (at + 5) * S));
            if at == 20 {
                asks.light_for(lit("blue", None, Some(Until::Nobody)), at * S);
            }
            asks.look(at * S);
            if let Some(shown) = asks.requests.shown(at * S) {
                assert_eq!(shown.light, light);
                last = at;
            }
        }
        assert_eq!(last, 100);
        let mut ends = Vec::new();
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            let end: RobotOutcome = message.parse().unwrap();
            ends.push((end.ask, end.outcome));
        }
        let over = |ask: &str, went| (ask.to_owned(), went);
        assert_eq!(
            ends,
            [over("blue", Went::Dropped), over("green", Went::Did)]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The same for its twin: a light for while nobody is there, asked with somebody there.
    #[test]
    fn a_light_for_while_nobody_is_there_leaves_the_one_before_it_with_somebody_there() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-no-one2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut told = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let lit = |colour: &str, seconds, until| Lit {
            id: colour.into(),
            source: SOURCE.into(),
            cause: None,
            light: Light::new(true, colour, 3).unwrap(),
            pattern: None,
            seconds,
            priority: Priority::Conversation,
            said_us: Some(S),
            until,
        };
        let green = lit("green", Some(100), None);
        let light = green.light.clone();
        asks.light_for(green, S);
        asks.requests.reached(SOURCE, &light);
        asks.look(S);
        let nobody = Here {
            someone: true,
            seen_empty: false,
            in_view: true,
        };
        let mut last = 0;
        for at in 2..=120 {
            asks.here = Some((nobody, (at + 5) * S));
            if at == 20 {
                asks.light_for(lit("blue", None, Some(Until::Someone)), at * S);
            }
            asks.look(at * S);
            if let Some(shown) = asks.requests.shown(at * S) {
                assert_eq!(shown.light, light);
                last = at;
            }
        }
        assert_eq!(last, 100);
        let mut ends = Vec::new();
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            let end: RobotOutcome = message.parse().unwrap();
            ends.push((end.ask, end.outcome));
        }
        let over = |ask: &str, went| (ask.to_owned(), went);
        assert_eq!(
            ends,
            [over("blue", Went::Dropped), over("green", Went::Did)]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Its asker alone takes a light with a time back, by its id or whichever it has. It ends once,
    /// as taken back; one that is over can't be.
    #[test]
    fn an_asker_takes_back_its_own_light_for_a_while() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-back-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut told = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        for (id, source) in [("a-1", SOURCE), ("a-2", "agent:7"), ("a-3", "agent:8")] {
            let light = Light::new(true, "blue", 3).unwrap();
            let lit = Lit {
                id: id.into(),
                source: source.into(),
                cause: None,
                light: light.clone(),
                pattern: None,
                seconds: Some(60),
                priority: Priority::Skill,
                said_us: None,
                until: None,
            };
            asks.light_for(lit, S);
            asks.requests.reached(source, &light);
        }
        assert!(!asks.take_back("agent:7", Some("a-1")), "another's");
        assert!(asks.take_back("agent:7", Some("a-2")));
        assert!(!asks.take_back("agent:7", Some("a-2")), "it is over");
        assert!(asks.take_back("agent:8", None));
        asks.look(2 * S);
        let mut ends = Vec::new();
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            let end: RobotOutcome = message.parse().unwrap();
            assert_eq!(
                (end.outcome, end.why.as_deref(), end.by.as_deref()),
                (Went::Cut, Some("withdrawn"), None)
            );
            ends.push(end.ask);
        }
        assert_eq!(ends, ["a-2", "a-3"]);
        assert_eq!(asks.for_a_while.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A drawn light goes to the ring as pixels alone, blended from one frame to the next. The same
    /// one asked again goes on; its last frame stays while its claim holds.
    #[test]
    fn a_drawn_light_is_played_as_pixels_and_a_renewal_goes_on() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-drawn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let frames = vec![vec![[0, 0, 0]], vec![[200, 0, 100]], vec![[200, 0, 0]]];
        let asked = LightRequest {
            claim: Claim {
                source: "pai-act".into(),
                priority: Priority::Skill,
                clock_id: "boot".into(),
                until_us: 6 * S,
            },
            light: Light::new(true, "pink", 3).unwrap(),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: Some(DrawnLight {
                step_ms: 1_000,
                frames,
            }),
            id: Some("d-1".into()),
            cause: None,
        };
        let mut again = asked.clone();
        again.claim.until_us = 9 * S;
        assert!(asks.requests.take(asked, S, false));
        let shown = |asks: &mut Asks, at_us: u64| {
            asks.look(at_us);
            let (show, _) = asks.said.clone().unwrap();
            let request = show.request.unwrap();
            assert_eq!(request.drawn, None);
            let pixels = request.pixels.unwrap();
            assert_eq!(pixels.len(), LightRequest::PIXELS);
            (pixels[31], asks.rest(at_us) <= DRAWS_EVERY)
        };
        assert_eq!(shown(&mut asks, S), ([0, 0, 0], true));
        assert_eq!(shown(&mut asks, S + S / 2), ([100, 0, 50], true));
        assert_eq!(shown(&mut asks, 2 * S), ([200, 0, 100], true));
        assert_eq!(shown(&mut asks, 5 * S).0, [200, 0, 0]);
        assert!(asks.requests.take(again, 5 * S, false));
        assert_eq!(
            shown(&mut asks, 5 * S + 1).0,
            [200, 0, 0],
            "it goes on, not again"
        );
        assert!(!asks.requests.plays(5 * S));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// While the lamp may have been told to stop, a drawn light stands at the picture it has come to,
    /// also when its act asks for another; then it goes on from there. Another asker's light over it
    /// shows meanwhile, no other hold stops it, and a gate gone silent lets it go.
    #[test]
    fn a_drawn_light_stands_still_while_the_lamp_may_be_told_to_stop_and_goes_on_from_there() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-still-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        asks.holds = bus
            .subscribe_from_naming(
                GateHold::TOPIC,
                "holds",
                GateHold::TYPE,
                GATE_AS_ROOT,
                Box::new(move |_| {
                    Some(Caller {
                        unit: Some("pai-gate.service".into()),
                        uid: 0,
                        pid: std::process::id(),
                    })
                }),
            )
            .unwrap();
        let mut gate = bus
            .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), "gate")
            .unwrap();
        let mut says = |why: Option<&str>, at_us: u64| {
            let hold = GateHold {
                scopes: why.map(|_| "move".to_owned()).into_iter().collect(),
                why: why.map(str::to_owned),
                word_us: None,
                told_to_wait: None,
            };
            gate.publish_json(at_us, &hold).unwrap();
        };
        let asked = |source: &str, to: u8| LightRequest {
            claim: Claim {
                source: source.into(),
                priority: Priority::Conversation,
                clock_id: "boot".into(),
                until_us: 20 * S,
            },
            light: Light::new(true, "pink", 3).unwrap(),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: Some(DrawnLight {
                step_ms: 10_000,
                frames: vec![vec![[0, 0, 0]], vec![[to, 0, 0]]],
            }),
            id: Some(format!("{source}-{to}")),
            cause: None,
        };
        let red = |asks: &mut Asks, at_us: u64| {
            asks.look(at_us);
            asks.said
                .clone()
                .unwrap()
                .0
                .request
                .unwrap()
                .pixels
                .unwrap()[0][0]
        };
        assert!(asks.requests.take(asked("pai-act", 100), S, false));
        assert_eq!(red(&mut asks, 2 * S), 10);
        // Another reason holds the lamp's own moves alone.
        says(Some("hearing"), 2 * S);
        assert_eq!(red(&mut asks, 3 * S), 20);
        says(Some(GateHold::MAYBE_STOP), 3 * S);
        assert_eq!(red(&mut asks, 3 * S), 20);
        assert_eq!(red(&mut asks, 5 * S), 20);
        assert!(asks.rest(5 * S) > DRAWS_EVERY, "nothing to draw meanwhile");
        // The words say it was none.
        says(None, 5 * S);
        assert_eq!(red(&mut asks, 5 * S), 20);
        assert_eq!(red(&mut asks, 6 * S), 30);
        // The act's next light waits for its turn, and begins at its beginning.
        says(Some(GateHold::MAYBE_STOP), 6 * S);
        assert_eq!(red(&mut asks, 6 * S), 30);
        assert!(asks.requests.take(asked("pai-act", 200), 7 * S, false));
        assert_eq!(red(&mut asks, 7 * S), 30);
        assert!(asks.requests.take(asked("skill:x", 0), 7 * S, false));
        assert_eq!(red(&mut asks, 7 * S), 0, "another's light over it");
        asks.requests.withdraw("skill:x-0");
        assert_eq!(red(&mut asks, 8 * S), 30);
        // The gate, silent for three seconds, lets go.
        assert_eq!(red(&mut asks, 9 * S), 0);
        assert_eq!(red(&mut asks, 10 * S), 20);
        // An act's plain colours too, and nobody else's.
        for (source, stays) in [("pai-act", true), ("skill:x", true), ("voice", false)] {
            let mut plain = asked(source, 0);
            let mut show = |asks: &mut Asks, colour: &str, at_us: u64| {
                plain.drawn = None;
                plain.light = Light::new(true, colour, 3).unwrap();
                plain.id = Some(format!("{source}-{colour}"));
                assert!(asks.requests.take(plain.clone(), at_us, false));
                asks.look(at_us);
                asks.requests.shown_taken(at_us).unwrap().0.light.colour
            };
            assert_eq!(show(&mut asks, "blue", 11 * S), "blue");
            says(Some(GateHold::MAYBE_STOP), 11 * S);
            asks.look(11 * S);
            let meanwhile = if stays { "blue" } else { "green" };
            assert_eq!(show(&mut asks, "green", 12 * S), meanwhile, "{source}");
            says(None, 12 * S);
            asks.look(12 * S);
            assert_eq!(show(&mut asks, "green", 12 * S), "green");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One the ring never shows is not held on to: it ends with its first claim, as not shown.
    #[test]
    fn a_light_for_a_while_never_shown_is_dropped() {
        let (_, ends) = a_while("unseen", Some(70), 0, Then::Nothing);
        let [end] = &ends[..] else { panic!("{ends:?}") };
        assert_eq!(
            (end.outcome, end.why.as_deref()),
            (Went::Dropped, Some("not_shown"))
        );
    }

    /// Blue for ten minutes, for a person; in its second minute the thinking wants it warm for 30 s, and a while later once
    /// more. The blue stays, to its own end, and each idea is told that it lay under it.
    #[test]
    fn a_light_somebody_asked_for_outlasts_the_lamps_own_ideas() {
        const S: u64 = 1_000_000;
        let root = std::path::PathBuf::from(format!("/tmp/pl-whose-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let mut reached = bus
            .publisher_declared(LightReached::TOPIC, &LightReached::declaration(), "ring")
            .unwrap();
        let mut told = bus.subscribe(ActProgress::TOPIC, "whose_test").unwrap();
        let lit = |id: &str, source: &str, colour: &str, seconds, priority, said_us| Lit {
            id: id.into(),
            source: source.into(),
            cause: None,
            light: Light::new(true, colour, 3).unwrap(),
            pattern: None,
            seconds: Some(seconds),
            priority,
            said_us,
            until: None,
        };
        let blue = (LightRequest::THEIRS, Priority::Conversation);
        let own = (LightRequest::OWN, Priority::Skill);
        for name in LightRequest::NAMES {
            assert_eq!(pai_msgs::LightOwner::of(name), pai_msgs::LightOwner::Lamp);
        }
        for at in 1..=700_u64 {
            match at {
                1 => asks.light_for(lit("blue", blue.0, "blue", 600, blue.1, Some(S)), S),
                61 | 300 => {
                    let id = format!("own-{at}");
                    asks.light_for(lit(&id, own.0, "warm", 30, own.1, None), at * S);
                }
                _ => {}
            }
            asks.look(at * S);
            let shows = asks.said.clone().unwrap().0.request;
            let source = shows.as_ref().map(|request| request.claim.source.as_str());
            // Its ten minutes count from when it is first seen, a look after it was asked.
            assert_eq!(source, (at <= 601).then_some(blue.0), "{at} s");
            if let Some(request) = shows {
                let (source, light) = (request.claim.source, request.light);
                let drawn = LightReached { source, light };
                reached.publish_json(at * S, &drawn).unwrap();
            }
        }
        let mut ends = Vec::new();
        while let Ok(Some(message)) = told.recv(Duration::ZERO) {
            let end = message.parse::<ActProgress>().ok().and_then(|p| p.end());
            ends.extend(end.map(|end| (end.ask, end.outcome, end.why, end.by)));
        }
        let under = |id: &str| {
            let (why, by) = (Some("outranked".into()), Some(blue.0.to_owned()));
            (id.to_owned(), Went::Dropped, why, by)
        };
        assert_eq!(
            ends,
            [
                under("own-61"),
                under("own-300"),
                ("blue".to_owned(), Went::Did, None, None)
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Blue for ten minutes, and in it other lights that somebody asks for, too: one that is over sooner is a moment, and the blue
    /// is there again after it, to its own end. One that lasts longer takes its place, and so does a new time for the blue.
    #[test]
    fn a_short_light_of_theirs_is_a_moment_in_a_longer_one() {
        const S: u64 = 1_000_000;
        // What is asked in it at 60 s and at 62 s, what shows then, and how the blue ends, when it's known to.
        let short = ("green", 5);
        for (n, (asked, shows, ends)) in [
            (
                vec![(60, short)],
                vec![(59, "blue"), (62, "green"), (67, "blue"), (600, "blue")],
                (Went::Did, None),
            ),
            // For minutes too: the blue's claim is renewed all the while that it lies under the green.
            (
                vec![(60, ("green", 300))],
                vec![(62, "green"), (359, "green"), (363, "blue"), (600, "blue")],
                (Went::Did, None),
            ),
            // A moment takes a moment's place, and never the blue's.
            (
                vec![(60, short), (62, ("red", 3))],
                vec![(61, "green"), (64, "red"), (67, "blue"), (600, "blue")],
                (Went::Did, None),
            ),
            (
                vec![(60, ("green", 900))],
                vec![(62, "green"), (700, "green")],
                (Went::Did, None),
            ),
            // "Only two minutes, then": it is the blue's own time.
            (
                vec![(60, ("blue", 120))],
                vec![(62, "blue"), (179, "blue"), (183, "")],
                (Went::Did, None),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let root =
                std::path::PathBuf::from(format!("/tmp/pl-moment-{n}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = Bus::new(&root).unwrap();
            let mut asks = Asks::on(&bus, "boot").unwrap();
            let mut reached = bus
                .publisher_declared(LightReached::TOPIC, &LightReached::declaration(), "ring")
                .unwrap();
            let mut told = bus.subscribe(ActProgress::TOPIC, "moment_test").unwrap();
            let lit = |id: String, (colour, seconds): (&str, u64), at: u64| Lit {
                id,
                source: LightRequest::THEIRS.into(),
                cause: None,
                light: Light::new(true, colour, 3).unwrap(),
                pattern: None,
                seconds: Some(seconds),
                priority: Priority::Conversation,
                said_us: Some(at * S),
                until: None,
            };
            asks.light_for(lit("first".into(), ("blue", 600), 1), S);
            for at in 1..=700_u64 {
                for (when, what) in &asked {
                    if *when == at {
                        asks.light_for(lit(format!("at-{at}"), *what, at), at * S);
                    }
                }
                asks.look(at * S);
                let shown = asks.said.clone().unwrap().0.request;
                let colour = shown
                    .as_ref()
                    .map_or("", |request| request.light.colour.as_str());
                if let Some((_, wanted)) = shows.iter().find(|(when, _)| *when == at) {
                    assert_eq!(colour, *wanted, "case {n} at {at} s");
                }
                if let Some(request) = shown {
                    let (source, light) = (request.claim.source, request.light);
                    reached
                        .publish_json(at * S, &LightReached { source, light })
                        .unwrap();
                }
            }
            let mut first = None;
            while let Ok(Some(message)) = told.recv(Duration::ZERO) {
                let end = message.parse::<ActProgress>().ok().and_then(|p| p.end());
                first = first.or(end.filter(|end| end.ask == "first"));
            }
            let first = first.unwrap();
            assert_eq!((first.outcome, first.why), ends, "case {n}");
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    /// What the lamp feels breathes in a light it chose by itself, whose colour stays as chosen and whose end is told as
    /// any light's. In one a person asked for, in one that is out or moves by itself, and with no feeling it doesn't.
    #[test]
    fn a_feeling_breathes_in_a_light_the_lamp_chose_by_itself() {
        const S: u64 = 1_000_000;
        let root = std::path::PathBuf::from(format!("/tmp/pl-felt-{}", std::process::id()));
        let light = |colour: &str, level| Light::new(true, colour, level).unwrap();
        let out = Light {
            on: false,
            ..light("warm", 1)
        };
        let breath = |low| LightPattern {
            kind: pai_msgs::PatternKind::Breathe,
            period_ms: 9_960,
            low,
        };
        let candle = LightPattern {
            kind: pai_msgs::PatternKind::Candle,
            period_ms: 1_500,
            low: 1,
        };
        // Who asked, for what, how it moves, whether a person said it, whether the feeling glows, and what is shown.
        for (source, asked, moves, said_us, glows, shown, felt) in [
            (SOURCE, light("warm", 1), None, None, true, 2, Some(1)),
            (SOURCE, light("pink", 2), None, None, true, 2, Some(1)),
            (SOURCE, light("warm", 4), None, None, true, 4, Some(3)),
            (SOURCE, light("warm", 1), None, Some(1), true, 1, None),
            ("agent:7", light("blue", 1), None, None, true, 1, None),
            (
                "skill:desk-tutor",
                light("white", 4),
                None,
                None,
                true,
                4,
                None,
            ),
            ("control:c_1", light("blue", 1), None, None, true, 1, None),
            (SOURCE, light("warm", 1), None, None, false, 1, None),
            (SOURCE, light("warm", 3), Some(candle), None, true, 3, None),
            (SOURCE, out, None, None, true, 1, None),
        ] {
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = Bus::new(&root).unwrap();
            let mut asks = Asks::on(&bus, "boot").unwrap();
            let mut reached = bus
                .publisher_declared(LightReached::TOPIC, &LightReached::declaration(), "ring")
                .unwrap();
            if glows {
                let claim = Claim {
                    source: LightRequest::FEELING.into(),
                    priority: Priority::Idle,
                    clock_id: "boot".into(),
                    until_us: 20 * S,
                };
                let glow = LightRequest {
                    claim,
                    light: light("blue", 2),
                    pattern: Some(breath(1)),
                    fade_ms: None,
                    pixels: None,
                    drawn: None,
                    id: None,
                    cause: None,
                };
                assert!(asks.requests.take(glow, S, false));
            }
            let lit = Lit {
                id: "t-1".into(),
                source: source.into(),
                cause: None,
                light: asked.clone(),
                pattern: moves,
                seconds: Some(10),
                priority: Priority::Skill,
                said_us,
                until: None,
            };
            asks.light_for(lit, S);
            asks.look(S);
            let said = asks.said.clone().unwrap().0;
            let request = said.request.clone().unwrap();
            assert_eq!(request.light.colour, asked.colour);
            assert_eq!(request.light.level, shown);
            assert_eq!(said.chosen, felt.map(|_| asked.clone()));
            assert_eq!(request.pattern, felt.map(breath).or(moves));
            request.check().unwrap();
            // The ring says that it showed the light as it was given it.
            let drawn = LightReached {
                source: source.into(),
                light: request.light.clone(),
            };
            reached.publish_json(S, &drawn).unwrap();
            asks.look(2 * S);
            assert_eq!(asks.requests.goes_on("t-1"), Some(true), "{asked:?}");
            // A call lifts the ring over the light as chosen, under which it breathes.
            let mut call = request.clone();
            (call.claim.source, call.id) = (LightRequest::CALLED.into(), Some("c-1".into()));
            call.claim.priority = Priority::Conversation;
            call.pattern = None;
            assert!(asks.requests.take(call, 2 * S, false));
            asks.look(2 * S);
            let lifted = asks.said.clone().unwrap().0;
            // A computer keeps the ring to itself.
            let level = lifted.request.unwrap().light.level;
            let lifts = u8::from(asked.on && !source.starts_with(SDK));
            assert_eq!(level, asked.level + lifts, "{source}");
            assert_eq!(lifted.chosen, None);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A request for a light there is not, or on another clock, is not
    /// counted as one taken.
    #[test]
    fn a_request_refused_is_counted_unreadable() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-counts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let mut skills = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        for (colour, clock_id) in [("red", "boot"), ("no colour", "boot"), ("red", "another")] {
            let request = LightRequest {
                claim: Claim {
                    source: "skill:glow".into(),
                    priority: Priority::Skill,
                    clock_id: clock_id.into(),
                    until_us: 5_000_000,
                },
                light: Light {
                    on: true,
                    colour: colour.into(),
                    level: 3,
                },
                pattern: None,
                fade_ms: None,
                pixels: None,
                drawn: None,
                id: None,
                cause: None,
            };
            skills.publish_json(1, &request).unwrap();
        }
        asks.look(1_000);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!((asks.counts.requests, asks.counts.unreadable), (1, 2));
    }

    /// A light that names a paired computer is taken only from pai-control's
    /// service and pai-act's, as the kernel names them: another part's is refused and told
    /// so, and leaves the computer's own light shown.
    #[test]
    fn a_light_is_not_taken_from_a_part_that_asks_pai_act() {
        let root = std::path::PathBuf::from(format!("/tmp/pl-sender-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let mut read = bus
            .subscribe_typed(LightRequest::TOPIC, "test", LightRequest::TYPE)
            .unwrap();
        let mut outcomes = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let mut sender = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "test")
            .unwrap();
        let asked = |source: &str, id: &str, colour: &str| LightRequest {
            claim: Claim {
                source: source.into(),
                priority: Priority::Skill,
                clock_id: "boot".into(),
                until_us: 5_000_000,
            },
            light: Light {
                on: true,
                colour: colour.into(),
                level: 3,
            },
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: Some(id.into()),
            cause: None,
        };
        for (request, unit) in [
            (asked("control:c_1", "c-1", "blue"), Some("pai-act.service")),
            (
                asked("control:c_9", "s-1", "red"),
                Some("pai-skills.service"),
            ),
            (
                asked("control:c_1", "s-2", "red"),
                Some("pai-control.service"),
            ),
            (asked("control:c_2", "h-1", "green"), None),
        ] {
            sender.publish_json(1, &request).unwrap();
            let message = read.recv(Duration::from_secs(1)).unwrap().unwrap();
            asks.asked_one(&message, unit, 1_000, None);
        }
        // Off Linux no sender is named, so the look's own reading would take
        // each as it names itself: these were read above, with theirs.
        while let Ok(Some(_)) = asks.asked.recv(Duration::ZERO) {}
        asks.look(1_000);
        let told: Vec<_> = std::iter::from_fn(|| outcomes.recv(Duration::ZERO).ok().flatten())
            .map(|message| message.parse::<RobotOutcome>().unwrap())
            .map(|outcome| (outcome.ask, outcome.outcome, outcome.why))
            .collect();
        let shown = asks
            .requests
            .shown(1_000)
            .map(|shown| shown.claim.source.clone());
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!((asks.counts.requests, asks.counts.not_theirs), (2, 2));
        let refused = |id: &str| {
            (
                id.to_owned(),
                pai_msgs::Went::Dropped,
                Some("refused".to_owned()),
            )
        };
        assert_eq!(told, [refused("s-1"), refused("s-2")]);
        // The computer's own blue stands; the one with no service named is
        // taken as it names itself, the newer of the two.
        assert_eq!(shown.as_deref(), Some("control:c_2"));
        assert!(
            asks.requests
                .light(1_000)
                .is_some_and(|light| light.colour == "green")
        );
    }
}
