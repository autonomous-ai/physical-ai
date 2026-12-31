//! Lights asked for that lapse (`light/request`, #940, `docs/skills.md`):
//! a skill's glow, or anything else that must not leave the person's own
//! light changed. Each asker (`claim.source`) has one request at a time,
//! its newest; the ring shows the highest [`standing`] that holds, the
//! newest claim of equal standing (a renewal keeps its claim's place, so two
//! skills renewing in turn never swap the light), and the person's lasting
//! light once none does. A standing is the claim's priority, but a paired
//! computer's light (the SDK, `control:<client>`) stands over everything the
//! lamp asks for itself below `safety` (the PM, 12:04 23 Dec on #12464).
//!
//! An asker gives its light back by asking again with a time already
//! passed (with the same id or none), or by not renewing it. An expired
//! request for another id cannot give this one back. A claim holds only on
//! the ring's own clock, and never for more than 30 s from now
//! ([`pai_msgs::Claim::holds_at`]), so a skill renews what it keeps.
//!
//! A call is a sign on the standing colour. It keeps its own id and
//! expiry, so the time and order of the colour never change with it.
//! A person's new light changes what the sign shows too.
//!
//! The person comes first. When they ask for their own light
//! (`light/command`), every ordinary request below a person's whose claim began
//! before then gives way, and stays given way while its asker renews it
//! without a gap; the asker's next claim, after that one has lapsed or been
//! given back, is heard again. A claim given way still has its asker's one
//! place among the [`MOST_SOURCES`], so whatever is held can always be
//! given way: there is no second list that could fill up. A request refused
//! for want of a place is not held, so its asker's next request is a new
//! claim, heard as begun when it comes (Twelve on #993).
//!
//! The loser is told (#940): a request held but not shown is said
//! outranked, naming what is over it, once for each thing over it and
//! again after each renewal while it stays hidden ([`Requests::outranked`]).
//!
//! An ask with an `id` ends once, however it goes ([`Requests::ends`]): the
//! contract's one end on `act/progress` for each (`docs/light.md`, "How an ask
//! ends"). Another `id` from an asker is a new ask, and a new claim.
use pai_msgs::{
    Claim, Light, LightOutranked, LightOwner, LightPattern, LightRequest, Priority, Went, is_id,
};
use std::collections::VecDeque;

/// At most this many askers are kept at once, given way or not; another is
/// passed over until one's claim lapses or is given back.
pub const MOST_SOURCES: usize = 16;

/// A paired computer's light: `pai-control` asks under this and the
/// computer's client id (`control:c_…`), and under `control:pairing` for the
/// cue a new pairing shows.
pub const SDK: &str = "control:";

/// The one service whose asks are taken as they are: `pai-act`, which checks who asks for a light.
pub const ACTS: &str = "pai-act.service";

/// The programs of people and of installed apps still ask here by the bridge, in their own names
/// and never as a paired computer ([`SDK`]), until the bridge asks `pai-act` too.
pub const PROGRAMS: &str = "pai-bridge.service";

/// How every service of the lamp's own is named: its parts
/// (`pai-skills.service`) and an installed app's (`pai-app@….service`).
pub const PART: &str = "pai-";

/// Whether `request` is taken from `unit`, the system service the kernel named as its sender
/// (`pai_bus::caller`): of the lamp's own, [`ACTS`] and [`PROGRAMS`]; every other asks `pai-act`.
/// With no service named (not Linux, a person's own shell, or a sender already gone when it is
/// read, whose cgroup can't be read any more), or a service that isn't the lamp's (a CI runner,
/// and the virtual lamp's programs under one), a request is taken as it names itself.
pub fn sent_by_its_own(request: &LightRequest, unit: Option<&str>) -> bool {
    match unit {
        Some(PROGRAMS) => {
            !request.claim.source.starts_with(SDK) && request.claim.source != LightRequest::CALLED
        }
        Some(unit) => unit == ACTS || !unit.starts_with(PART),
        None => true,
    }
}

/// The person's own preview from the app while they drag its colour
/// (`pai-cloud`'s `SOURCE`, at `conversation`): the person's, so over the
/// SDK's light as their own light is.
pub const PREVIEW: &str = "cloud";

/// Where a request stands among those held, lowest first: its priority, but
/// the SDK's light below `safety` stands over every light the lamp asks for
/// itself (the brain's turns, its speaking, its skills and its breath), as
/// the SDK keeps whatever it holds while someone talks and no rank below it
/// takes it (the PM, 12:04 23 Dec on #12464). The person's preview stands
/// over the SDK's; a `safety` light and the person's own stay over both.
pub fn standing(request: &LightRequest) -> u8 {
    let source = request.claim.source.as_str();
    match request.claim.priority {
        Priority::Person => 6,
        Priority::Safety => 5,
        Priority::Conversation if source == PREVIEW => 4,
        _ if source.starts_with(SDK) => 3,
        Priority::Conversation => 2,
        Priority::Skill => 1,
        Priority::Idle => 0,
    }
}

/// Whether no sign goes over `request`: a paired computer's light, the app's preview or a safety light.
fn has_the_ring_to_itself(request: &LightRequest) -> bool {
    let claim = &request.claim;
    claim.priority == Priority::Safety || claim.source.starts_with(SDK) || claim.source == PREVIEW
}

/// This many ended ids are remembered, so an asker that is late to stop
/// renewing one is never told of it twice.
const MOST_ENDED: usize = 64;

/// How an ask with an `id` ended, for its one end on `act/progress`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub id: String,
    pub cause: Option<String>,
    pub light: Light,
    pub went: Went,
    pub why: Option<String>,
    /// The `claim.source` of what cut it or was over it, or
    /// [`LightOutranked::PERSON`].
    pub by: Option<String>,
    /// Which ask of theirs, where whoever gave it back said so.
    pub by_ask: Option<String>,
    /// When it was first asked, on the ring's clock.
    pub asked_us: u64,
}

struct Held {
    request: LightRequest,
    /// The sign expression asked for. Used as given when light has no more
    /// recent view of the colour (e.g. a light kept across a restart).
    call: Option<Light>,
    /// When, on the ring's clock, it was last taken: a renewal moves it.
    taken_at_us: u64,
    /// The order it was taken in, so the newest of equal priority wins.
    order: u64,
    /// When its drawn light began: kept while the same one is renewed, so it goes on.
    drawn_us: u64,
    /// When, on the ring's clock, this claim began: kept while it is
    /// renewed without a gap.
    since_us: u64,
    /// Sent before the person's light that was read in the same look, so
    /// given way as if it had come first.
    before_person: bool,
    /// What it was last said outranked by, since it was taken: none while
    /// it is shown, or before it is first said hidden.
    told: Option<String>,
    /// When this ask was first taken: kept while its `id` is renewed.
    asked_us: u64,
    /// Whether the ring has said it showed a light of this ask: a run keeps
    /// one `id` through the lights it asks for in turn.
    reached: bool,
    /// Whether this ask's end has been told: only an ask with an `id` has
    /// one to tell.
    ended: bool,
}

/// Whether more may follow of a light by itself: pictures, or one of an act's or a skill's, which may
/// ask for the next as it goes.
fn plays_on(request: &LightRequest) -> bool {
    let source = request.claim.source.as_str();
    request.pixels.is_some()
        || ["pai-act", LightRequest::SAID].contains(&source)
        || source.starts_with("skill:")
}

/// The light that plays on the ring stands still ([`Requests::stand_still`]).
struct Still {
    since_us: u64,
    /// The light as it was drawn then, if it was one that plays ([`plays_on`]).
    picture: Option<LightRequest>,
}

pub struct Requests {
    clock_id: String,
    held: Vec<Held>,
    still: Option<Still>,
    /// When the person last asked for their own light, on the ring's clock.
    person_at_us: Option<u64>,
    taken: u64,
    /// Ends not yet told, and the ids that have ended, the newest last.
    ends: Vec<End>,
    /// Asks whose light the ring first showed, not yet told: the id, the cause, the light, and when
    /// it was asked.
    begun: Vec<(String, Option<String>, Light, u64)>,
    ended: VecDeque<String>,
}

impl Requests {
    /// Requests on the monotonic clock `clock_id` (the host's boot).
    pub fn new(clock_id: impl Into<String>) -> Self {
        Self {
            clock_id: clock_id.into(),
            held: Vec::new(),
            still: None,
            person_at_us: None,
            taken: 0,
            ends: Vec::new(),
            begun: Vec::new(),
            ended: VecDeque::new(),
        }
    }

    /// Whether `request` is a light there is, on this clock.
    pub fn knows(&self, request: &LightRequest) -> bool {
        request.check().is_ok() && request.claim.clock_id == self.clock_id
    }

    /// Take a request read at `now_us` on the ring's clock. With
    /// `before_person`, it was sent before the person's light read in the
    /// same look, so it gives way as it would have had it come first.
    /// Whether it is now held: a request that is not a light there is, from
    /// another clock, or past [`MOST_SOURCES`] is not, nor is one that
    /// gives the light back. A request held may still be given way. One
    /// with an `id` that is not held ends there ([`Requests::ends`]).
    pub fn take(&mut self, request: LightRequest, now_us: u64, before_person: bool) -> bool {
        let holds = request.claim.holds_at(&self.clock_id, now_us);
        let expired = request.claim.until_us <= now_us;
        if !self.knows(&request) || (!holds && !expired) {
            // A bad renewal leaves the ask it renews as it was.
            if !self
                .held
                .iter()
                .any(|held| held.request.id.is_some() && held.request.id == request.id)
            {
                self.refuse(&request, "refused", now_us);
            }
            return false;
        }
        let at = self
            .held
            .iter()
            .position(|held| held.request.claim.source == request.claim.source);
        if expired {
            // A release names the current ask or the source alone. A late
            // request for another id ends only that request.
            if let Some(at) =
                at.filter(|&at| request.id.is_none() || self.held[at].request.id == request.id)
            {
                let mut held = self.held.swap_remove(at);
                match request.gone {
                    // One that was over already is told by that.
                    Some(gone) if held.request.claim.holds_at(&self.clock_id, now_us) => {
                        self.cut_short(&mut held, &gone.why, gone.by, gone.by_ask);
                    }
                    _ => self.over(&mut held),
                }
            } else {
                self.refuse(&request, "expired", now_us);
            }
            return false;
        }
        let before = at.map(|at| self.held.swap_remove(at));
        let (same_ask, before) = match before {
            Some(mut held) if held.request.id != request.id => {
                self.replaced(&mut held, now_us);
                (None, None)
            }
            Some(held) => {
                let clock_id = &self.clock_id;
                let renewed = held.request.claim.holds_at(clock_id, now_us);
                let drawn_us = if held.request.drawn == request.drawn {
                    held.drawn_us
                } else {
                    now_us
                };
                let ask = (held.asked_us, held.reached, held.ended, drawn_us);
                (Some(ask), renewed.then_some(held))
            }
            None => (None, None),
        };
        let clock_id = &self.clock_id;
        let holding = self
            .held
            .iter()
            .filter(|held| held.request.claim.holds_at(clock_id, now_us))
            .count();
        if holding >= MOST_SOURCES {
            self.refuse(&request, "full", now_us);
            return false;
        }
        // Renewed before its claim lapsed: the same claim, from when it
        // began, in its place among equals (the reviewer on #993: two skills
        // renewing in turn swapped the ring's colour at each renewal).
        let (since_us, was_before, order) = before.map_or((now_us, before_person, None), |held| {
            (held.since_us, held.before_person, Some(held.order))
        });
        let order = order.unwrap_or_else(|| {
            self.taken += 1;
            self.taken
        });
        let (asked_us, reached, ended, drawn_us) = same_ask.unwrap_or_else(|| {
            let id = request.id.as_ref();
            let ended = id.is_some_and(|id| self.ended.contains(id));
            (now_us, false, ended, now_us)
        });
        let call = (request.claim.source == LightRequest::CALLED
            && request.claim.priority == Priority::Conversation
            && request.pixels.is_none()
            && request.drawn.is_none()
            && request
                .pattern
                .is_none_or(|p| p.kind == pai_msgs::PatternKind::Circle))
        .then(|| request.light.clone());
        self.held.push(Held {
            call,
            request,
            taken_at_us: now_us,
            drawn_us,
            order,
            since_us,
            before_person: was_before,
            told: None,
            asked_us,
            reached,
            ended,
        });
        true
    }

    /// Whether the ask `id` was neither taken nor ended before.
    pub fn is_new(&self, id: &str) -> bool {
        let held = |held: &Held| held.request.id.as_deref() == Some(id);
        !self.held.iter().any(held) && !self.ended.iter().any(|ended| ended == id)
    }

    /// The ask `id`, while it goes on: whether the ring has shown it yet. None once it has ended,
    /// or was never taken.
    pub fn goes_on(&self, id: &str) -> Option<bool> {
        self.held
            .iter()
            .find(|held| held.request.id.as_deref() == Some(id) && !held.ended)
            .map(|held| held.reached)
    }

    /// The ring said it showed `light` for `source` (`light/reached`).
    pub fn reached(&mut self, source: &str, light: &Light) {
        for held in &mut self.held {
            let shows = held.request.claim.source == source && held.request.light == *light;
            if shows
                && !held.reached
                && !held.ended
                && let Some(id) = &held.request.id
            {
                let cause = held.request.cause.clone();
                self.begun
                    .push((id.clone(), cause, light.clone(), held.asked_us));
            }
            held.reached |= shows;
        }
    }

    /// Whose light the ring showed as it showed `light` for `source`: under the sign that the lamp thinks, the light whose
    /// colour that sign has is seen too. Not one that is off, fainter than the sign, or drawn pixel by pixel.
    pub fn seen_under(&self, source: &str, light: &Light, now_us: u64) -> Option<&str> {
        let (Some(base), Some(sign)) = self.layers(now_us) else {
            return None;
        };
        let (base, sign) = (&self.held[base].request, &self.held[sign].request);
        let plain = base.pixels.is_none() && base.drawn.is_none();
        let seen = sign.claim.source == source && sign.light == *light && base.light == *light;
        (plain && seen).then_some(base.claim.source.as_str())
    }

    /// The asks whose light the ring first showed since last asked.
    pub fn begun(&mut self) -> Vec<(String, Option<String>, Light, u64)> {
        std::mem::take(&mut self.begun)
    }

    /// `tell`s the end of each ask with an `id` that is over at `now_us`,
    /// once: one whose light was given back, lapsed or was replaced, one the
    /// person's own light came over, for that claim never shows again, and
    /// one never taken. A light only outranked by another request is not
    /// over: it shows again once that one lapses. Claims that have lapsed
    /// are let go of, so this belongs before [`Requests::outranked`] in
    /// each look.
    pub fn ends(&mut self, now_us: u64, tell: impl FnMut(End)) {
        for mut held in std::mem::take(&mut self.held) {
            let until_us = held.request.claim.until_us;
            let holds = held.request.claim.holds_at(&self.clock_id, now_us);
            let person_first = self.person_at_us.is_none_or(|at| at < until_us);
            if self.given_way(&held) && person_first && !held.ended {
                let by = Some(LightOutranked::PERSON.to_owned());
                self.end(&mut held, by);
            } else if !holds {
                self.over(&mut held);
            }
            if holds {
                self.held.push(held);
            }
        }
        self.ends.drain(..).for_each(tell);
    }

    /// `tell`s the end of each ask still held, as the program stops.
    pub fn stopped(&mut self, now_us: u64, mut tell: impl FnMut(End)) {
        self.ends(now_us, &mut tell);
        for mut held in std::mem::take(&mut self.held) {
            self.cut_short(&mut held, "stopped", None, None);
        }
        self.ends.drain(..).for_each(tell);
    }

    /// A person stops the ask `id`: its light goes, and its end is told with the next.
    pub fn stop(&mut self, id: &str) {
        let is = |held: &Held| held.request.id.as_deref() == Some(id);
        if let Some(at) = self.held.iter().position(is) {
            let mut held = self.held.swap_remove(at);
            self.cut_short(
                &mut held,
                "stop",
                Some(LightOutranked::PERSON.to_owned()),
                None,
            );
        }
    }

    /// Its asker takes the ask `id` back: its light goes, and its end is told with the next.
    pub fn withdraw(&mut self, id: &str) {
        let is = |held: &Held| held.request.id.as_deref() == Some(id);
        if let Some(at) = self.held.iter().position(is) {
            let mut held = self.held.swap_remove(at);
            self.cut_short(&mut held, "withdrawn", None, None);
        }
    }

    /// It went before its time: `why`, by whom and by which ask of theirs.
    fn cut_short(
        &mut self,
        held: &mut Held,
        why: &str,
        by: Option<String>,
        by_ask: Option<String>,
    ) {
        let went = if held.reached {
            Went::Cut
        } else {
            Went::Dropped
        };
        self.say_of(held, went, Some(why), by, by_ask);
    }

    /// An ask whose light lapsed or was given back.
    fn over(&mut self, held: &mut Held) {
        let by = held.told.clone();
        self.end(held, by);
    }

    /// An ask that ended with `by` over it, or with its own light the one
    /// to show.
    fn end(&mut self, held: &mut Held, by: Option<String>) {
        let (went, why) = match (held.reached, &by) {
            (true, None) => (Went::Did, None),
            (true, Some(_)) => (Went::Cut, Some("outranked")),
            (false, Some(_)) => (Went::Dropped, Some("outranked")),
            // Something of the ring's own was drawn all the while: a turn's
            // face, the mute light, the slide's light; or it draws nothing.
            (false, None) => (Went::Dropped, Some("not_shown")),
        };
        self.say(held, went, why, by);
    }

    /// Its asker asked for another light in its place, unless it had lapsed
    /// by then. A light the ring showed was done, as one given back is:
    /// nobody cut it, its asker went on to its next. The stream asks one
    /// about every second, and reads how each went.
    fn replaced(&mut self, held: &mut Held, now_us: u64) {
        let shown = held.reached && held.told.is_none() && !self.given_way(held);
        if !shown && held.request.claim.holds_at(&self.clock_id, now_us) {
            let by = Some(held.request.claim.source.clone());
            self.say(held, Went::Cut, Some("replaced"), by);
        } else {
            self.over(held);
        }
    }

    /// A request whose sender may not name its source
    /// ([`sent_by_its_own`]): never taken, and one with an `id` is told
    /// `dropped`, why `refused`. What its source holds stays as it was.
    pub fn refuse_sender(&mut self, request: &LightRequest, now_us: u64) {
        self.refuse(request, "refused", now_us);
    }

    /// An ask that was never taken.
    pub fn refuse(&mut self, request: &LightRequest, why: &'static str, now_us: u64) {
        // What it carries was not checked, or did not pass.
        let id_of = |id: &Option<String>| id.clone().filter(|id| is_id(id));
        let Some(id) = id_of(&request.id) else {
            return;
        };
        self.push(End {
            id,
            cause: id_of(&request.cause),
            light: request.light.clone(),
            went: Went::Dropped,
            why: Some(why.to_owned()),
            by: None,
            by_ask: None,
            asked_us: now_us,
        });
    }

    fn say(&mut self, held: &mut Held, went: Went, why: Option<&str>, by: Option<String>) {
        self.say_of(held, went, why, by, None);
    }

    fn say_of(
        &mut self,
        held: &mut Held,
        went: Went,
        why: Option<&str>,
        by: Option<String>,
        by_ask: Option<String>,
    ) {
        let Some(id) = held.request.id.clone() else {
            return;
        };
        if std::mem::replace(&mut held.ended, true) {
            // Told already. Remembered again, for an asker that renews it
            // after its claim lapses.
            self.remember(id);
            return;
        }
        self.push(End {
            id,
            cause: held.request.cause.clone(),
            light: held.request.light.clone(),
            went,
            why: why.map(str::to_owned),
            by,
            by_ask,
            asked_us: held.asked_us,
        });
    }

    fn push(&mut self, end: End) {
        if !self.ended.contains(&end.id) {
            self.remember(end.id.clone());
            self.ends.push(end);
        }
    }

    fn remember(&mut self, id: String) {
        self.ended.retain(|ended| *ended != id);
        self.ended.push_back(id);
        if self.ended.len() > MOST_ENDED {
            self.ended.pop_front();
        }
    }

    /// The person asked for their own light at `now_us`: every request
    /// below a person's whose claim began before gives way.
    pub fn person_asked(&mut self, now_us: u64) {
        self.person_at_us = Some(now_us);
    }

    /// Whose foot goes with a voice that the lamp hears, while it isn't known whom the line is for: any light's but one
    /// that has the ring to itself, and not under the sign that it listens or thinks ([`Self::layers`]).
    pub fn hears(&self, now_us: u64) -> Option<&Claim> {
        let (base, sign) = self.layers(now_us);
        let alone = base.is_some_and(|at| has_the_ring_to_itself(&self.held[at].request));
        let its = |claim: &&Claim| {
            claim.source == LightRequest::HEARS && claim.holds_at(&self.clock_id, now_us)
        };
        let mut claims = self.held.iter().map(|held| &held.request.claim);
        claims.find(its).filter(|_| sign.is_none() && !alone)
    }

    fn given_way(&self, held: &Held) -> bool {
        held.call.is_none()
            && held.request.claim.priority < Priority::Person
            && (held.before_person || self.person_at_us.is_some_and(|at| held.since_us < at))
    }

    /// The light and, while it answers, the sign on it. A paired computer,
    /// app preview or safety claim still has the ring to itself.
    fn layers(&self, now_us: u64) -> (Option<usize>, Option<usize>) {
        let active =
            |h: &Held| h.call.is_some() && h.request.claim.holds_at(&self.clock_id, now_us);
        let call = self.held.iter().position(active);
        let Some(sign) = call else {
            return (self.shown_of(now_us, |_| true), None);
        };
        let base = self.shown_of(now_us, |r| !LightOwner::is_a_sign(&r.claim.source));
        if base.is_some_and(|i| has_the_ring_to_itself(&self.held[i].request)) {
            return (base, None);
        }
        (base, Some(sign))
    }

    fn shown_at(&self, now_us: u64) -> Option<usize> {
        let (base, sign) = self.layers(now_us);
        sign.or(base)
    }

    /// Keep the light itself untouched. Settle only the sign's colour here,
    /// so a new command or a mark during the line can change it, and the
    /// confirmation from the ring matches the light it was actually given.
    pub(crate) fn answer_over(&mut self, now_us: u64, person: Option<&Light>) {
        let (base, Some(sign)) = self.layers(now_us) else {
            return;
        };
        let standing = base.map(|i| &self.held[i].request.light).or(person);
        let held = &self.held[sign];
        let answer = standing.map(|light| light.answering_call(held.request.pattern.is_some()));
        if let Some(light) = answer.or_else(|| held.call.clone()) {
            self.held[sign].request.light = light;
        }
    }

    /// The same, of those that are `one`. That it hears somebody is no light, but how the one that stands moves.
    fn shown_of(&self, now_us: u64, one: impl Fn(&LightRequest) -> bool) -> Option<usize> {
        self.held
            .iter()
            .enumerate()
            .filter(|(_, held)| {
                held.request.claim.holds_at(&self.clock_id, now_us)
                    && !self.given_way(held)
                    && held.request.claim.source != LightRequest::HEARS
                    && one(&held.request)
            })
            .max_by_key(|(_, held)| (standing(&held.request), held.order))
            .map(|(at, _)| at)
    }

    /// The request shown at `now_us`, if one holds and has not given way.
    pub fn shown(&self, now_us: u64) -> Option<&LightRequest> {
        self.shown_at(now_us).map(|at| &self.held[at].request)
    }

    /// The light shown at `now_us` over the person's own, under the lamp's signs that it hears, thinks or notices
    /// someone: a sign goes by itself, and nobody means it by the lamp's light ([`LightOwner::is_a_sign`]).
    pub fn over_theirs(&self, now_us: u64) -> Option<&LightRequest> {
        let light = |request: &LightRequest| !LightOwner::is_a_sign(&request.claim.source);
        let at = self.shown_of(now_us, light)?;
        Some(&self.held[at].request)
    }

    /// While `still`, the light an act or a program plays on the ring stands as it is, whatever that
    /// asker asks next, and each drawn one goes on from there after. The gate says so
    /// while the lamp may have been told to stop. A light of another asker's over it shows as ever.
    pub fn stand_still(&mut self, still: bool, now_us: u64) {
        match (still, &self.still) {
            (true, None) => {
                let shown = self.shown_taken(now_us).map(|(request, _)| request);
                self.still = Some(Still {
                    since_us: now_us,
                    picture: shown.filter(plays_on),
                });
            }
            (false, Some(Still { since_us, .. })) => {
                for held in &mut self.held {
                    held.drawn_us += now_us.saturating_sub(held.drawn_us.max(*since_us));
                }
                self.still = None;
            }
            _ => {}
        }
    }

    /// [`Requests::shown`] as the ring is to draw it now, with when its asker last asked for it: a
    /// drawn light as the pixels it has come to.
    pub fn shown_taken(&self, now_us: u64) -> Option<(LightRequest, u64)> {
        let held = &self.held[self.shown_at(now_us)?];
        let asked = &held.request;
        let picture = self.still.as_ref().and_then(|still| still.picture.as_ref());
        if let Some(picture) = picture.filter(|one| one.claim.source == asked.claim.source) {
            let request = LightRequest {
                claim: asked.claim.clone(),
                id: asked.id.clone(),
                cause: asked.cause.clone(),
                ..picture.clone()
            };
            return Some((request, held.taken_at_us));
        }
        let playing = asked.drawn.as_ref();
        let played = playing.map(|drawn| drawn.at(now_us.saturating_sub(held.drawn_us) / 1_000));
        let request = LightRequest {
            claim: asked.claim.clone(),
            light: asked.light.clone(),
            pattern: asked.pattern,
            fade_ms: asked.fade_ms,
            pixels: played.or_else(|| asked.pixels.clone()),
            drawn: None,
            id: asked.id.clone(),
            cause: asked.cause.clone(),
            gone: None,
        };
        Some((request, held.taken_at_us))
    }

    /// Whether the light shown at `now_us` is a drawn one that has not come to its last frame.
    pub fn plays(&self, now_us: u64) -> bool {
        self.still.is_none()
            && self.shown_at(now_us).is_some_and(|at| {
                let held = &self.held[at];
                let since_ms = now_us.saturating_sub(held.drawn_us) / 1_000;
                let drawn = held.request.drawn.as_ref();
                drawn.is_some_and(|drawn| since_ms <= drawn.lasts_ms())
            })
    }

    /// Whether what is drawn of the ask `id` has come to its last frame, shown or not. While the light stands still
    /// ([`Requests::stand_still`]) nothing does.
    pub fn played_out(&self, id: &str, now_us: u64) -> bool {
        let its = |held: &&Held| held.request.id.as_deref() == Some(id);
        self.still.is_none()
            && self.held.iter().find(its).is_some_and(|held| {
                let since_ms = now_us.saturating_sub(held.drawn_us) / 1_000;
                let drawn = held.request.drawn.as_ref();
                drawn.is_some_and(|drawn| since_ms >= drawn.lasts_ms())
            })
    }

    /// When the next claim that holds at `now_us` lapses, if one holds.
    pub fn next_lapse(&self, now_us: u64) -> Option<u64> {
        self.held
            .iter()
            .filter(|held| held.request.claim.holds_at(&self.clock_id, now_us))
            .map(|held| held.request.claim.until_us)
            .min()
    }

    /// Tells `tell(source, by)` of each request that holds at `now_us` but
    /// is not shown: `by` is the source of the request shown over it, or
    /// [`LightOutranked::PERSON`] for the person's own light. Each is told
    /// once for what is over it, again when that changes, and again after
    /// each renewal while it stays hidden; the one shown is told nothing.
    pub fn outranked(&mut self, now_us: u64, mut tell: impl FnMut(&str, &str)) {
        let (shown, sign) = self.layers(now_us);
        for at in 0..self.held.len() {
            let held = &self.held[at];
            let by = if Some(at) == shown
                || Some(at) == sign
                || held.request.claim.source == LightRequest::HEARS
                || !held.request.claim.holds_at(&self.clock_id, now_us)
            {
                None
            } else if self.given_way(held) {
                Some(LightOutranked::PERSON)
            } else {
                // One holds that has not given way, so one is shown.
                shown
                    .or(sign)
                    .map(|shown| self.held[shown].request.claim.source.as_str())
            };
            if held.told.as_deref() == by {
                continue;
            }
            let by = by.map(str::to_owned);
            if let Some(by) = &by {
                tell(&held.request.claim.source, by);
            }
            self.held[at].told = by;
        }
    }

    /// The breath of what the lamp feels, while it holds: none over a light a person works by, where a feeling
    /// lifts the light once and doesn't breathe.
    pub fn feels(&self, now_us: u64) -> Option<(Light, LightPattern)> {
        let its = |held: &&Held| {
            let claim = &held.request.claim;
            claim.source == LightRequest::FEELING && claim.holds_at(&self.clock_id, now_us)
        };
        let held = self
            .held
            .iter()
            .find(its)
            .filter(|held| !self.given_way(held))?;
        Some((held.request.light.clone(), held.request.pattern?))
    }

    /// The light shown at `now_us`, if a request holds.
    pub fn light(&self, now_us: u64) -> Option<&Light> {
        self.shown(now_us).map(|request| &request.light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOT: &str = "boot-one";
    const S: u64 = 1_000_000;

    fn request(source: &str, priority: Priority, until_us: u64, colour: &str) -> LightRequest {
        LightRequest {
            claim: Claim {
                source: source.into(),
                priority,
                clock_id: BOOT.into(),
                until_us,
            },
            light: Light::new(true, colour, 3).unwrap(),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: None,
            cause: None,
            gone: None,
        }
    }

    fn colour(requests: &Requests, now_us: u64) -> Option<&str> {
        requests.light(now_us).map(|light| light.colour.as_str())
    }

    /// A paired computer's own pixels (pai-control's `light` with `rgb` or
    /// `pixels`) come at a skill's priority like its named light, so the
    /// person's own light wins over them as over any request: asked after
    /// the pixels began, it is shown, and the pixels stay given way while
    /// the computer keeps renewing them.
    #[test]
    fn the_persons_own_light_wins_over_a_computers_pixels() {
        let mut requests = Requests::new(BOOT);
        let mut pixels = request("control:c_1", Priority::Skill, 20 * S, "red");
        pixels.pixels = Some(vec![[255, 0, 0]; LightRequest::PIXELS]);
        assert!(requests.take(pixels.clone(), 0, false));
        assert_eq!(
            requests
                .shown(S)
                .and_then(|shown| shown.pixels.as_ref())
                .map(Vec::len),
            Some(32)
        );
        requests.person_asked(2 * S);
        assert!(
            requests.shown(3 * S).is_none(),
            "the person's light, not the pixels"
        );
        // Renewed without a gap: still given way.
        pixels.claim.until_us = 25 * S;
        assert!(requests.take(pixels, 4 * S, false));
        assert!(requests.shown(5 * S).is_none());
    }

    /// The ring reads its clock, then what has arrived: a request for the
    /// whole 30 s sent between the two is still taken, over the asker's
    /// earlier light (it was refused, and took that light with it).
    #[test]
    fn a_request_for_the_whole_time_sent_after_the_clock_was_read_is_taken() {
        let mut requests = Requests::new(BOOT);
        assert!(requests.take(
            request("control:c_1", Priority::Skill, 10 * S, "warm"),
            0,
            false
        ));
        let sent_us = S + 2_000;
        let whole = request(
            "control:c_1",
            Priority::Skill,
            sent_us + Claim::MOST_US,
            "orange",
        );
        assert!(requests.take(whole, S, false));
        assert_eq!(colour(&requests, S), Some("orange"));
    }

    #[test]
    fn the_highest_priority_that_holds_is_shown_the_newest_of_equal_and_none_once_lapsed() {
        let mut requests = Requests::new(BOOT);
        assert_eq!(colour(&requests, 0), None);
        assert!(requests.take(
            request("skill:a", Priority::Skill, 10 * S, "blue"),
            0,
            false
        ));
        assert!(requests.take(request("idle", Priority::Idle, 20 * S, "red"), 0, false));
        assert_eq!(colour(&requests, S), Some("blue"));
        assert!(requests.take(
            request("skill:b", Priority::Skill, 5 * S, "green"),
            S,
            false
        ));
        assert_eq!(colour(&requests, 2 * S), Some("green"), "the newest skill");
        assert_eq!(colour(&requests, 5 * S), Some("blue"), "b has lapsed");
        assert_eq!(colour(&requests, 10 * S), Some("red"), "a has lapsed");
        assert_eq!(colour(&requests, 20 * S), None, "the person's light again");
    }

    /// An app's light stays as it asked through every change of what the lamp
    /// feels (blue's c7998511901 on #12464): the feeling asks at `idle`
    /// (`pai-expression`'s `glow.rs`), and shows once the app's has lapsed.
    #[test]
    fn an_apps_light_stays_as_asked_while_the_lamps_feeling_changes() {
        for app in ["skill:a", "control:c_1"] {
            let mut requests = Requests::new(BOOT);
            assert!(requests.take(request(app, Priority::Skill, 10 * S, "blue"), 0, false));
            for (at, felt) in [(1, "yellow"), (3, "pink"), (5, "orange")] {
                let feeling = request("expression", Priority::Idle, 12 * S, felt);
                assert!(requests.take(feeling, at * S, false));
                assert_eq!(colour(&requests, at * S + 1), Some("blue"), "{app}");
            }
            assert_eq!(colour(&requests, 10 * S), Some("orange"), "{app}");
        }
    }

    /// The PM, 12:04 23 Dec on #12464: the SDK keeps whatever it holds, and
    /// no rank below it takes it. A paired computer's light stays over the
    /// lamp's own, a newer skill's and the brain's turns at `conversation`
    /// alike, and the brain's is told what is over it; the person's preview,
    /// a `safety` light and the person's own light still come over it.
    #[test]
    fn a_paired_computers_light_stays_over_the_lamps_own_but_not_the_persons() {
        let mut requests = Requests::new(BOOT);
        let sdk = request("control:c_1", Priority::Skill, 30 * S, "red");
        assert!(requests.take(sdk, 0, false));
        assert!(requests.take(
            request("skill:glow", Priority::Skill, 30 * S, "blue"),
            S,
            false
        ));
        assert!(requests.take(
            request("act", Priority::Conversation, 30 * S, "green"),
            S,
            false
        ));
        assert!(requests.take(
            request("expression", Priority::Idle, 30 * S, "warm"),
            S,
            false
        ));
        assert_eq!(
            colour(&requests, 2 * S),
            Some("red"),
            "the SDK's, over all three"
        );
        let mut said = Vec::new();
        requests.outranked(2 * S, |source, by| said.push(format!("{source} by {by}")));
        said.sort();
        assert_eq!(
            said,
            [
                "act by control:c_1",
                "expression by control:c_1",
                "skill:glow by control:c_1"
            ]
        );
        // The person dragging a colour in the app: theirs, while it holds.
        let preview = request(PREVIEW, Priority::Conversation, 6 * S, "pink");
        assert!(requests.take(preview, 3 * S, false));
        assert_eq!(
            colour(&requests, 4 * S),
            Some("pink"),
            "the person's preview"
        );
        assert_eq!(
            colour(&requests, 6 * S),
            Some("red"),
            "the preview has lapsed"
        );
        assert!(requests.take(
            request("safe", Priority::Safety, 9 * S, "orange"),
            7 * S,
            false
        ));
        assert_eq!(colour(&requests, 8 * S), Some("orange"), "a safety light");
        assert_eq!(colour(&requests, 9 * S), Some("red"));
        // The pairing cue is the SDK's too: the newest of the two shows.
        let cue = request("control:pairing", Priority::Skill, 12 * S, "white");
        assert!(requests.take(cue, 10 * S, false));
        assert_eq!(colour(&requests, 11 * S), Some("white"));
        assert_eq!(colour(&requests, 12 * S), Some("red"));
        // The person's own light: everything below it gives way.
        requests.person_asked(13 * S);
        assert_eq!(colour(&requests, 14 * S), None, "the person's light");
    }

    /// While the lamp may have been told to stop, what plays on may ask for its next light and doesn't get it yet: an act's,
    /// a skill's, and one marked in the lamp's words.
    #[test]
    fn a_light_marked_in_the_words_stands_still_as_an_acts_does() {
        let drawn = |requests: &Requests, now_us| {
            let (request, _) = requests.shown_taken(now_us).unwrap();
            request.light.colour
        };
        for source in ["pai-act", LightRequest::SAID, "skill:tea"] {
            let mut requests = Requests::new(BOOT);
            requests.take(
                request(source, Priority::Conversation, 20 * S, "pink"),
                S,
                false,
            );
            requests.stand_still(true, 2 * S);
            requests.take(
                request(source, Priority::Conversation, 20 * S, "blue"),
                3 * S,
                false,
            );
            assert_eq!(drawn(&requests, 4 * S), "pink", "{source}");
            requests.stand_still(false, 5 * S);
            assert_eq!(drawn(&requests, 6 * S), "blue", "{source}");
        }
    }

    #[test]
    fn the_lamps_own_ask_for_a_light_by_pai_act() {
        let from =
            |source: &str, unit| sent_by_its_own(&request(source, Priority::Skill, S, "red"), unit);
        for source in ["control:c_1", "control:pairing", "skill:glow", "act"] {
            assert!(from(source, Some(ACTS)), "{source}");
        }
        // A person's program names itself, and no paired computer.
        assert!(from("my-program", Some(PROGRAMS)));
        assert!(!from("control:c_1", Some(PROGRAMS)));
        assert!(!from(LightRequest::CALLED, Some(PROGRAMS)));
        assert!(from(LightRequest::CALLED, Some(ACTS)));
        assert!(!pai_msgs::ActAskReply::may_name(
            Some(PROGRAMS),
            Some(LightRequest::CALLED)
        ));
        for unit in [
            "pai-control.service",
            "pai-skills.service",
            "pai-expression.service",
            "pai-cloud.service",
            "pai-app@glow.service",
            "pai-app-net@glow.service",
        ] {
            assert!(!from("control:c_1", Some(unit)), "{unit}");
            assert!(!from("skill:glow", Some(unit)), "{unit}");
        }
        // With no service named, or one that isn't the lamp's (the CI
        // runner the virtual lamp and these tests run under), as the source
        // says, as before.
        assert!(from("control:c_1", None));
        assert!(from(
            "control:c_1",
            Some("actions.runner.org-lamp.arm64-1.service")
        ));
        assert!(from("control:c_1", Some("ssh.service")));
    }

    #[test]
    fn where_each_request_stands() {
        let stand = |source: &str, priority| standing(&request(source, priority, S, "red"));
        assert_eq!(stand("expression", Priority::Idle), 0);
        assert_eq!(stand("skill:glow", Priority::Skill), 1);
        assert_eq!(stand("act", Priority::Conversation), 2);
        assert_eq!(stand("control:c_1", Priority::Idle), 3);
        assert_eq!(stand("control:c_1", Priority::Skill), 3);
        assert_eq!(stand("control:c_1", Priority::Conversation), 3);
        assert_eq!(stand(PREVIEW, Priority::Conversation), 4);
        assert_eq!(
            stand(PREVIEW, Priority::Skill),
            1,
            "only a preview at conversation"
        );
        assert_eq!(stand("control:c_1", Priority::Safety), 5);
        assert_eq!(stand("skill:glow", Priority::Safety), 5);
        assert_eq!(stand("control:c_1", Priority::Person), 6);
        // Only `control:` names the SDK: another part's name like it doesn't.
        assert_eq!(stand("controller", Priority::Skill), 1);
        assert_eq!(stand("skill:control:c_1", Priority::Skill), 1);
    }

    /// The reviewer on #993: two skills at one priority, each renewing in
    /// turn, keep the light of the newest claim; renewals never swap it.
    #[test]
    fn renewals_keep_the_newest_claim_and_never_swap_the_light() {
        let mut requests = Requests::new(BOOT);
        // Each renews every 10 s, 5 s apart, each claim 12 s long: always
        // before its last one runs out.
        let a = |at: u64| request("skill:a", Priority::Skill, at + 12 * S, "blue");
        let b = |at: u64| request("skill:b", Priority::Skill, at + 12 * S, "green");
        requests.take(a(0), 0, false);
        requests.take(b(5 * S), 5 * S, false);
        assert_eq!(
            colour(&requests, 5 * S),
            Some("green"),
            "b is the newer claim"
        );
        for step in 1..=5 {
            let at = step * 10 * S;
            assert!(requests.take(a(at), at, false));
            assert_eq!(
                colour(&requests, at),
                Some("green"),
                "after a's renewal at {at}"
            );
            assert!(requests.take(b(at + 5 * S), at + 5 * S, false));
            assert_eq!(colour(&requests, at + 5 * S), Some("green"));
        }
        // b gives its light back: a's, still held, is shown.
        requests.take(
            request("skill:b", Priority::Skill, 0, "green"),
            56 * S,
            false,
        );
        assert_eq!(colour(&requests, 56 * S), Some("blue"));
    }

    #[test]
    fn an_asker_has_one_request_and_gives_its_light_back_by_a_time_passed() {
        let mut requests = Requests::new(BOOT);
        requests.take(
            request("skill:a", Priority::Skill, 10 * S, "blue"),
            0,
            false,
        );
        requests.take(
            request("skill:a", Priority::Skill, 10 * S, "pink"),
            S,
            false,
        );
        assert_eq!(colour(&requests, 2 * S), Some("pink"));
        assert!(!requests.take(
            request("skill:a", Priority::Skill, 2 * S, "pink"),
            2 * S,
            false
        ));
        assert_eq!(colour(&requests, 2 * S), None);
    }

    #[test]
    fn another_clock_too_far_ahead_or_too_many_askers_are_passed_over() {
        let mut requests = Requests::new(BOOT);
        let mut other = request("skill:a", Priority::Skill, 10 * S, "blue");
        other.claim.clock_id = "boot-two".into();
        assert!(!requests.take(other, 0, false));
        assert!(!requests.take(
            request("skill:a", Priority::Skill, 31 * S, "blue"),
            0,
            false
        ));
        for n in 0..MOST_SOURCES {
            assert!(requests.take(
                request(&format!("skill:{n}"), Priority::Skill, 10 * S, "blue"),
                0,
                false
            ));
        }
        assert!(!requests.take(
            request("one-more", Priority::Safety, 10 * S, "red"),
            0,
            false
        ));
        // Once some have lapsed, there is room again.
        requests.take(request("skill:0", Priority::Skill, S, "blue"), 0, false);
        assert!(requests.take(
            request("one-more", Priority::Safety, 10 * S, "red"),
            2 * S,
            false
        ));
        assert_eq!(colour(&requests, 2 * S), Some("red"));
    }

    #[test]
    fn the_persons_light_overrules_lower_requests_while_they_are_renewed() {
        let mut requests = Requests::new(BOOT);
        let blue = |until_us| request("skill:a", Priority::Skill, until_us, "blue");
        requests.take(blue(10 * S), 0, false);
        requests.take(request("hand", Priority::Person, 3 * S, "white"), 0, false);
        requests.person_asked(S);
        // A person's own request is not overruled by their light.
        assert_eq!(colour(&requests, S), Some("white"));
        assert_eq!(colour(&requests, 3 * S), None, "the skill gave way");
        // Renewed before its claim lapsed: the same claim, held and still
        // given way.
        assert!(requests.take(blue(14 * S), 5 * S, false));
        assert!(requests.take(blue(18 * S), 13 * S, false));
        assert_eq!(colour(&requests, 13 * S), None);
        // A new claim after that one lapsed is heard again.
        assert!(requests.take(blue(25 * S), 19 * S, false));
        assert_eq!(colour(&requests, 19 * S), Some("blue"));
        // So is one after the asker gave its light back.
        requests.person_asked(20 * S);
        assert_eq!(colour(&requests, 20 * S), None);
        assert!(!requests.take(blue(0), 21 * S, false));
        assert!(requests.take(blue(30 * S), 21 * S, false));
        assert_eq!(colour(&requests, 22 * S), Some("blue"));
    }

    #[test]
    fn a_request_sent_before_the_persons_light_is_overruled_as_if_it_had_come_first() {
        let mut requests = Requests::new(BOOT);
        requests.person_asked(0);
        assert!(requests.take(request("skill:a", Priority::Skill, 10 * S, "blue"), 0, true));
        assert_eq!(colour(&requests, 0), None);
        // Its renewal is the same claim, still given way.
        requests.take(
            request("skill:a", Priority::Skill, 12 * S, "blue"),
            S,
            false,
        );
        assert_eq!(colour(&requests, S), None);
        assert!(requests.take(request("hand", Priority::Person, 3 * S, "white"), 0, true));
        assert_eq!(colour(&requests, S), Some("white"));
    }

    /// #940: the loser is told what is over it, once, again when that
    /// changes or it renews, and never while it is shown or once lapsed.
    #[test]
    fn a_request_held_but_not_shown_is_told_what_is_over_it() {
        let told = |requests: &mut Requests, now_us| {
            let mut said = Vec::new();
            requests.outranked(now_us, |source, by| said.push(format!("{source} by {by}")));
            said.sort();
            said
        };
        let mut requests = Requests::new(BOOT);
        let a = |until_us| request("skill:a", Priority::Skill, until_us, "blue");
        let b = |until_us| request("skill:b", Priority::Skill, until_us, "red");
        requests.take(a(15 * S), 0, false);
        assert!(told(&mut requests, 0).is_empty(), "alone, it is shown");
        // The newest claim of equal priority wins: a loses its place.
        requests.take(b(15 * S), S, false);
        assert_eq!(told(&mut requests, S), ["skill:a by skill:b"]);
        assert!(told(&mut requests, 2 * S).is_empty(), "said once");
        // Its renewal keeps b over it, and it is told again; b's is shown
        // and told nothing.
        requests.take(a(20 * S), 5 * S, false);
        assert_eq!(told(&mut requests, 5 * S), ["skill:a by skill:b"]);
        requests.take(b(20 * S), 6 * S, false);
        // Taken below the light shown: told at once.
        requests.take(
            request("idle", Priority::Idle, 20 * S, "warm"),
            6 * S,
            false,
        );
        assert_eq!(told(&mut requests, 6 * S), ["idle by skill:b"]);
        // The conversation over all three, and b over the others again once
        // it lapses.
        let voice = request("voice", Priority::Conversation, 10 * S, "white");
        requests.take(voice, 7 * S, false);
        assert_eq!(
            told(&mut requests, 7 * S),
            ["idle by voice", "skill:a by voice", "skill:b by voice"]
        );
        assert_eq!(
            told(&mut requests, 10 * S),
            ["idle by skill:b", "skill:a by skill:b"]
        );
        // The person's own light over every one.
        requests.person_asked(11 * S);
        assert_eq!(
            told(&mut requests, 11 * S),
            ["idle by person", "skill:a by person", "skill:b by person"]
        );
        // One given back, or lapsed, is told nothing more.
        assert!(!requests.take(b(0), 12 * S, false));
        assert!(told(&mut requests, 12 * S).is_empty());
        assert!(told(&mut requests, 20 * S).is_empty());
    }

    /// The reviewer on #993 (11:35): sixteen skills, the person's light, a
    /// seventeenth skill, the person's light again. A claim given way keeps
    /// its place, so the seventeenth is not held and cannot show over the
    /// person's light; it is heard only as a new claim once a place is free.
    #[test]
    fn whatever_is_held_can_always_be_given_way_however_many_ask() {
        let mut requests = Requests::new(BOOT);
        let skill =
            |n: usize, until_us| request(&format!("skill:{n}"), Priority::Skill, until_us, "blue");
        for n in 0..MOST_SOURCES {
            assert!(requests.take(skill(n, 10 * S), 0, false));
        }
        requests.person_asked(S);
        assert_eq!(colour(&requests, S), None);
        // The sixteen renew and keep their places, given way.
        for n in 0..MOST_SOURCES {
            assert!(requests.take(skill(n, 12 * S), 2 * S, false));
        }
        let seventeenth = |until_us| request("skill:17", Priority::Skill, until_us, "red");
        assert!(
            !requests.take(seventeenth(12 * S), 2 * S, false),
            "no place"
        );
        requests.person_asked(3 * S);
        assert!(!requests.take(seventeenth(14 * S), 4 * S, false));
        assert_eq!(colour(&requests, 4 * S), None, "the person's light");
        // The sixteen let go: the seventeenth's next request is a claim
        // begun after the person's light, and is shown.
        assert!(requests.take(seventeenth(20 * S), 12 * S, false));
        assert_eq!(colour(&requests, 12 * S), Some("red"));
        // And a later person's light gives it way in its turn.
        requests.person_asked(13 * S);
        assert!(requests.take(seventeenth(24 * S), 14 * S, false));
        assert_eq!(colour(&requests, 14 * S), None);
    }

    /// An ask with an `id`, for a skill's light.
    fn ask(source: &str, id: &str, until_us: u64, colour: &str) -> LightRequest {
        LightRequest {
            id: Some(id.into()),
            cause: Some("impulse-1".into()),
            ..request(source, Priority::Skill, until_us, colour)
        }
    }

    type Told = (String, Went, Option<String>, Option<String>);

    /// One look at `now_us`, after what was asked in it: the ends it tells.
    fn look(requests: &mut Requests, now_us: u64) -> Vec<Told> {
        let mut told = Vec::new();
        requests.ends(now_us, |end| {
            told.push((end.id, end.went, end.why, end.by));
        });
        requests.outranked(now_us, |_, _| {});
        told
    }

    fn told(id: &str, went: Went, why: Option<&str>, by: Option<&str>) -> Vec<Told> {
        vec![(
            id.into(),
            went,
            why.map(str::to_owned),
            by.map(str::to_owned),
        )]
    }

    fn drew(requests: &mut Requests, source: &str, colour: &str) {
        requests.reached(source, &Light::new(true, colour, 3).unwrap());
    }

    #[test]
    fn a_new_setting_changes_the_sign_in_place_and_the_old_colour_never_returns() {
        let mut requests = Requests::new(BOOT);
        let mut sign = request(LightRequest::CALLED, Priority::Conversation, 5 * S, "warm");
        sign.id = Some("answer".into());
        let green = Light::new(true, "green", 1).unwrap();
        let blue = Light::new(true, "blue", 2).unwrap();
        requests.take(sign.clone(), S, false);
        requests.answer_over(S, Some(&green));
        assert_eq!(requests.light(S), Some(&green.answering_call(false)));
        requests.person_asked(2 * S);
        requests.ends(2 * S, |_| panic!("the sign still holds"));
        requests.answer_over(2 * S, Some(&blue));
        assert_eq!(requests.light(2 * S), Some(&blue.answering_call(false)));
        // A late acknowledgement of the previous drawing cannot begin this one.
        requests.reached(LightRequest::CALLED, &green.answering_call(false));
        assert!(requests.begun().is_empty());
        requests.reached(LightRequest::CALLED, &blue.answering_call(false));
        assert_eq!(requests.begun().len(), 1);
        requests.take(sign, 3 * S, false);
        requests.answer_over(3 * S, Some(&blue));
        assert_eq!(requests.light(3 * S), Some(&blue.answering_call(false)));
        let mut ends = Vec::new();
        requests.ends(5 * S, |end| ends.push(end));
        assert_eq!(ends.len(), 1);
        assert_eq!(ends[0].went, Went::Did);
        assert!(requests.shown(5 * S).is_none());
    }

    /// That it hears somebody takes no light's place and is told as no act: whatever stands goes on, its foot moves. Not
    /// under the sign that it listens or thinks, nor over a light that has the ring to itself.
    #[test]
    fn that_it_hears_somebody_is_no_light() {
        let mut requests = Requests::new(BOOT);
        let hears = request(LightRequest::HEARS, Priority::Idle, 20 * S, "warm");
        requests.take(hears.clone(), S, false);
        assert_eq!(requests.shown(S), None, "their own light");
        assert_eq!(requests.hears(S), Some(&hears.claim));
        let feels = request(LightRequest::FEELING, Priority::Idle, 4 * S, "yellow");
        requests.take(feels, S, false);
        assert_eq!(
            (colour(&requests, S), requests.hears(S).is_some()),
            (Some("yellow"), true)
        );
        requests.person_asked(2 * S);
        assert!(
            requests.hears(2 * S).is_some(),
            "over a new light of theirs"
        );
        for (source, priority, shows) in [
            ("skill:tea", Priority::Skill, true),
            (LightRequest::CALLED, Priority::Conversation, false),
            ("control:c_1", Priority::Skill, false),
            (PREVIEW, Priority::Conversation, false),
            ("safe", Priority::Safety, false),
        ] {
            let mut requests = Requests::new(BOOT);
            requests.take(hears.clone(), 3 * S, false);
            requests.take(request(source, priority, 9 * S, "blue"), 3 * S, false);
            assert_eq!(colour(&requests, 3 * S), Some("blue"), "{source}");
            assert_eq!(requests.hears(3 * S).is_some(), shows, "{source}");
            requests.outranked(3 * S, |who, by| {
                assert_ne!((who, by), (LightRequest::HEARS, source))
            });
            assert!(requests.hears(9 * S).is_some());
            requests.ends(20 * S, |end| panic!("{end:?}"));
            assert!(requests.hears(20 * S).is_none());
        }
    }

    #[test]
    fn a_call_leaves_the_computer_preview_and_safety_lights_alone() {
        for (source, priority) in [
            ("control:c_1", Priority::Skill),
            (PREVIEW, Priority::Conversation),
            ("safe", Priority::Safety),
        ] {
            let mut requests = Requests::new(BOOT);
            let base = request(source, priority, 3 * S, "blue");
            requests.take(base.clone(), S, false);
            requests.take(
                request(LightRequest::CALLED, Priority::Conversation, 4 * S, "warm"),
                2 * S,
                false,
            );
            assert_eq!(requests.shown(2 * S), Some(&base));
            requests.outranked(2 * S, |who, by| {
                assert_eq!((who, by), (LightRequest::CALLED, source))
            });
            assert_eq!(colour(&requests, 3 * S), Some("warm"));
        }
    }

    /// The sign that it was called shows over all, and the light under it is the one that is over theirs. That it
    /// noticed them is a sign too, and may lie under the first.
    #[test]
    fn a_sign_is_no_light_over_theirs() {
        let mut requests = Requests::new(BOOT);
        let sign = request("expression-called", Priority::Conversation, 9 * S, "white");
        requests.take(sign, S, false);
        let noticed = request("expression-notice", Priority::Idle, 9 * S, "warm");
        requests.take(noticed, S, false);
        assert!(requests.shown(S).is_some());
        assert_eq!(requests.over_theirs(S), None);
        let skill = request("skill:x", Priority::Skill, 9 * S, "red");
        let red = skill.light.clone();
        requests.take(skill, S, false);
        let shown = requests.shown(S).unwrap();
        assert_eq!(shown.claim.source, "expression-called");
        assert_eq!(requests.over_theirs(S).map(|r| &r.light), Some(&red));
    }

    /// Renewed under its `id`, it is one ask: nothing is told until its
    /// light lapses, and it was done if the ring showed it.
    #[test]
    fn a_light_shown_and_lapsed_was_done_and_its_renewals_are_one_ask() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        assert_eq!(look(&mut requests, 0), []);
        drew(&mut requests, "skill:a", "blue");
        requests.take(ask("skill:a", "a-1", 15 * S, "blue"), 5 * S, false);
        assert_eq!(look(&mut requests, 14 * S), []);
        let mut ends = Vec::new();
        requests.ends(15 * S, |end| ends.push(end));
        let blue = Light::new(true, "blue", 3).unwrap();
        assert_eq!(
            ends,
            [End {
                id: "a-1".into(),
                cause: Some("impulse-1".into()),
                light: blue,
                went: Went::Did,
                why: None,
                by: None,
                by_ask: None,
                asked_us: 0,
            }]
        );
        assert_eq!(look(&mut requests, 16 * S), [], "once");
    }

    #[test]
    fn a_late_ask_cannot_give_back_a_different_light_from_the_same_source() {
        for reached in [false, true] {
            let mut requests = Requests::new(BOOT);
            let green = ask("skill:a", "current", 10 * S, "green");
            assert!(requests.take(green.clone(), S, false));
            if reached {
                drew(&mut requests, "skill:a", "green");
            }
            for (id, until, why) in [("old", 2 * S, "expired"), ("far", 60 * S, "refused")] {
                let late = ask("skill:a", id, until, "red");
                assert!(!requests.take(late.clone(), 2 * S, false));
                assert_eq!(requests.shown(2 * S), Some(&green));
                assert_eq!(requests.goes_on("current"), Some(reached));
                assert_eq!(
                    look(&mut requests, 2 * S),
                    told(id, Went::Dropped, Some(why), None)
                );
                assert!(!requests.take(late, 3 * S, false));
                assert!(look(&mut requests, 3 * S).is_empty());
            }
            drew(&mut requests, "skill:a", "green");
            assert_eq!(
                look(&mut requests, 10 * S),
                told("current", Went::Did, None, None)
            );
        }
    }

    #[test]
    fn a_bad_renewal_keeps_the_light_and_an_unnamed_release_ends_it() {
        let mut requests = Requests::new(BOOT);
        assert!(requests.take(ask("skill:a", "current", 10 * S, "green"), S, false));
        drew(&mut requests, "skill:a", "green");
        assert!(!requests.take(ask("skill:a", "current", 60 * S, "blue"), 2 * S, false));
        assert!(look(&mut requests, 2 * S).is_empty());
        assert_eq!(colour(&requests, 2 * S), Some("green"));
        assert!(!requests.take(request("skill:a", Priority::Skill, 0, "blue"), 3 * S, false));
        assert_eq!(
            look(&mut requests, 3 * S),
            told("current", Went::Did, None, None)
        );
        assert_eq!(colour(&requests, 3 * S), None);
    }

    /// Somebody stopped what the light was for: whoever gives it back says so, and its end isn't "done". One that never showed
    /// was dropped by that. One whose time was up already was done before anybody stopped it.
    #[test]
    fn a_light_given_back_for_a_stop_was_cut_by_it() {
        for (shown, given_back, went, why) in [
            (true, 2 * S, Went::Cut, Some("stop")),
            (false, 2 * S, Went::Dropped, Some("stop")),
            (true, 11 * S, Went::Did, None),
        ] {
            let mut requests = Requests::new(BOOT);
            requests.take(ask("pai-act", "a-1", 10 * S, "blue"), 0, false);
            if shown {
                drew(&mut requests, "pai-act", "blue");
            }
            let back = LightRequest {
                gone: Some(pai_msgs::LightGone {
                    why: "stop".into(),
                    by: Some("person".into()),
                    by_ask: Some("stop-1".into()),
                }),
                ..ask("pai-act", "a-1", given_back, "blue")
            };
            back.check().unwrap();
            requests.take(back, given_back, false);
            let mut ends = Vec::new();
            requests.ends(given_back, |end| ends.push(end));
            let [end] = &ends[..] else {
                panic!("one end: {ends:?}");
            };
            assert_eq!((end.went, end.why.as_deref()), (went, why), "{shown}");
            let by = why.map(|_| ("person", "stop-1"));
            assert_eq!(end.by.as_deref().zip(end.by_ask.as_deref()), by);
            assert_eq!(requests.light(given_back), None);
        }
    }

    /// A light given back early was done too. Without an `id` nothing is
    /// ever told.
    #[test]
    fn a_light_given_back_was_done_and_one_without_an_id_is_told_nothing() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        requests.take(request("skill:b", Priority::Idle, 10 * S, "red"), 0, false);
        drew(&mut requests, "skill:a", "blue");
        assert_eq!(look(&mut requests, S), []);
        requests.take(ask("skill:a", "a-1", 0, "blue"), 2 * S, false);
        assert_eq!(
            look(&mut requests, 2 * S),
            told("a-1", Went::Did, None, None)
        );
        assert_eq!(colour(&requests, 2 * S), Some("red"));
        assert_eq!(look(&mut requests, 20 * S), []);
    }

    /// One `id` is one ask through the lights it asks for in turn, as a
    /// skill's run does: any of them shown is its light shown.
    #[test]
    fn an_ask_whose_lights_change_is_done_once_any_of_them_was_shown() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        drew(&mut requests, "skill:a", "blue");
        requests.take(ask("skill:a", "a-1", 10 * S, "red"), S, false);
        assert_eq!(look(&mut requests, S), []);
        assert_eq!(
            look(&mut requests, 10 * S),
            told("a-1", Went::Did, None, None),
            "blue was shown, red was not"
        );
        // Shown first by its second light.
        requests.take(ask("skill:b", "b-1", 20 * S, "blue"), 11 * S, false);
        requests.take(ask("skill:b", "b-1", 20 * S, "red"), 12 * S, false);
        drew(&mut requests, "skill:b", "red");
        assert_eq!(
            look(&mut requests, 20 * S),
            told("b-1", Went::Did, None, None)
        );
    }

    /// The ring drew something of its own over it all the while, or
    /// nothing: the light was never seen, so it was not done.
    #[test]
    fn a_light_the_ring_never_showed_was_not_done() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        // Another's light, and an earlier light of its own.
        drew(&mut requests, "skill:b", "blue");
        drew(&mut requests, "skill:a", "red");
        assert_eq!(look(&mut requests, S), []);
        assert_eq!(
            look(&mut requests, 10 * S),
            told("a-1", Went::Dropped, Some("not_shown"), None)
        );
    }

    /// A light under another's is not over while it holds: it shows again
    /// once that one lapses. It ends by what was over it when it lapsed.
    #[test]
    fn a_light_outranked_ends_when_it_lapses_by_what_was_over_it() {
        let mut requests = Requests::new(BOOT);
        for (id, shown) in [("a-1", true), ("a-2", false)] {
            let start = if shown { 0 } else { 20 * S };
            requests.take(ask("skill:a", id, start + 10 * S, "blue"), start, false);
            if shown {
                drew(&mut requests, "skill:a", "blue");
            }
            let over = request("control:c_1", Priority::Conversation, start + 12 * S, "red");
            requests.take(over, start + S, false);
            assert_eq!(look(&mut requests, start + S), []);
            let went = if shown { Went::Cut } else { Went::Dropped };
            assert_eq!(
                look(&mut requests, start + 10 * S),
                told(id, went, Some("outranked"), Some("control:c_1"))
            );
        }
        // Over it for a while only: done.
        requests.take(ask("skill:a", "a-3", 60 * S, "blue"), 40 * S, false);
        drew(&mut requests, "skill:a", "blue");
        let over = request("control:c_1", Priority::Conversation, 45 * S, "red");
        requests.take(over, 41 * S, false);
        assert_eq!(look(&mut requests, 41 * S), []);
        assert_eq!(look(&mut requests, 45 * S), []);
        assert_eq!(
            look(&mut requests, 60 * S),
            told("a-3", Went::Did, None, None)
        );
    }

    /// The person's own light ends a claim for good, so its ask is told at
    /// once, and never again however long its asker goes on renewing it.
    #[test]
    fn the_persons_light_ends_an_ask_at_once_and_only_once() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        requests.take(ask("skill:b", "b-1", 10 * S, "green"), 0, false);
        drew(&mut requests, "skill:b", "green");
        assert_eq!(look(&mut requests, 0), []);
        requests.person_asked(S);
        let mut ends = look(&mut requests, S);
        ends.sort_by(|a, b| a.0.cmp(&b.0));
        let person = Some("person".to_owned());
        assert_eq!(
            ends,
            [
                (
                    "a-1".into(),
                    Went::Dropped,
                    Some("outranked".into()),
                    person.clone()
                ),
                ("b-1".into(), Went::Cut, Some("outranked".into()), person),
            ]
        );
        // Renewed while given way, by an asker that has not heard; then
        // lapsed; then asked again under the ended id: it shows, as today,
        // and nothing more is told of it.
        requests.take(ask("skill:a", "a-1", 20 * S, "blue"), 5 * S, false);
        assert_eq!(look(&mut requests, 6 * S), []);
        assert_eq!(colour(&requests, 6 * S), None);
        // Others' ends meanwhile do not make it forgotten.
        for n in 0..2 * MOST_ENDED as u64 {
            let at = 7 * S + n;
            requests.take(ask("skill:c", &format!("c-{n}"), 0, "red"), at, false);
            assert_eq!(look(&mut requests, at).len(), 1);
        }
        assert_eq!(look(&mut requests, 20 * S), []);
        requests.take(ask("skill:a", "a-1", 40 * S, "blue"), 30 * S, false);
        assert_eq!(look(&mut requests, 30 * S), []);
        assert_eq!(colour(&requests, 30 * S), Some("blue"));
        assert_eq!(look(&mut requests, 40 * S), []);
    }

    /// The stream's lights as the lamp plays them, a new ask about each second
    /// for 10 s, the same light or another: each was shown until the next, so
    /// each is done (23 Dec, 496 asked in ten minutes and 3 told `did`). One
    /// that another's light is over when its asker goes on was not.
    #[test]
    fn a_light_that_was_shown_is_done_when_its_asker_asks_for_the_next() {
        let mut requests = Requests::new(BOOT);
        let mut went = Vec::new();
        for n in 0..60 {
            let at = n * S;
            let colour = if n % 3 == 0 { "blue" } else { "warm" };
            let asked = ask("pai-act", &format!("s{n}-0"), at + 10 * S, colour);
            let light = asked.light.clone();
            assert!(requests.take(asked, at, false));
            went.extend(look(&mut requests, at));
            requests.reached("pai-act", &light);
        }
        went.extend(look(&mut requests, 80 * S));
        assert_eq!(went.len(), 60);
        assert!(went.iter().all(|end| end.1 == Went::Did), "{went:?}");

        let mut over = ask("skill:b", "b-1", 95 * S, "red");
        over.claim.priority = Priority::Person;
        requests.take(ask("pai-act", "h-1", 95 * S, "blue"), 85 * S, false);
        requests.reached("pai-act", &Light::new(true, "blue", 3).unwrap());
        requests.take(over, 86 * S, false);
        requests.outranked(86 * S, |_, _| {});
        requests.take(ask("pai-act", "h-2", 96 * S, "warm"), 87 * S, false);
        assert_eq!(
            look(&mut requests, 87 * S),
            told("h-1", Went::Cut, Some("replaced"), Some("pai-act"))
        );
    }

    /// Another `id` from the same asker is a new ask: the one before it, never
    /// shown, was cut by that asker, and the new one is a claim of its own, so the
    /// person's earlier light is not over it.
    #[test]
    fn another_id_is_a_new_ask_and_cuts_the_one_before_it() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        requests.take(ask("skill:a", "a-2", 10 * S, "green"), S, false);
        assert_eq!(
            look(&mut requests, S),
            told("a-1", Went::Cut, Some("replaced"), Some("skill:a"))
        );
        requests.person_asked(2 * S);
        assert_eq!(look(&mut requests, 2 * S).len(), 1);
        assert_eq!(colour(&requests, 2 * S), None);
        requests.take(ask("skill:a", "a-2", 12 * S, "green"), 3 * S, false);
        assert_eq!(colour(&requests, 3 * S), None, "a renewal stays given way");
        requests.take(ask("skill:a", "a-3", 12 * S, "red"), 4 * S, false);
        assert_eq!(look(&mut requests, 4 * S), []);
        assert_eq!(colour(&requests, 4 * S), Some("red"));
        // One that had lapsed by then ended by itself.
        drew(&mut requests, "skill:a", "red");
        requests.take(ask("skill:a", "a-4", 20 * S, "blue"), 13 * S, false);
        assert_eq!(
            look(&mut requests, 13 * S),
            told("a-3", Went::Did, None, None)
        );
    }

    /// Whatever is not taken is told so, or its asker would wait for good.
    #[test]
    fn an_ask_never_taken_is_dropped_and_says_why() {
        let mut requests = Requests::new(BOOT);
        let dropped = |id, why| told(id, Went::Dropped, Some(why), None);
        requests.take(ask("skill:a", "late", 5 * S, "blue"), 5 * S, false);
        assert_eq!(look(&mut requests, 5 * S), dropped("late", "expired"));
        // Told once: the same id sent late again has ended already.
        requests.take(ask("skill:a", "late", 5 * S, "blue"), 6 * S, false);
        assert_eq!(look(&mut requests, 6 * S), []);
        requests.take(ask("skill:a", "far", 60 * S, "blue"), 5 * S, false);
        assert_eq!(look(&mut requests, 5 * S), dropped("far", "refused"));
        let mut bad = ask("skill:a", "bad", 10 * S, "blue");
        bad.light.colour = "no colour".into();
        requests.take(bad.clone(), 5 * S, false);
        assert_eq!(look(&mut requests, 5 * S), dropped("bad", "refused"));
        // No id there is: nobody to tell.
        bad.id = Some("not an id".into());
        requests.take(bad, 5 * S, false);
        assert_eq!(look(&mut requests, 5 * S), []);
        for n in 0..MOST_SOURCES {
            let source = format!("skill:s{n}");
            assert!(requests.take(ask(&source, &source, 10 * S, "red"), 5 * S, false));
        }
        assert!(!requests.take(ask("skill:a", "one-more", 10 * S, "blue"), 5 * S, false));
        assert_eq!(look(&mut requests, 5 * S), dropped("one-more", "full"));
    }

    /// A renewal that is no light there is changes nothing of the ask it
    /// renews. One read just after the claim lapsed still renews the ask.
    #[test]
    fn a_bad_or_late_renewal_does_not_end_the_ask() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        drew(&mut requests, "skill:a", "blue");
        let mut bad = ask("skill:a", "a-1", 20 * S, "blue");
        bad.light.level = 9;
        requests.take(bad, S, false);
        assert_eq!(look(&mut requests, S), []);
        assert_eq!(colour(&requests, S), Some("blue"));
        // Another asker is read first in the look the renewal comes in.
        let at = 10 * S + 1;
        requests.take(ask("skill:b", "b-1", 5 * S, "red"), at, false);
        requests.take(ask("skill:a", "a-1", 20 * S, "blue"), at, false);
        assert_eq!(
            look(&mut requests, at),
            told("b-1", Went::Dropped, Some("expired"), None)
        );
        assert_eq!(
            look(&mut requests, 20 * S),
            told("a-1", Went::Did, None, None)
        );
    }

    /// As the program stops, what is still held ends there.
    #[test]
    fn asks_still_held_end_as_the_program_stops() {
        let mut requests = Requests::new(BOOT);
        requests.take(ask("skill:a", "a-1", 10 * S, "blue"), 0, false);
        requests.take(ask("skill:b", "b-1", 10 * S, "red"), 0, false);
        drew(&mut requests, "skill:b", "red");
        assert_eq!(look(&mut requests, 0), []);
        let mut ends = Vec::new();
        requests.stopped(S, |end| ends.push((end.id, end.went, end.why)));
        ends.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            ends,
            [
                ("a-1".into(), Went::Dropped, Some("stopped".into())),
                ("b-1".into(), Went::Cut, Some("stopped".into())),
            ]
        );
    }
}
