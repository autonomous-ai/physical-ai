//! The light's first answer to a person (the Dec 22 design: "the first
//! second belongs to the body"; #11876, piece 11). Someone comes to the lamp,
//! or turns to it and looks at it, and the ring lifts a little at once,
//! before the head turns and long before anything is said. It is the light a
//! person sees answer them, so it is quick (the ring's own quick ease: no
//! `fade_ms`, which the contract keeps for fades of a second or more) and
//! small (one level up, or one step warmer at the top), and it goes back by
//! itself when its claim runs out.
//!
//! **The first arrival** is `world/state`'s `here.someone` turning from a fresh `false`
//! to `true`. The world keeps someone here until presence has said nobody for
//! a minute, so a person at the desk is not met again when they look up from
//! the page or come back from the next room. `pai-body`'s turn to the person
//! goes by the same `here`. While there is company, the world also tells us
//! when a new face joins the others (`face_came` in `world/state.happened`).
//! A known reader last seen during this same stay is still company. For a
//! stranger the world cannot tell how long they were away.
//!
//! **A look** is a person turning back to the lamp: a face that looks at it
//! for [`LOOKED_US`] after [`AWAY_US`] or more of looking elsewhere (or of no
//! face in view). Someone who sits facing the lamp is answered once, never
//! again while they keep looking. After each lift (an arrival's too) a look
//! waits a rest that doubles while they stay, [`LOOK_REST_US`], then twice
//! that and so on up to [`LOOK_REST_MOST_US`], and starts again when they
//! leave: a pet looks up when it first meets your eyes, then less, not at
//! every glance up from the page (rule 8).
//!
//! **That it hears somebody** is the living lamp's "I heard you" (#12872): from a line's beginning, whoever says it and
//! wherever they stand, for as long as nobody knows whom it is for ([`heard`]). Most lines are for somebody else, so it is
//! no light of its own: the ring moves the foot of the one that stands, softly, with the voice. Once the line is the
//! lamp's the sign of a call takes its place, and once it is somebody else's it ends ([`Notice::hears`]).
//!
//! **A call** (contract 0.258) is answered over every light, also the one they work by, and over a
//! dance's: it is for the lamp and for nobody else. The ring lifts at its name's first sign, while
//! it is still being said, or that of something so like it that it may be it ([`LIFTS_AT`]),
//! for a moment; and for as long as a line is said that calls it, or that is said in an open
//! conversation with it and not after one to somebody else ([`call`]). It takes no face for that:
//! who calls from behind it, or with the camera shut, is answered like anyone. The sign keeps the
//! colour and dips at the ceiling. A light they put out comes on low. The
//! voice draws no face of its own while it listens, so this is the ring's one sign of it.
//!
//! **A touch** that opens its ear (contract 0.435) is answered in the same way, for as long as a line may begin
//! that needs no name: `pai-mind` says so, and how long that is stays with it.
//!
//! **That it thinks** (contract 0.264) goes on from there: once the line is over and the voice says
//! that the lamp thinks (`voice/state`), the point goes round in the standing colour, until
//! the voice says something else. Its answer may have no turn of the voice's open yet, so nothing
//! else could show it. The voice draws the speaking face itself. Called again as it thinks, the
//! ring lifts for that first, and so it does at a touch, which is seen to have opened its ear once it has thought. Just after its answer the voice says so of every line; for one that
//! follows a line to somebody else the point waits until it is judged ([`Said::to_others`]).
//!
//! **A sudden sound** (`ears/sudden`, a short one: a knock, something dropped) makes it start: the ring dips for a
//! moment as the head glances, and also where the head can't. Whether it starts at this one is judged once, for both
//! ([`crate::Engine::take_glance`]).
//!
//! **That it looks something up** for them (`signals.looking`) is the same sign: "let me look" is an answer that is over, and
//! they wait for what comes. So the point goes on once that is said, until what came is told, the look is let go of (a
//! stop, a mute, nobody there), or it answers another line of theirs ([`Notice::looks_for_them`]).
//!
//! **Work that waits for a person's answer** (`self.tasks`, `waits_for: person`) is the only work in which nothing goes on
//! without them, so the ring says it by itself: one soft arc goes round in the standing colour as the work begins to wait
//! and the lamp isn't talking, and again in the place of the lift when somebody comes, or turns to the lamp. Between
//! these it rests: it asks when it is looked at, as somebody does who has a question, and is no alarm. It ends with their
//! answer. It says that something waits, to a guest too, and never what. How work ended is told in words, and those have
//! the feeling the talk says them with; the ring shows that one and makes none of its own.
//!
//! What it never does but for a call: show over a light the person put out, or while the gate holds
//! the lamp's own light, as it does after a stop until someone calls. What it never does at all:
//! show late what it couldn't show then.
//!
//! Like the glow it is a pure function of the clock and its inputs, stepped
//! in the planner's tick, and asks on `act/request`, for a cause of its own:
//! `pai-act` gives it to the ring at `idle` under a name of its own, so a turn, a
//! skill or a person's light wins over it, and the glow's renewals neither cut
//! it nor are cut by it.
use crate::glow;
use pai_msgs::{
    ActRequest, CallKind, CalledWhy, Faces, Light, LightPattern, PatternKind, TaskWork, TurnState,
    WaitsFor, WorkStatus, WorldEventKind, WorldHappened, WorldView,
};

/// How sure `pai-name` is, in percent, when the light lifts at a word like the lamp's name: a person
/// looks up at such a word too. The PM's choice of 25 Dec (contract 0.259): in a full office about 6
/// an hour with nobody calling, against 65 at 50.
const LIFTS_AT: u8 = 85;

/// What it is asked for: its own cause, not the glow's, as the ring keeps one
/// request per asker (`light/src/requests.rs`).
pub const CAUSE: &str = ActRequest::NOTICED;
/// An arrival's lift holds this long, then the person's light comes back.
pub const ARRIVAL_US: u64 = 1_500_000;
/// A look's lift holds this long.
pub const LOOK_US: u64 = 1_000_000;
/// The arc goes round once.
const ARC_US: u64 = LightPattern::PULSE_DEFAULT_MS as u64 * 1_000;
/// A face turned to the lamp this long is a look, not a face passing by.
pub const LOOKED_US: u64 = 600_000;
/// A look follows at least this long of looking elsewhere: a turn back to
/// the lamp, not a glance away and back.
pub const AWAY_US: u64 = 4_000_000;
/// After a stay's first lift, a look is answered again only this long after;
/// each lift after doubles it.
pub const LOOK_REST_US: u64 = 20_000_000;
/// The longest the rest grows to while a person stays.
pub const LOOK_REST_MOST_US: u64 = 300_000_000;
/// Faces older than this say nothing about now: the eyes report every 250
/// to 600 ms (`docs/eyes.md`).
pub const FACES_STALE_US: u64 = 1_500_000;

/// The lift for a call: an asker of its own, which `pai-act` ranks as the head's turn to who called.
pub const CALLED: &str = ActRequest::CALLED;

/// What the ring may be asked now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct May {
    /// The answer to a call, which is a person's: no hold on the lamp's own light is on it.
    pub answer: bool,
    /// A lift of the lamp's own.
    pub lift: bool,
}

/// What the world says is being said to the lamp now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// The line said now of which nobody knows yet whom it is for ([`heard`]).
    pub hears: Option<String>,
    /// The line said now, when it may be for the lamp ([`line_for_it`]).
    pub line: Option<String>,
    /// The line that calls the lamp, while it is said ([`call`]).
    pub call: Option<String>,
    /// The line that is over and may be the lamp's, until it is judged ([`waits_for_its_verdict`]).
    pub over: Option<String>,
    /// Since when a line may begin that needs no name, as somebody has touched it (`signals.open`).
    pub open: Option<u64>,
    /// When its name was last heard, or something that may be it, from the first sign on.
    pub name: Option<u64>,
    /// Whether the newest line is over, and nobody has said yet whom it was for ([`unjudged`]).
    pub unjudged: bool,
    /// Whether the newest line is over and may well have been for somebody else ([`to_others`]).
    pub to_others: bool,
    /// The line judged last, when it was for the lamp and wants an answer ([`for_it`]).
    pub for_it: Option<String>,
    /// The lines for which it looks something up on the web now (`signals.looking`), each with the ask that tells what came,
    /// once there is one. Not one whose find is kept until whoever asked is back: nobody who is there waits for it.
    pub looks: Vec<(String, Option<String>)>,
    /// The light that shows, whoever asked for it, under any sign of its own.
    pub light: Option<Light>,
    /// The newest work that waits for a person's answer: its number, and its question's.
    pub waits: Option<(u64, Option<u64>)>,
    /// Whether the lamp thinks of an answer or says it. Not the world's: the planner knows it from the voice itself.
    pub talks: bool,
}

impl Said {
    pub fn of(view: &WorldView) -> Self {
        Self {
            hears: heard(view).map(str::to_owned),
            line: line_for_it(view).map(str::to_owned),
            call: call(view).map(str::to_owned),
            over: waits_for_its_verdict(view).map(str::to_owned),
            open: (view.signals.as_ref())
                .and_then(|now| now.open)
                .map(|ear| ear.since_us),
            unjudged: unjudged(view),
            to_others: to_others(view),
            for_it: for_it(view).map(str::to_owned),
            looks: (view.signals.iter())
                .flat_map(|now| {
                    now.looking
                        .iter()
                        .filter(|look| !look.kept)
                        .map(|look| (look.line.clone(), look.ask.clone()))
                })
                .collect(),
            waits: waits(view),
            talks: false,
            light: (view.lamp.as_ref())
                .and_then(|lamp| lamp.light.as_ref())
                .map(|shows| shows.light.clone()),
            name: view.signals.as_ref().and_then(|now| {
                let name = now.name.filter(|name| name.sure_percent >= LIFTS_AT);
                name.map(|name| name.at_us)
            }),
        }
    }
}

/// The newest work that waits for a person's answer, and wasn't told to stop.
fn waits(view: &WorldView) -> Option<(u64, Option<u64>)> {
    let tasks = view.lamp.as_ref()?.tasks.as_ref()?;
    let theirs = |work: &&TaskWork| {
        work.status == WorkStatus::Started
            && work.waits_for == Some(WaitsFor::Person)
            && !work.stop_requested
    };
    let work = tasks.iter().filter(theirs).max_by_key(|work| work.id)?;
    Some((work.id, work.asks))
}

/// The line being said that calls the lamp, whoever says it and wherever they stand: the camera
/// needn't see them. By its verdict it is called by its name, a hand or its words, or its words so far
/// sound as if they were for the lamp ([`pai_msgs::CallVerdict::seems_for_it`], until it is settled); or it
/// is of a talk with the lamp and the last line judged wasn't for somebody else.
///
/// Two people can begin in the same moment. The turn is the newest line's, and the verdict says which of them called:
/// that one it is until it is settled, whoever else speaks.
pub fn call(view: &WorldView) -> Option<&str> {
    let signals = view.signals.as_ref()?;
    let turn = (signals.turn.as_ref()).filter(|turn| turn.may_ask());
    let said = turn.map(|turn| turn.line.as_str());
    let called = signals.verdict.as_ref().filter(|verdict| {
        // One that only came in the window after its words was called by nothing.
        let by_itself = verdict.called.why != Some(CalledWhy::Window);
        let another = (signals.turn.as_ref()).is_some_and(|turn| turn.line != verdict.line);
        let being_said = said == Some(verdict.line.as_str()) || another && !verdict.settled;
        being_said && (verdict.seems_for_it || verdict.called.open && by_itself)
    });
    let of_a_talk = view.turn.is_some_and(|turn| turn.of_a_talk) && !last_to_others(view);
    (called.map(|verdict| verdict.line.as_str())).or(said.filter(|_| of_a_talk))
}

/// The line that is over, for as long as its verdict is to come, where it seems to be for the lamp or is of a talk that is
/// open. Whoever saw that the lamp listened sees so until it thinks of their words ([`Notice::answers_a_call`]). One that is
/// known to be the lamp's is thought of from its end on.
fn waits_for_its_verdict(view: &WorldView) -> Option<&str> {
    let signals = view.signals.as_ref()?;
    let turn = signals.turn.as_ref()?;
    let over = turn.state == TurnState::Ended && turn.words != Some(false);
    let its = (signals.verdict.as_ref()).filter(|verdict| verdict.line == turn.line);
    let may_be = match its {
        Some(verdict) => verdict.seems_for_it,
        None => view.state.conversation_open && !last_to_others(view),
    };
    (over && may_be).then_some(turn.line.as_str())
}

/// The line somebody says now of which nobody knows yet whom it is for: it calls nothing so far, and has no verdict for
/// good. Not a voice that only goes on beside whoever asked.
fn heard(view: &WorldView) -> Option<&str> {
    let signals = view.signals.as_ref()?;
    let turn = signals.turn.as_ref().filter(|turn| turn.may_ask())?;
    let judged = (signals.verdict.as_ref())
        .is_some_and(|verdict| verdict.line == turn.line && verdict.settled);
    (!judged && call(view).is_none()).then_some(turn.line.as_str())
}

/// Whether the last line judged was for somebody else.
fn last_to_others(view: &WorldView) -> bool {
    let last = view.happened.as_ref().and_then(last_judged);
    last == Some(false)
}

/// Whether the newest line is over, follows one that was for somebody else, and isn't judged yet:
/// people go on talking to each other, as far as anyone knows. Its verdict settles it either way:
/// what the lamp thinks of after that is no line of theirs.
fn to_others(view: &WorldView) -> bool {
    unjudged(view) && last_to_others(view)
}

/// Whether the newest line is over and has no verdict yet.
fn unjudged(view: &WorldView) -> bool {
    let signals = view.signals.as_ref();
    let over = signals.and_then(|now| now.turn.as_ref());
    let judged = signals.and_then(|now| now.verdict.as_ref());
    over.is_some_and(|turn| {
        turn.state == TurnState::Ended && judged.is_none_or(|verdict| verdict.line != turn.line)
    })
}

/// The line judged last, when the lamp owes it an answer: what `pai-speak` thinks of, by the same
/// word of `pai-mind`'s. It may come after the line's end.
fn for_it(view: &WorldView) -> Option<&str> {
    let verdict = view.signals.as_ref()?.verdict.as_ref()?;
    let quiet = matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause));
    (verdict.called.open && !quiet && !verdict.line.is_empty()).then_some(verdict.line.as_str())
}

/// The line the one attended to says now, when it may be for the lamp: it is
/// called, or the last line judged was for it too.
pub fn line_for_it(view: &WorldView) -> Option<&str> {
    let line = view.focus.as_ref()?.line.as_deref()?;
    let called = view
        .signals
        .as_ref()
        .and_then(|signals| signals.verdict.as_ref())
        .is_some_and(|verdict| verdict.line == line && verdict.called.open);
    let last = view.happened.as_ref().and_then(last_judged);
    (called || last == Some(true)).then_some(line)
}

/// Whether the last line with words that was judged was for the lamp. A sound
/// with none was said to nobody.
fn last_judged(happened: &WorldHappened) -> Option<bool> {
    let entries = &happened.entries;
    entries.iter().rev().find_map(|entry| {
        let for_it = happened.to_the_lamp(entry)?;
        let mut same = entries
            .iter()
            .rev()
            .filter(|other| other.r#ref == entry.r#ref);
        let line = same.find_map(|other| other.heard.as_ref())?;
        line.words.as_ref().map(|_| for_it)
    })
}

/// The ask for `light`, for `lasts_us` from now. It has an id, so the ring tells its one
/// `act/progress` (`kind: light`, `done` with how long it took, contract 0.23 and 0.28): the
/// measure of the first second, on a lamp and on the virtual lamp alike.
fn lift(cause: &str, light: &Light, clock_id: &str, now_us: u64, lasts_us: u64) -> ActRequest {
    let id = glow::ask_id(cause, clock_id, now_us);
    glow::ask(id, cause, now_us, light, None, None, lasts_us)
}

/// The light the ring rests in while nobody has set one: on, warm, at its
/// lowest (`ring_loop::ring_face::Lit::first`, `ring_light::first`, and the
/// virtual lamp's `ring::rest`). A lamp nobody has touched since it started,
/// and the virtual lamp, where nobody has set a light, lift from it.
pub fn at_first() -> Light {
    Light {
        on: true,
        colour: "warm".to_owned(),
        level: 1,
    }
}

/// What the ring is asked, if anything, over the person's light.
pub fn lifted(person: &Light) -> Option<Light> {
    if !person.on {
        return None;
    }
    if person.level < Light::BRIGHTEST {
        return Some(Light {
            level: person.level + 1,
            ..person.clone()
        });
    }
    // At its brightest: white goes one step warmer, as the glow's does; a
    // colour the person chose has no lift.
    (person.colour == "white").then(|| Light {
        colour: "warm".to_owned(),
        ..person.clone()
    })
}

/// How long the ring stays down as the lamp starts at a sound.
pub const START_US: u64 = 300_000;

/// The light as it starts at a sudden sound: two levels down, as a call's sign dips at the ceiling. The lowest has none
/// under it that is still a light, so there it jumps up by one. None over a light the person put out.
fn starts(person: &Light) -> Option<Light> {
    let level = match person.level {
        ..=1 => 2,
        level => level.saturating_sub(2).max(1),
    };
    person.on.then(|| Light {
        level,
        ..person.clone()
    })
}

/// The ring's part of its start at a sudden sound, for a moment.
pub fn at_a_sound(
    now_us: u64,
    clock_id: &str,
    may: May,
    shows: Option<&Light>,
) -> Option<ActRequest> {
    let light = starts(shows.unwrap_or(&at_first())).filter(|_| may.lift)?;
    Some(lift(
        ActRequest::STARTLED,
        &light,
        clock_id,
        now_us,
        START_US,
    ))
}

/// One soft arc round the ring in the standing colour: something waits for them. None over a light they put out.
fn arc(person: &Light, clock_id: &str, now_us: u64) -> Option<ActRequest> {
    let pattern = LightPattern {
        kind: PatternKind::Pulse,
        period_ms: LightPattern::PULSE_DEFAULT_MS,
        low: 1,
        beat_ms: None,
        high_us: None,
    };
    // At the lowest nobody would see it.
    let light = Light {
        level: person.level.max(LightPattern::PULSE_LEAST_LEVEL),
        ..person.clone()
    };
    let cause = ActRequest::WAITS;
    let id = glow::ask_id("waits", clock_id, now_us);
    let ask = glow::ask(id, cause, now_us, &light, Some(pattern), None, ARC_US);
    person.on.then_some(ask)
}

/// Whether a face looks at the lamp: its eyes, where they were read, or else
/// its head turned to it. Unknown is no look.
fn looks(face: &pai_msgs::Face) -> bool {
    face.looking.or(face.facing).unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Arrival,
    Look,
    Called,
    /// Work waits for a person's answer.
    Waits,
}

/// What changed in the room, taken from the same picture as the call and the light.
#[derive(Clone, Copy, Debug, Default)]
pub struct Presence {
    someone: Option<bool>,
    joined: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Notice {
    /// Through which entry of the world's kept history we have looked.
    through: Option<u64>,
    /// The newest sign of the name taken, once the world has been heard at all.
    signed: Option<Option<u64>>,
    /// The line that calls it, answered.
    called: Option<String>,
    /// The newest touch that opened its ear.
    felt: Option<u64>,
    /// The one that it was seen to listen for.
    opened: Option<u64>,
    /// The newest line judged to be for the lamp: what it thinks of.
    line: Option<String>,
    /// What the ring was last asked for a call.
    named: Option<ActRequest>,
    /// The ask that has told what a look brought.
    told: Option<String>,
    /// The work that waits for a person, seen in the ring.
    waited: Option<(u64, Option<u64>)>,
    /// What the ring was last asked while the lamp thinks.
    thinking: Option<ActRequest>,
    /// Presence as last known: `None` while not known.
    someone: Option<bool>,
    /// Since when a face has looked at the lamp without a break.
    looking_since: Option<u64>,
    /// Since when no face has looked at the lamp, in fresh faces.
    away_since: Option<u64>,
    /// The look under way came after [`AWAY_US`] away, and is not answered.
    turned_back: bool,
    /// When the last lift was due (shown or not).
    lifted_at: Option<u64>,
    /// Lifts due in this stay, since presence last said nobody.
    lifts: u32,
    /// The lift asked now, until its end: asked once, never renewed.
    lit_until: Option<u64>,
    /// The line said now that may be for it: no lift begins meanwhile.
    line_said: Option<String>,
    /// The line it hears, and what the ring was first asked for it, its id kept by each renewal.
    hearing: Option<(String, ActRequest)>,
}

/// `ask`, a light for the name, says when that sign of it was told: its line may not have an id yet, or never get one.
fn for_name(ask: &mut ActRequest, sign_us: Option<u64>) {
    if let Some(sign_us) = sign_us {
        ask.action
            .args
            .insert("named_us".to_owned(), sign_us.into());
    }
}

/// `ask`, a light for a line, says which once there is one: a show asked for in the line of a call is its answer.
fn for_line(ask: &mut ActRequest, line: Option<&str>) {
    if let Some(line) = line {
        ask.action.args.insert("line".to_owned(), line.into());
    }
}

/// The point that goes round while the lamp thinks: the face of it that people know.
fn point(clock_id: &str, now_us: u64, standing: Option<&Light>) -> ActRequest {
    let light = standing.unwrap_or(&at_first()).answering_call(true);
    let pattern = LightPattern {
        kind: PatternKind::Circle,
        period_ms: LightPattern::CIRCLE_DEFAULT_MS,
        low: 1,
        beat_ms: None,
        high_us: None,
    };
    let id = glow::ask_id("thinks", clock_id, now_us);
    glow::ask(
        id,
        ActRequest::THINKS,
        now_us,
        &light,
        Some(pattern),
        None,
        LOOK_US,
    )
}

impl Notice {
    /// Whether it looks something up for the line it answered last: whoever said that waits for it. For an older one they
    /// have gone on to something else. What came is told once its ask is there and the voice `speaks`: the look itself is let
    /// go of a moment after the last word, and the point doesn't come back for that.
    pub fn looks_for_them(&mut self, said: &Said, speaks: bool) -> bool {
        let last = said.for_it.as_ref().or(self.line.as_ref());
        let Some((_, ask)) = said.looks.iter().find(|(line, _)| Some(line) == last) else {
            return false;
        };
        if speaks && ask.is_some() {
            self.told.clone_from(ask);
        }
        ask.is_none() || *ask != self.told
    }

    /// That it thinks, for as long as it does: asked as it begins, in the place of the lift for the
    /// line that is over, and asked on. True with the ask that begins it. It doesn't begin at a line
    /// that may well have been for somebody else; one that goes round already goes on. It says which
    /// line as soon as that is known: none while the newest is over and not judged, as it may be that one.
    pub fn thinks(
        &mut self,
        now_us: u64,
        clock_id: &str,
        thinks: bool,
        said: Option<&Said>,
        may: May,
    ) -> Option<(bool, ActRequest)> {
        if let Some(line) = said.and_then(|said| said.for_it.as_ref()) {
            self.line = Some(line.clone());
        }
        let to_others = said.is_some_and(|said| said.to_others);
        let unjudged = said.is_some_and(|said| said.unjudged);
        let line = self.line.as_deref().filter(|_| !unjudged);
        if !(thinks && may.answer && (self.thinking.is_some() || !to_others)) {
            self.thinking = None;
            return None;
        }
        let Some(ask) = &mut self.thinking else {
            self.named = None;
            let mut point = point(clock_id, now_us, said.and_then(|s| s.light.as_ref()));
            for_line(&mut point, line);
            let ask = self.thinking.insert(point);
            return Some((true, ask.clone()));
        };
        let lifted = (self.named.as_ref()).is_some_and(|lift| now_us < lift.at_us + LOOK_US);
        let named = ask.action.args.get("line").and_then(|line| line.as_str());
        let news = line.is_some() && line != named;
        if lifted || !news && now_us < ask.at_us + LOOK_US / 2 {
            return None;
        }
        ask.at_us = now_us;
        for_line(ask, line);
        Some((false, ask.clone()))
    }

    /// The lift for a call: at each first sign of the lamp's name, and as a line calls it that no
    /// sign came for; asked on while that line is named, and once it is over until it is judged. None begins then: they
    /// have said it all. At a touch that opens its ear too, for as long as it is
    /// open: nobody has said a word yet, and they see that it listens. What was said before the world was first heard is over.
    fn answers_a_call(
        &mut self,
        now_us: u64,
        clock_id: &str,
        said: &Said,
        may: bool,
        person: Option<&Light>,
    ) -> Option<ActRequest> {
        let newest = self.signed.replace(said.name);
        let sign = said
            .name
            .filter(|sign| newest.is_some_and(|last| last != Some(*sign)));
        let stays = said.over.as_deref();
        let stays = stays.filter(|line| self.called.as_deref() == Some(*line));
        let line = said.call.as_deref().or(stays);
        let its = line.or(said.line.as_deref());
        // What it thinks of is a line that is over. A new one, and an ear that a touch has opened, are shown once it has
        // thought: they count as answered only then.
        let thinks = self.thinking.is_some();
        let line = line.filter(|_| !thinks);
        let calls = line.filter(|line| self.called.as_deref() != Some(*line));
        let opens = !thinks && said.open.is_some() && self.opened != said.open;
        // A line said meanwhile, and not the one it thinks of, is what the ear was opened for.
        let had_its_line = its.is_some_and(|its| {
            self.called.as_deref() != Some(its) && self.line.as_deref() != Some(its)
        });
        if !thinks || had_its_line {
            self.opened = said.open;
        }
        if !thinks {
            self.called = line.map(str::to_owned);
        }
        // The hand itself is felt at once, as its name is heard at once.
        let felt = std::mem::replace(&mut self.felt, said.open);
        let touched = opens || said.open.is_some() && felt != said.open;
        let open = said.open.is_some() && !thinks;
        self.named = (self.named.take()).filter(|ask| may && now_us < ask.at_us + LOOK_US);
        if !may {
            return None;
        }
        if sign.is_some()
            && let Some(up) = &mut self.named
        {
            // Its name said again while the light is up is one ask, asked on, for the light it was: what it went from
            // may be gone, as a show that the call has ended.
            up.at_us = now_us;
            for_line(up, its);
            for_name(up, sign);
            self.lifted_at = Some(now_us);
            return Some(up.clone());
        }
        if self.named.is_none() && (sign.is_some() || calls.is_some() || touched) {
            let first = at_first();
            // From the light one sees: over another's the person's own would ask for what is there already.
            let shows = said.light.as_ref().or(person);
            let light = shows.unwrap_or(&first).answering_call(false);
            // What it was for is told later: a hand is no call, whatever they say after it.
            let called = sign.is_some() || calls.is_some();
            let cause = if called { CALLED } else { ActRequest::TOUCHED };
            let mut ask = lift(cause, &light, clock_id, now_us, LOOK_US);
            for_line(&mut ask, its);
            for_name(&mut ask, sign);
            self.named = Some(ask);
            self.lifted_at = Some(now_us);
            return self.named.clone();
        }
        let ask = self.named.as_mut().filter(|_| line.is_some() || open)?;
        if now_us < ask.at_us + LOOK_US / 2 {
            return None;
        }
        ask.at_us = now_us;
        for_line(ask, its);
        Some(ask.clone())
    }

    /// That it hears somebody, for as long as nobody knows whom their line is for: asked as the line begins, and again
    /// each time half of what was asked is over. Not over a light they put out.
    pub fn hears(
        &mut self,
        now_us: u64,
        clock_id: &str,
        said: Option<&Said>,
        may: bool,
    ) -> Option<ActRequest> {
        let first = at_first();
        let stands = said.map(|said| said.light.as_ref().unwrap_or(&first));
        let line = said.and_then(|said| said.hears.as_deref());
        let Some((line, light)) = line.zip(stands).filter(|(_, light)| may && light.on) else {
            self.hearing = None;
            return None;
        };
        match &mut self.hearing {
            Some((its, ask)) if its == line => {
                if now_us < ask.at_us + LOOK_US / 2 {
                    return None;
                }
                // Asked anew, or `pai-act` would pass it over after a stop said meanwhile.
                ask.at_us = now_us;
                Some(ask.clone())
            }
            hearing => {
                let mut ask = lift(ActRequest::HEARS, light, clock_id, now_us, LOOK_US);
                for_line(&mut ask, Some(line));
                *hearing = Some((line.to_owned(), ask.clone()));
                Some(ask)
            }
        }
    }

    /// Read each arrival once. The world already holds a face through a blink
    /// or a change of camera id. Never replay its history on start or after a gap.
    pub fn presence(&mut self, view: Option<&WorldView>) -> Presence {
        let someone = view.and_then(|v| v.here).map(|here| here.someone);
        let history = view.and_then(|v| v.happened.as_ref());
        let previous = std::mem::replace(&mut self.through, history.map(|h| h.n));
        let joined = match (view, history, previous, view.and_then(|v| v.here)) {
            (Some(view), Some(history), Some(n), Some(here))
                if history.n > n && view.people.len() > 1 =>
            {
                history
                    .entries
                    .iter()
                    .rev()
                    .take_while(|e| e.n > n)
                    .filter(|e| e.kind == WorldEventKind::FaceCame)
                    .any(|event| {
                        // Count from when the face came into view, not when
                        // the event reached us. Did we last see this reader
                        // after the room filled? Compare whole seconds like away_s.
                        let stay_s = event.since_us.saturating_sub(here.since_us) / 1_000_000;
                        view.people.iter().any(|p| {
                            event.r#ref.as_ref() == Some(&p.track)
                                && p.away_s.is_none_or(|away| u64::from(away) >= stay_s)
                        })
                    })
            }
            _ => false,
        };
        Presence { someone, joined }
    }

    /// The request to publish at `now_us`, if one is due. `said` is what the
    /// lamp hears someone say to it now, `None` with no world; `presence` is
    /// the current room and who joined; `faces` is the newest, with when it
    /// was read; `confident` is the least a detection must be to count.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        now_us: u64,
        clock_id: &str,
        said: Option<&Said>,
        presence: Presence,
        faces: Option<(u64, &Faces)>,
        confident: f32,
        May { answer, lift: may }: May,
        person: Option<&Light>,
    ) -> Option<(Why, ActRequest)> {
        // First, and alone in its tick: the rest is as due in the next one.
        if let Some(said) = said
            && let Some(ask) = self.answers_a_call(now_us, clock_id, said, answer, person)
        {
            return Some((Why::Called, ask));
        }
        let Presence { someone, joined } = presence;
        let arrived = someone == Some(true)
            && (self.someone == Some(false) || self.someone == Some(true) && joined);
        self.someone = someone;
        if someone == Some(false) {
            // They left: the next stay's looks start from the shortest rest.
            self.lifts = 0;
        }
        let fresh = faces.filter(|(at, _)| now_us.saturating_sub(*at) <= FACES_STALE_US);
        let looking = fresh.is_some_and(|(_, faces)| {
            faces
                .faces
                .iter()
                .any(|face| face.confidence >= confident && looks(face))
        });
        if looking {
            if self.looking_since.is_none() {
                self.looking_since = Some(now_us);
                self.turned_back = self
                    .away_since
                    .is_some_and(|since| now_us.saturating_sub(since) >= AWAY_US);
            }
            self.away_since = None;
        } else if fresh.is_some() {
            self.looking_since = None;
            self.turned_back = false;
            self.away_since.get_or_insert(now_us);
        }
        // A call's line has its lift above. While one is said that may be for it, that it hears them is this stay's answer
        // to a look, and takes the place of any other lift.
        let line = said
            .filter(|said| may && said.call.is_none())
            .and_then(|said| said.line.as_deref());
        if line != self.line_said.as_deref() {
            self.line_said = line.map(str::to_owned);
            if line.is_some() {
                self.lit_until = None;
                self.lifted_at = Some(now_us);
            }
        }
        if line.is_some() {
            return None;
        }
        if self.lit_until.is_some_and(|until| now_us < until) {
            return None;
        }
        self.lit_until = None;
        let look_due = self.turned_back
            && self
                .looking_since
                .is_some_and(|since| now_us.saturating_sub(since) >= LOOKED_US);
        let rest = LOOK_REST_US
            .saturating_mul(1 << self.lifts.saturating_sub(1).min(8))
            .min(LOOK_REST_MOST_US);
        let rested = self
            .lifted_at
            .is_none_or(|at| now_us.saturating_sub(at) >= rest);
        if look_due && !rested {
            // Too soon after the last lift: this look is passed over, never
            // answered later while it lasts.
            self.turned_back = false;
        }
        let looked = look_due && rested;
        // Not in the middle of a talk, and not to an empty room: it is seen as they come.
        let waits = said.filter(|said| !said.talks).and_then(|said| said.waits);
        let begins = may && someone != Some(false) && waits.is_some() && waits != self.waited;
        let (why, lasts) = if arrived {
            (Why::Arrival, ARRIVAL_US)
        } else if looked {
            (Why::Look, LOOK_US)
        } else if begins {
            (Why::Waits, ARC_US)
        } else {
            return None;
        };
        // Seen now, it is spent whether or not it could be shown: it is never
        // shown late, and the look under way has had its answer.
        self.turned_back = false;
        self.lifted_at = Some(now_us);
        self.lifts = self.lifts.saturating_add(1);
        if !may {
            return None;
        }
        // The person's light, or, before anyone set one, the light a new
        // lamp's ring rests in.
        let first = at_first();
        let person = person.unwrap_or(&first);
        if waits.is_some() {
            self.waited = waits;
            let ask = arc(person, clock_id, now_us)?;
            self.lit_until = Some(now_us + ARC_US);
            return Some((why, ask));
        }
        let light = lifted(person)?;
        self.lit_until = Some(now_us + lasts);
        Some((why, lift(CAUSE, &light, clock_id, now_us, lasts)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::Face;
    use serde_json::json;

    fn room(someone: Option<bool>) -> Presence {
        Presence {
            someone,
            joined: false,
        }
    }

    const MS: u64 = 1_000;
    const S: u64 = 1_000_000;

    fn face(looking: Option<bool>, facing: Option<bool>) -> Face {
        let mut face: Face = serde_json::from_str(
            r#"{"id":"f1","xmin":0.4,"ymin":0.3,"xmax":0.6,"ymax":0.6,"confidence":0.9}"#,
        )
        .unwrap();
        face.looking = looking;
        face.facing = facing;
        face
    }

    fn all(may: bool) -> May {
        May {
            answer: may,
            lift: may,
        }
    }

    /// A line that may be for the lamp, with no name in it.
    fn line_said(line: &str) -> Said {
        Said {
            line: Some(line.to_owned()),
            ..Said::default()
        }
    }

    /// `said` over `[from, to)` in steps of 20 ms, over `person`: each ask, with when.
    fn named(
        notice: &mut Notice,
        (from, to): (u64, u64),
        said: &Said,
        person: &Light,
    ) -> Vec<(u64, Why, ActRequest)> {
        (from..to)
            .step_by(20_000)
            .filter_map(|now| {
                let ask = notice.step(
                    now,
                    "boot",
                    Some(said),
                    room(None),
                    None,
                    0.5,
                    all(true),
                    Some(person),
                );
                ask.map(|(why, ask)| (now, why, ask))
            })
            .collect()
    }

    /// The ring dips from where it stands, and comes back by itself. Not over a light somebody put out, nor held.
    #[test]
    fn the_ring_dips_for_a_moment_at_a_sudden_sound() {
        let may = May {
            answer: true,
            lift: true,
        };
        for (level, dips_to) in [(5, 3), (3, 1), (2, 1), (1, 2)] {
            let light = Light::new(true, "blue", level).unwrap();
            let ask = at_a_sound(S, "boot", may, Some(&light)).unwrap();
            ask.check().unwrap();
            assert_eq!(ask.cause.as_deref(), Some(ActRequest::STARTLED));
            assert_eq!(ask.action.what, "blue");
            assert_eq!(ask.action.args["level"], dips_to);
            assert_eq!(ask.action.args["lasts_ms"], 300);
            assert!(!ask.answers_a_call(), "anybody's light goes before it");
        }
        let out = Light::new(false, "blue", 3).unwrap();
        assert_eq!(at_a_sound(S, "boot", may, Some(&out)), None);
        let light = Light::new(true, "blue", 3).unwrap();
        assert_eq!(at_a_sound(S, "boot", May::default(), Some(&light)), None);
    }

    /// Work begins to wait for them: one arc in their colour, once the lamp has said its words. Then the ring rests, and has the
    /// arc again when they turn to it or come back, until they answer. Another question is seen anew.
    #[test]
    fn work_that_waits_for_them_is_seen_as_it_begins_and_when_they_look() {
        let person = Light::new(true, "green", 1).unwrap();
        let mut notice = Notice::default();
        let waits = |asks, talks| Said {
            waits: Some((7, asks)),
            talks,
            ..Said::default()
        };
        assert!(named(&mut notice, (0, S), &waits(Some(1), true), &person).is_empty());
        let asks = named(&mut notice, (S, 30 * S), &waits(Some(1), false), &person);
        let [(at, why, ask)] = &asks[..] else {
            panic!("{asks:?}");
        };
        assert_eq!(
            (*at, *why, ask.action.what.as_str()),
            (S, Why::Waits, "green")
        );
        assert_eq!(ask.action.args["level"], 2);
        assert_eq!(ask.action.args["pattern"]["kind"], "pulse");
        assert_eq!(ask.cause.as_deref(), Some(ActRequest::WAITS));
        ask.check().unwrap();
        // They look up from their page, and get it for an answer; and as they come back.
        let here = |someone, joined| Presence {
            someone: Some(someone),
            joined,
        };
        let mut step = |now, said: &Said, room, looks| {
            let faces = Faces {
                faces: vec![face(Some(looks), None)],
            };
            let faces = Some((now, &faces));
            notice.step(
                now,
                "boot",
                Some(said),
                room,
                faces,
                0.5,
                all(true),
                Some(&person),
            )
        };
        let still = waits(Some(1), false);
        for at in 30..36 {
            assert!(step(at * S, &still, here(true, false), false).is_none());
        }
        assert!(step(36 * S, &still, here(true, false), true).is_none());
        let (why, ask) = step(37 * S, &still, here(true, false), true).unwrap();
        assert_eq!(
            (why, &ask.action.args["pattern"]["kind"]),
            (Why::Look, &json!("pulse"))
        );
        assert!(step(50 * S, &still, here(false, false), false).is_none());
        let (why, ask) = step(60 * S, &still, here(true, false), false).unwrap();
        assert_eq!(
            (why, &ask.action.args["pattern"]["kind"]),
            (Why::Arrival, &json!("pulse"))
        );
        // Another question of the same work. Answered, a look has the plain lift again.
        let (why, _) = step(70 * S, &waits(Some(2), false), here(true, false), false).unwrap();
        assert_eq!(why, Why::Waits);
        assert!(step(80 * S, &Said::default(), here(false, false), false).is_none());
        let (_, ask) = step(90 * S, &Said::default(), here(true, false), false).unwrap();
        assert!(!ask.action.args.contains_key("pattern"));
        assert_eq!(ask.cause.as_deref(), Some(CAUSE));
    }

    /// Nothing of it over a light they put out, under a hold, or in an empty room; it is seen once that is over.
    #[test]
    fn work_that_waits_shows_over_no_light_put_out_and_under_no_hold() {
        let on = Light::new(true, "warm", 3).unwrap();
        let off = Light {
            on: false,
            ..on.clone()
        };
        let said = Said {
            waits: Some((7, None)),
            ..Said::default()
        };
        let mut notice = Notice::default();
        let mut step = |now, person: &Light, may, someone| {
            notice.step(
                now,
                "boot",
                Some(&said),
                room(someone),
                None,
                0.5,
                all(may),
                Some(person),
            )
        };
        assert!(step(S, &on, false, Some(true)).is_none(), "held");
        assert!(step(2 * S, &on, true, Some(false)).is_none(), "nobody");
        assert!(step(3 * S, &on, true, Some(true)).is_some(), "they come");
        assert!(step(9 * S, &on, true, Some(true)).is_none(), "seen");
        let mut notice = Notice::default();
        let asked = notice.step(
            S,
            "boot",
            Some(&said),
            room(None),
            None,
            0.5,
            all(true),
            Some(&off),
        );
        assert!(asked.is_none());
    }

    /// What the world says of work: only what waits for a person, and wasn't told to stop.
    #[test]
    fn only_work_that_waits_for_a_person_waits() {
        let work = |id: u64, more: serde_json::Value| {
            let mut one = json!({"id": id, "status": "started", "line_us": 5});
            let (one_of, more) = (
                one.as_object_mut().unwrap(),
                more.as_object().unwrap().clone(),
            );
            one_of.extend(more);
            serde_json::from_value::<TaskWork>(one).unwrap()
        };
        let of = |tasks: Option<Vec<TaskWork>>| {
            let mut lamp = json!({"doing": []});
            if let Some(tasks) = tasks {
                lamp["tasks"] = json!(tasks);
            }
            let view: WorldView = serde_json::from_value(json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1, "self": lamp
            }))
            .unwrap();
            Said::of(&view).waits
        };
        let person = || json!({"waits_for": "person", "asks": 4});
        assert_eq!(of(None), None);
        assert_eq!(
            of(Some(vec![
                work(1, json!({})),
                work(2, json!({"waits_for": "turn"}))
            ])),
            None
        );
        assert_eq!(
            of(Some(vec![work(3, person()), work(1, person())])),
            Some((3, Some(4)))
        );
        let mut stops = person();
        stops["stop_requested"] = json!(true);
        assert_eq!(of(Some(vec![work(3, stops)])), None);
        assert_eq!(of(Some(vec![work(3, json!({"status": "failed"}))])), None);
    }

    fn signed(at_us: u64) -> Said {
        Said {
            name: Some(at_us),
            ..Said::default()
        }
    }

    /// Somebody pats its head and says nothing yet: the ring lifts at once and stays so while its ear is open, one
    /// ask renewed. Then the light goes back by itself, and another touch is answered again.
    #[test]
    fn the_light_stays_lifted_while_a_touch_holds_its_ear_open() {
        let person = Light::new(true, "warm", 2).unwrap();
        let mut notice = Notice::default();
        assert!(named(&mut notice, (0, S), &Said::default(), &person).is_empty());
        let touched = |since_us| Said {
            open: Some(since_us),
            ..Said::default()
        };
        let asks = named(&mut notice, (S, 5 * S), &touched(S), &person);
        assert_eq!((asks[0].0, asks[0].1), (S, Why::Called), "at once");
        assert_eq!(asks[0].2.action.args["level"], 3);
        assert_eq!(asks[0].2.cause.as_deref(), Some(ActRequest::TOUCHED));
        assert!(asks[0].2.answers_a_call(), "it ranks as one");
        assert!(asks.iter().all(|(_, _, ask)| ask.id == asks[0].2.id));
        assert!(asks.windows(2).all(|two| two[1].0 - two[0].0 < LOOK_US));
        assert!(asks.last().unwrap().0 + LOOK_US > 5 * S, "to the end");
        assert!(named(&mut notice, (5 * S, 8 * S), &Said::default(), &person).is_empty());
        let again = named(
            &mut notice,
            (8 * S, 8 * S + 20 * MS),
            &touched(8 * S),
            &person,
        );
        assert_ne!(again[0].2.id, asks[0].2.id);
    }

    /// One tick of the planner's: that it thinks first, then the light for a call. What was asked, each with when.
    fn ticks(
        notice: &mut Notice,
        (from, to): (u64, u64),
        thinks: bool,
        said: &Said,
        person: &Light,
    ) -> Vec<(u64, &'static str, String)> {
        let mut lit = Vec::new();
        for now in (from..to).step_by(20_000) {
            let point = notice.thinks(now, "boot", thinks, Some(said), all(true));
            lit.extend(point.map(|(_, ask)| (now, "point", ask.id)));
            let lifts = named(notice, (now, now + 1), said, person);
            lit.extend(lifts.into_iter().map(|(at, _, ask)| (at, "lift", ask.id)));
        }
        lit
    }

    /// A hand on its head as it thinks is felt at once, as its name is, and then it thinks on. When it has thought, the
    /// ear is still open for whoever touched it, and that is seen too, to its end.
    #[test]
    fn a_touch_while_it_thinks_is_seen_at_once_and_after_it() {
        let person = Light::new(true, "warm", 2).unwrap();
        let mut notice = Notice::default();
        ticks(&mut notice, (0, S), true, &Said::default(), &person);
        let touched = Said {
            open: Some(S),
            ..Said::default()
        };
        let as_it_thinks = ticks(&mut notice, (S, 4 * S), true, &touched, &person);
        let lift = (as_it_thinks.iter()).position(|(_, what, _)| *what == "lift");
        let lift = lift.expect("it is felt");
        assert_eq!(as_it_thinks[lift].0, S, "at once");
        assert!(
            as_it_thinks[lift + 1..]
                .iter()
                .all(|(at, what, _)| *what == "point" && *at >= 2 * S),
            "then it thinks on: {as_it_thinks:?}"
        );
        let after = ticks(&mut notice, (4 * S, 9 * S), false, &touched, &person);
        assert_eq!((after[0].0, after[0].1), (4 * S, "lift"), "it listens");
        assert!(
            after
                .iter()
                .all(|(_, what, id)| *what == "lift" && *id == after[0].2)
        );
        assert!(after.last().unwrap().0 + LOOK_US > 9 * S, "to the end");
        assert!(
            ticks(
                &mut notice,
                (9 * S, 12 * S),
                false,
                &Said::default(),
                &person
            )
            .is_empty()
        );
    }

    /// Whoever saw that it listened sees so until their line is judged, under one ask and without a gap. No sign begins for
    /// a line that is over, and another line's sign doesn't go on for it.
    #[test]
    fn the_sign_that_it_listens_stays_until_the_line_is_judged() {
        let person = Light::new(true, "warm", 2).unwrap();
        let calls = |line: &str| Said {
            call: Some(line.into()),
            ..Said::default()
        };
        let over = |line: &str| Said {
            over: Some(line.into()),
            ..Said::default()
        };
        let mut notice = Notice::default();
        named(&mut notice, (0, S), &Said::default(), &person);
        let mut asks = named(&mut notice, (S, 3 * S), &calls("l-1"), &person);
        asks.extend(named(&mut notice, (3 * S, 6 * S), &over("l-1"), &person));
        assert!(asks.iter().all(|(_, _, ask)| ask.id == asks[0].2.id));
        assert!(asks.windows(2).all(|two| two[1].0 - two[0].0 < LOOK_US));
        assert!(asks.last().unwrap().0 > 5 * S);
        let judged = named(&mut notice, (6 * S, 9 * S), &Said::default(), &person);
        assert!(judged.is_empty(), "{judged:?}");
        let late = named(&mut notice, (9 * S, 12 * S), &over("l-1"), &person);
        assert!(late.is_empty(), "{late:?}");
        assert!(!named(&mut notice, (12 * S, 13 * S), &calls("l-2"), &person).is_empty());
        let another = named(&mut notice, (13 * S, 16 * S), &over("l-3"), &person);
        assert!(another.is_empty(), "{another:?}");
    }

    /// A line that is over waits for its verdict where it seems to be the lamp's or is of a talk, if it had words: by the
    /// turn and `pai-mind`'s verdict alone.
    #[test]
    fn a_line_that_is_over_waits_until_it_is_judged() {
        let of = |state: &str,
                  talk: bool,
                  words: Option<bool>,
                  verdict: Option<(&str, bool, bool, bool)>| {
            let mut turn = json!({"line": "now", "state": state, "since_us": 1});
            if let Some(words) = words {
                turn["words"] = json!(words);
            }
            let mut signals = json!({"turn": turn});
            if let Some((line, open, seems, settled)) = verdict {
                let mut called = json!({"open": open});
                if open {
                    called["why"] = json!("name");
                }
                signals["verdict"] = json!({"line": line, "called": called, "settled": settled,
                    "seems_for_it": seems, "waited_ms": 0, "at_us": 1});
            }
            let view: WorldView = serde_json::from_value(json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                "conversation_open": talk, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1, "signals": signals,
            }))
            .unwrap();
            Said::of(&view).over.is_some()
        };
        for state in ["speaking", "pausing", "resumed", "goes_on"] {
            assert!(!of(state, true, None, None), "{state}");
        }
        assert!(!of("ended", false, None, None), "in no talk");
        assert!(!of("ended", true, Some(false), None), "no words");
        for words in [None, Some(true)] {
            assert!(of("ended", true, words, None));
            assert!(of(
                "ended",
                true,
                words,
                Some(("before", true, false, true))
            ));
            assert!(of("ended", false, words, Some(("now", false, true, false))));
            for open in [false, true] {
                assert!(
                    !of("ended", true, words, Some(("now", open, false, true))),
                    "judged"
                );
            }
            assert!(
                !of("ended", true, words, Some(("now", true, false, false))),
                "it thinks of it"
            );
        }
    }

    /// The touch was seen and had its line. The ear stays open for the rest of its time, and the light doesn't come back
    /// for it over the answer.
    #[test]
    fn a_touch_that_had_its_line_is_not_shown_again_after_it() {
        let person = Light::new(true, "warm", 2).unwrap();
        let mut notice = Notice::default();
        ticks(&mut notice, (0, S), false, &Said::default(), &person);
        let mut said = Said {
            open: Some(S),
            ..Said::default()
        };
        assert!(!ticks(&mut notice, (S, 2 * S), false, &said, &person).is_empty());
        said.call = Some("l-1".into());
        assert!(!ticks(&mut notice, (2 * S, 3 * S), false, &said, &person).is_empty());
        said.call = None;
        said.for_it = Some("l-1".into());
        let thinks = ticks(&mut notice, (3 * S, 5 * S), true, &said, &person);
        assert!(thinks.iter().all(|(_, what, _)| *what == "point"));
        assert!(ticks(&mut notice, (5 * S, 9 * S), false, &said, &person).is_empty());
    }

    /// The touch and the whole of its line come while it thinks. When it has thought of both it answers, and the ear, open
    /// for the rest of its time, lights nothing over that.
    #[test]
    fn a_touch_that_had_its_line_while_it_thought_is_not_shown_after_it() {
        let person = Light::new(true, "warm", 2).unwrap();
        let mut notice = Notice::default();
        ticks(&mut notice, (0, S), true, &Said::default(), &person);
        let mut said = Said {
            open: Some(S),
            ..Said::default()
        };
        ticks(&mut notice, (S, 2 * S), true, &said, &person);
        said.line = Some("l-2".into());
        said.call = said.line.clone();
        ticks(&mut notice, (2 * S, 4 * S), true, &said, &person);
        (said.line, said.call) = (None, None);
        said.for_it = Some("l-2".into());
        ticks(&mut notice, (4 * S, 5 * S), true, &said, &person);
        assert!(ticks(&mut notice, (5 * S, 9 * S), false, &said, &person).is_empty());
    }

    /// Somebody goes on as it still thinks of what they said before: that the lamp hears this line is seen as soon as it
    /// thinks no more, while they are still saying it.
    #[test]
    fn a_line_begun_as_it_thinks_lifts_the_light_once_it_has_thought() {
        let person = Light::new(true, "warm", 2).unwrap();
        let mut notice = Notice::default();
        let mut said = line_said("l-1");
        said.call = said.line.clone();
        assert!(!ticks(&mut notice, (0, S), false, &said, &person).is_empty());
        said.for_it = said.line.clone();
        ticks(&mut notice, (S, 2 * S), true, &said, &person);
        said.line = Some("l-2".into());
        said.call = said.line.clone();
        let both = ticks(&mut notice, (2 * S, 2 * S + 40 * MS), true, &said, &person);
        assert!(both.iter().all(|(_, what, _)| *what == "point"));
        let hears = ticks(&mut notice, (2 * S + 40 * MS, 4 * S), false, &said, &person);
        assert_eq!((hears[0].0, hears[0].1), (2 * S + 40 * MS, "lift"));
        // The line it thought of may be named for a while yet, and lifts nothing.
        let mut notice = Notice::default();
        said.call = Some("l-1".into());
        ticks(&mut notice, (0, S), false, &said, &person);
        ticks(&mut notice, (S, 2 * S), true, &said, &person);
        assert!(ticks(&mut notice, (2 * S, 4 * S), false, &said, &person).is_empty());
    }

    /// A person looks up at a word like their name too, and not at every word.
    #[test]
    fn the_light_lifts_at_a_word_like_its_name_from_its_first_sign() {
        for (sure, rising, lifts) in [(84, true, false), (85, true, true), (96, false, true)] {
            let view: WorldView = serde_json::from_value(json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": true, "talking_to": "unknown", "voices_recent": 0,
                "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1, "focus": null,
                "signals": {"name": {"began_us": S, "at_us": 2 * S,
                    "sure_percent": sure, "rising": rising}},
            }))
            .unwrap();
            assert_eq!(Said::of(&view).name, lifts.then_some(2 * S), "{sure}");
        }
    }

    /// Over their white 5 an answer has marked a warm one, which shows still as they call again: asked from their own light,
    /// its lift would be that very warm light, and nobody would see it.
    #[test]
    fn its_name_lifts_the_light_that_shows() {
        let person = white(5);
        for shows in [Light::new(true, "warm", 5).unwrap(), white(2), white(5)] {
            let mut notice = Notice::default();
            named(&mut notice, (0, S), &Said::default(), &person);
            let said = Said {
                light: Some(shows.clone()),
                ..signed(S)
            };
            let asks = named(&mut notice, (S, 2 * S), &said, &person);
            let args = &asks[0].2.action.args;
            let lift = (asks[0].2.action.what.as_str(), args["level"].as_u64());
            assert_ne!(lift, (shows.colour.as_str(), Some(shows.level.into())));
            let wanted = shows.answering_call(false);
            assert_eq!(lift, (wanted.colour.as_str(), Some(wanted.level.into())));
        }
    }

    /// It is called in a light show: at the first sign the lift goes from the show's light, and by the time the name
    /// itself is there the show is over and their own light shows. It is one call, and one light.
    #[test]
    fn the_signs_of_one_call_are_one_light() {
        let person = Light::new(true, "warm", 3).unwrap();
        let mut notice = Notice::default();
        named(&mut notice, (0, S), &Said::default(), &person);
        let shows = |light: Light, at| Said {
            light: Some(light),
            ..signed(at)
        };
        let show = shows(Light::new(true, "blue", 3).unwrap(), S);
        let mut asks = named(&mut notice, (S, S + 120 * MS), &show, &person);
        let own = shows(person.clone(), S + 120 * MS);
        asks.extend(named(
            &mut notice,
            (S + 120 * MS, S + 400 * MS),
            &own,
            &person,
        ));
        assert_eq!(asks.len(), 2, "asked on at its name");
        // Each says which sign of the name it answers.
        let signs = [&asks[0], &asks[1]].map(|(.., ask)| ask.action.args["named_us"].as_u64());
        assert_eq!(signs, [Some(S), Some(S + 120 * MS)]);
        let of = |n: usize| {
            let action = &asks[n].2.action;
            (&asks[n].2.id, &action.what, &action.args["level"])
        };
        assert_eq!(of(0), of(1));
        // Called again once the light is down, it goes from what shows then.
        let again = shows(person.clone(), 9 * S);
        let later = named(&mut notice, (9 * S, 9 * S + 100 * MS), &again, &person);
        assert_eq!(later[0].2.action.what, "warm");
    }

    /// Its name lifts every light in the tick its first sign is there, the one they work by too, and
    /// at the top with a dip; one they put out comes on low. With no line it is over in
    /// a moment, and the same sign is not answered twice.
    #[test]
    fn its_name_lifts_every_light_at_its_first_sign() {
        for colour in Light::COLOURS {
            for level in 1..=Light::BRIGHTEST {
                let person = Light::new(true, colour, level).unwrap();
                let mut notice = Notice::default();
                assert!(named(&mut notice, (0, S), &Said::default(), &person).is_empty());
                let asks = named(&mut notice, (S, 9 * S), &signed(S - 5), &person);
                let [(at, Why::Called, ask)] = asks.as_slice() else {
                    panic!("{colour} {level}: {asks:?}");
                };
                ask.check().unwrap();
                assert!(ask.answers_a_call());
                assert_eq!((*at, ask.at_us), (S, S));
                assert_eq!(ask.action.args["lasts_ms"], LOOK_US / 1_000);
                let shown = (ask.action.what.as_str(), ask.action.args["level"].as_u64());
                let wanted = (
                    colour,
                    Some(if level == 5 { 3 } else { u64::from(level) + 1 }),
                );
                assert_eq!(shown, wanted, "{colour} {level}");
            }
        }
        let off = Light {
            on: false,
            ..white(4)
        };
        let mut notice = Notice::default();
        named(&mut notice, (0, S), &Said::default(), &off);
        let asks = named(&mut notice, (S, 4 * S), &signed(S), &off);
        assert_eq!(asks.len(), 1);
        assert_eq!(asks[0].2.action.what, at_first().colour);
        assert_eq!(asks[0].2.action.args["level"], at_first().level);
    }

    /// The name's first sign, then the line it calls: one lift under one id with no gap, for as long
    /// as the line is named. A sign that calls nothing is let go, and a line called with no sign is
    /// answered as it is called.
    #[test]
    fn a_line_called_by_name_keeps_the_light() {
        let person = Light::new(true, "blue", 4).unwrap();
        let mut notice = Notice::default();
        named(&mut notice, (0, S), &line_said("l-1"), &person);
        let mut said = line_said("l-1");
        said.name = Some(S);
        let mut asks = named(&mut notice, (S, S + 400 * MS), &said, &person);
        said.call = said.line.clone();
        asks.extend(named(&mut notice, (S + 400 * MS, 6 * S), &said, &person));
        asks.extend(named(&mut notice, (6 * S, 9 * S), &signed(S), &person));
        assert!(
            asks.iter()
                .all(|(_, why, ask)| *why == Why::Called && ask.id == asks[0].2.id)
        );
        for two in asks.windows(2) {
            assert!(two[1].0 < two[0].2.at_us + LOOK_US, "a gap: {two:?}");
        }
        let ends = asks.last().unwrap().2.at_us + LOOK_US;
        assert!((6 * S..=6 * S + LOOK_US).contains(&ends), "{ends}");

        let mut notice = Notice::default();
        let mut said = line_said("l-2");
        named(&mut notice, (0, S), &said, &person);
        said.name = Some(S);
        assert_eq!(named(&mut notice, (S, 9 * S), &said, &person).len(), 1);
        said.call = said.line.clone();
        let late = named(&mut notice, (9 * S, 10 * S), &said, &person);
        assert_eq!(late[0].0, 9 * S);
    }

    /// It thinks: the point goes round from the tick it does, in the place of the line's lift, with
    /// no gap, and is asked no more once it doesn't. A hold on the lamp's own light is not on it.
    #[test]
    fn the_point_goes_round_for_as_long_as_it_thinks() {
        let held = May {
            answer: true,
            lift: false,
        };
        let mut talk = line_said("l-1");
        talk.call = talk.line.clone();
        talk.for_it = talk.line.clone();
        let mut notice = Notice::default();
        let person = white(2);
        assert!(!named(&mut notice, (0, S), &talk, &person).is_empty());
        let mut asks = Vec::new();
        for now in (S..6 * S).step_by(20_000) {
            asks.extend(notice.thinks(now, "boot", now < 5 * S, Some(&talk), held));
            // Its line may be named for a while yet.
            assert!(
                named(&mut notice, (now, now + 1), &talk, &person).is_empty(),
                "{now}"
            );
        }
        assert!(asks[0].0 && asks[1..].iter().all(|(begins, _)| !begins));
        assert_eq!(asks[0].1.at_us, S);
        for (_, ask) in &asks {
            ask.check().unwrap();
            assert!(ask.answers_a_call() && ask.id == asks[0].1.id);
            assert_eq!(ask.action.args["pattern"]["kind"], "circle");
            assert_eq!(ask.action.args.get("line"), Some(&"l-1".into()));
        }
        for two in asks.windows(2) {
            assert!(two[1].1.at_us < two[0].1.at_us + LOOK_US, "a gap: {two:?}");
        }
        assert!(asks.last().unwrap().1.at_us < 5 * S);
    }

    /// It looks something up: after "let me look" the point goes on until what came is told, in the pauses of its voice. A
    /// line that wasn't for it changes nothing; another that was ends it, though the look goes on, and so does the look's end.
    #[test]
    fn the_point_goes_on_while_it_looks_something_up() {
        let asked = |line: &str, looks: &[&str]| Said {
            for_it: Some(line.to_owned()),
            looks: looks
                .iter()
                .map(|line| ((*line).to_owned(), None))
                .collect(),
            ..Said::default()
        };
        let mut notice = Notice::default();
        let mut now = 0;
        let mut points = |thinks: bool, said: &Said| {
            now += S;
            let mut shows = |at| {
                // As the planner: that it thinks, or its voice rests and it looks something up.
                let thinks = thinks || notice.looks_for_them(said, false);
                notice
                    .thinks(at, "boot", thinks, Some(said), all(true))
                    .is_some()
            };
            (now..now + S)
                .step_by(20_000)
                .filter(|at| shows(*at))
                .count()
        };
        let nobody = Said::default;
        assert!(points(true, &asked("l-1", &[])) > 0, "it thinks");
        assert_eq!(points(false, &asked("l-1", &[])), 0, "answered, no look");
        assert!(points(false, &asked("l-1", &["l-1"])) > 0, "it looks");
        let others = Said {
            looks: vec![("l-1".into(), None)],
            ..nobody()
        };
        assert!(points(false, &others) > 0, "a line for somebody else");
        assert_eq!(points(false, &asked("l-2", &["l-1"])), 0, "another line");
        assert!(
            points(false, &asked("l-3", &["l-1", "l-3"])) > 0,
            "its own look"
        );
        assert_eq!(points(false, &nobody()), 0, "what came is told");
    }

    /// What came is told, and the look still stands for a moment after the last word: the point doesn't come back. While its
    /// telling only waits for its turn the point goes on, and another look is a new one.
    #[test]
    fn the_point_does_not_come_back_once_what_came_is_told() {
        let looks = |ask: Option<&str>| Said {
            for_it: Some("l-1".into()),
            looks: vec![("l-1".into(), ask.map(str::to_owned))],
            ..Said::default()
        };
        let mut notice = Notice::default();
        assert!(notice.looks_for_them(&looks(None), true), "let me look");
        assert!(notice.looks_for_them(&looks(None), false));
        assert!(
            notice.looks_for_them(&looks(Some("found-1")), false),
            "its turn is to come"
        );
        assert!(
            !notice.looks_for_them(&looks(Some("found-1")), true),
            "it is told"
        );
        assert!(
            !notice.looks_for_them(&looks(Some("found-1")), false),
            "and over"
        );
        assert!(notice.looks_for_them(&looks(None), false), "another look");
        assert!(notice.looks_for_them(&looks(Some("found-2")), false));
    }

    /// Called again as it thinks, the ring lifts for it at once, and then thinks on.
    #[test]
    fn a_call_while_it_thinks_is_answered_first() {
        let mut notice = Notice::default();
        let person = white(2);
        named(&mut notice, (0, S), &Said::default(), &person);
        let mut lit = Vec::new();
        for now in (S..5 * S).step_by(20_000) {
            let said = if now < 2 * S {
                Said::default()
            } else {
                signed(2 * S)
            };
            let points = notice.thinks(now, "boot", true, Some(&said), all(true));
            lit.extend(points.map(|(_, ask)| (now, ask.id)));
            let lifts = named(&mut notice, (now, now + 1), &said, &person);
            lit.extend(lifts.into_iter().map(|(at, _, ask)| (at, ask.id)));
        }
        let point = lit[0].1.clone();
        let lift = lit.iter().position(|(_, id)| *id != point).unwrap();
        assert_eq!(lit[lift].0, 2 * S);
        assert_eq!(lit[lift + 1], (3 * S, point.clone()));
        assert!(lit[lift + 1..].iter().all(|(_, id)| *id == point));
    }

    /// A call is a line of its own: with nobody in view (`focus` null) it is one by its name and in
    /// an open talk, until it ends. Two people who talk to each other after the lamp's answer call
    /// nobody, also while the window after its words is open; its name calls it among them too.
    #[test]
    fn a_call_needs_no_face_and_no_call_is_one_to_somebody_else() {
        let said = |open: bool, others: bool, why: Option<&str>, state: &str| {
            let judged = if others {
                json!({"open": false})
            } else {
                json!({"open": true, "why": "for_me"})
            };
            let mut view = json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": true, "talking_to": "unknown", "voices_recent": 0,
                "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                "conversation_open": open, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1, "focus": null,
                "happened": {"n": 1, "entries": [{"n": 1, "kind": "heard", "at_us": 1, "since_us": 1,
                    "ref": "l1", "to_the_lamp": !others,
                    "heard": {"words": "Did you feed the cat?", "faced": false, "called": judged}}]},
                "signals": {"turn": {"line": "now", "state": state, "since_us": 1}},
            });
            if state != "ended" {
                view["turn"] = json!({"state": state, "since_us": 1, "of_a_talk": open});
            }
            if let Some(why) = why {
                view["signals"]["verdict"] = json!({"line": "now", "waited_ms": 0, "at_us": 1,
                    "called": {"open": true, "why": why}});
            }
            let view: WorldView = serde_json::from_value(view).unwrap();
            view.check().unwrap();
            let said = Said::of(&view);
            assert_eq!(said.line, None);
            said
        };
        let calls = |open: bool, others: bool, why: Option<&str>, state: &str| {
            said(open, others, why, state).call.as_deref() == Some("now")
        };
        for state in ["speaking", "pausing", "resumed"] {
            assert!(calls(true, false, None, state), "an open talk");
            for (open, others) in [(true, true), (false, true), (false, false)] {
                assert!(calls(open, others, Some("name"), state), "its name");
                assert!(!calls(open, others, None, state), "{open} {others}");
            }
            assert!(!calls(true, true, Some("window"), state), "to each other");
        }
        assert!(!calls(true, false, Some("name"), "ended"));
        // Two began in the same moment. The turn is the newer line's; the call is the one the verdict names, until that
        // is settled, and never the other for the talk that this call has opened.
        for (settled, of) in [(false, Some("hers")), (true, None)] {
            let mut view = serde_json::to_value(company(1, "one", "arrived")).unwrap();
            view["conversation_open"] = json!(true);
            view["turn"] = json!({"state": "speaking", "since_us": 1});
            view["signals"] = json!({"turn": {"line": "his", "state": "speaking", "since_us": 1},
                "verdict": {"line": "hers", "waited_ms": 0, "at_us": 1, "settled": settled,
                    "called": {"open": true, "why": "name"}}});
            let view: WorldView = serde_json::from_value(view).unwrap();
            assert_eq!(Said::of(&view).call.as_deref(), of);
        }
        // One that only seems for the lamp so far has the light as well, also among people who talk to each other,
        // and until it is settled: that it was for somebody else ends it.
        for (seems, state, lit) in [
            (true, "speaking", true),
            (true, "pausing", true),
            (false, "speaking", false),
        ] {
            let mut view = json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": true, "talking_to": "unknown", "voices_recent": 0,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1,
                "signals": {"turn": {"line": "now", "state": state, "since_us": 1},
                    "verdict": {"line": "now", "waited_ms": 0, "at_us": 1, "called": {"open": false}}},
            });
            let verdict = &mut view["signals"]["verdict"];
            verdict[if seems { "seems_for_it" } else { "settled" }] = json!(true);
            let view: WorldView = serde_json::from_value(view).unwrap();
            view.check().unwrap();
            let said = Said::of(&view);
            assert_eq!(said.call.is_some(), lit, "{seems} {state}");
            assert_eq!(said.for_it, None, "it thinks of nothing yet");
        }
        // Which it thinks of, once that is judged: over or not, by its name, a hand or its words.
        for state in ["speaking", "ended"] {
            for (why, of) in [
                (None, None),
                (Some("name"), Some("now")),
                (Some("for_me"), Some("now")),
            ] {
                let said = said(false, true, why, state);
                assert_eq!(said.for_it.as_deref(), of, "{why:?} {state}");
                assert_eq!(said.unjudged, state == "ended" && why.is_none());
            }
        }
        // What it may think of: any line but one that follows a line to somebody else, till it is judged.
        for (others, why, state, to_others) in [
            (true, None, "ended", true),
            (true, None, "speaking", false),
            (true, Some("window"), "ended", false),
            (true, Some("name"), "ended", false),
            (false, None, "ended", false),
        ] {
            assert_eq!(
                said(true, others, why, state).to_others,
                to_others,
                "{why:?} {state}"
            );
        }
    }

    /// The voice says it thinks of a line two people said to each other: no point for that. One that
    /// goes round for an answer they wait for goes on, whatever they say meanwhile.
    #[test]
    fn no_point_begins_at_a_line_to_somebody_else() {
        let mut notice = Notice::default();
        let mut thinks = |now: u64, thinks: bool, to_others: bool| {
            let said = Said {
                to_others,
                ..Said::default()
            };
            (notice.thinks(now, "boot", thinks, Some(&said), all(true))).map(|(begins, _)| begins)
        };
        assert_eq!(thinks(S, true, true), None);
        assert_eq!(
            thinks(2 * S, true, false),
            Some(true),
            "judged: it was for the lamp"
        );
        assert_eq!(thinks(3 * S, true, true), Some(false), "it is still owed");
        assert_eq!(thinks(4 * S, false, true), None);
        assert_eq!(thinks(5 * S, true, true), None);
    }

    /// The point says which line it goes round for, by the verdict: also when that comes after the
    /// line's end, and never the line before, which was answered or was for somebody else.
    #[test]
    fn the_point_names_the_line_it_goes_round_for() {
        let judged = |line: Option<&str>, unjudged: bool| Said {
            for_it: line.map(str::to_owned),
            unjudged,
            ..Said::default()
        };
        let mut notice = Notice::default();
        let mut thinks = |now: u64, thinks: bool, said: &Said| {
            let ask = notice.thinks(now, "boot", thinks, Some(said), all(true));
            ask.map(|(begins, ask)| {
                let line = ask.action.args.get("line").cloned();
                (begins, line.map(|line| line.as_str().unwrap().to_owned()))
            })
        };
        let of = |line: &str| Some(line.to_owned());
        assert_eq!(
            thinks(S, true, &judged(of("l-1").as_deref(), false)),
            Some((true, of("l-1")))
        );
        assert_eq!(
            thinks(2 * S, false, &judged(Some("l-1"), false)),
            None,
            "answered"
        );
        // The next was said to somebody in the room, and it says nothing to it: l-2, "not for me".
        assert_eq!(thinks(3 * S, false, &judged(None, false)), None);
        // `voice/state` may be here before the world tells of the verdict: no name, sooner than a wrong one.
        let before = judged(Some("l-1"), true);
        assert_eq!(thinks(4 * S, true, &before), Some((true, None)));
        assert_eq!(thinks(4 * S + 20_000, true, &before), None);
        let after = judged(Some("l-3"), false);
        assert_eq!(
            thinks(4 * S + 40_000, true, &after),
            Some((false, of("l-3"))),
            "at once"
        );
        assert_eq!(thinks(4 * S + 60_000, true, &after), None);
        // Two people talk on while it thinks: it is still the line it owes an answer.
        assert_eq!(
            thinks(5 * S, true, &judged(None, true)),
            Some((false, of("l-3")))
        );
        assert_eq!(
            thinks(6 * S, true, &judged(None, false)),
            Some((false, of("l-3")))
        );
        // Another for it, before the first is answered.
        assert_eq!(
            thinks(6 * S + 20_000, true, &judged(Some("l-4"), false)),
            Some((false, of("l-4")))
        );
    }

    /// The gate holds the lamp's own light, as after a stop: a call is answered, by its name and in
    /// an open talk, and nothing else lifts.
    #[test]
    fn a_hold_on_its_own_light_keeps_no_call_from_its_answer() {
        let held = May {
            answer: true,
            lift: false,
        };
        let mut talk = line_said("l-1");
        talk.call = talk.line.clone();
        for (said, lifts) in [(signed(S), true), (talk, true), (line_said("l-1"), false)] {
            let mut notice = Notice::default();
            let mut step = |now: u64, said: &Said| {
                let person = white(2);
                notice.step(
                    now,
                    "boot",
                    Some(said),
                    room(Some(true)),
                    None,
                    0.5,
                    held,
                    Some(&person),
                )
            };
            assert!(step(0, &Said::default()).is_none());
            assert_eq!(step(S, &said).is_some(), lifts, "{said:?}");
        }
    }

    /// A sign from before the world was first heard is over, and so is one that came while nothing
    /// might be asked.
    #[test]
    fn a_name_is_never_answered_late() {
        let person = white(4);
        let mut notice = Notice::default();
        assert!(named(&mut notice, (S, 3 * S), &signed(1), &person).is_empty());
        let held = signed(3 * S);
        let step = notice.step(
            3 * S,
            "boot",
            Some(&held),
            room(None),
            None,
            0.5,
            all(false),
            Some(&person),
        );
        assert!(step.is_none());
        assert!(named(&mut notice, (3 * S + 20 * MS, 5 * S), &held, &person).is_empty());
        assert_eq!(
            named(&mut notice, (5 * S, 6 * S), &signed(5 * S), &person).len(),
            1
        );
    }

    fn seen(faces: Vec<Face>) -> Faces {
        Faces { faces }
    }

    fn white(level: u8) -> Light {
        Light::new(true, "white", level).unwrap()
    }

    /// Steps of 20 ms over `[from, to)`, presence said as `someone`, the eyes
    /// reporting `faces` every 250 ms: each ask, with when it was made.
    #[allow(clippy::too_many_arguments)]
    fn run(
        notice: &mut Notice,
        from: u64,
        to: u64,
        someone: Option<bool>,
        faces: &Faces,
        may: bool,
        person: &Light,
    ) -> Vec<(u64, Why, ActRequest)> {
        let mut read_at = from;
        (from..to)
            .step_by(20_000)
            .filter_map(|now| {
                if now >= read_at + 250 * MS {
                    read_at = now;
                }
                notice
                    .step(
                        now,
                        "boot",
                        None,
                        room(someone),
                        Some((read_at, faces)),
                        0.5,
                        all(may),
                        Some(person),
                    )
                    .map(|(why, ask)| (now, why, ask))
            })
            .collect()
    }

    /// Somebody says a line whose name was missed: the sign is asked in that tick, and on without a gap under one id, until
    /// it is known whom the line is for. Not over a light they put out, nor while the gate holds the lamp's own.
    #[test]
    fn it_shows_that_it_hears_a_line_until_it_is_known_whom_it_is_for() {
        let run = |light: &Light, may: bool| {
            let mut notice = Notice::default();
            let mut asks = Vec::new();
            for now in (0..12 * S).step_by(20_000) {
                let line = match now {
                    t if (2 * S..6 * S).contains(&t) => Some("l-1"),
                    t if (8 * S..9 * S).contains(&t) => Some("l-2"),
                    _ => None,
                };
                let said = Said {
                    hears: line.map(str::to_owned),
                    light: Some(light.clone()),
                    ..Said::default()
                };
                asks.extend(notice.hears(now, "boot", Some(&said), may));
            }
            asks
        };
        let off = Light {
            on: false,
            ..white(1)
        };
        assert!(run(&off, true).is_empty());
        assert!(run(&white(3), false).is_empty());
        for level in 1..=Light::BRIGHTEST {
            let asks = run(&white(level), true);
            let (first, second): (Vec<_>, Vec<_>) = asks.iter().partition(|ask| ask.at_us < 7 * S);
            for (asks, line, from, to) in
                [(first, "l-1", 2 * S, 6 * S), (second, "l-2", 8 * S, 9 * S)]
            {
                assert_eq!(asks[0].at_us, from);
                for ask in &asks {
                    ask.check().unwrap();
                    assert!(!ask.answers_a_call());
                    assert_eq!(ask.cause.as_deref(), Some(ActRequest::HEARS));
                    assert_eq!(
                        (&ask.id, &ask.action.args["line"]),
                        (&asks[0].id, &json!(line))
                    );
                    assert_eq!(ask.action.args["level"], level, "the light that stands");
                }
                for two in asks.windows(2) {
                    assert!(two[1].at_us < two[0].at_us + LOOK_US, "a gap: {two:?}");
                }
                let ends = asks.last().unwrap().at_us + LOOK_US;
                assert!((to..=to + LOOK_US).contains(&ends), "{ends}");
            }
        }
    }

    /// A line is heard, listened to, or neither, and never two of them: by the turn and `pai-mind`'s verdict alone, whoever
    /// says it, and whomever the line before was for.
    #[test]
    fn a_line_is_heard_until_it_is_known_and_listened_to_until_it_is_judged() {
        let of = |state: &str,
                  talk: bool,
                  words: Option<bool>,
                  verdict: Option<serde_json::Value>| {
            let mut turn = json!({"line": "now", "state": state, "since_us": 1});
            if let Some(words) = words {
                turn["words"] = json!(words);
            }
            let mut signals = json!({"turn": turn});
            if let Some(verdict) = verdict {
                signals["verdict"] = verdict;
            }
            let view: WorldView = serde_json::from_value(json!({
                    "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                    "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                    "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                    "conversation_open": talk, "window_left_ms": 0, "tasks_running": 0,
                    "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                    "at_ms": 1, "seq": 1, "signals": signals,
                "turn": (state != "ended").then(|| json!({"state": state, "since_us": 1, "of_a_talk": talk})),
                }))
                .unwrap();
            let said = Said::of(&view);
            let listens = said.call.is_some() || said.over.is_some();
            assert!(!(said.hears.is_some() && listens));
            (said.hears.is_some(), listens)
        };
        let (hears, listens, neither) = ((true, false), (false, true), (false, false));
        let verdict = |line: &str, open: bool, settled: bool| {
            let mut called = json!({"open": open});
            if open {
                called["why"] = json!("name");
            }
            Some(
                json!({"line": line, "called": called, "settled": settled, "waited_ms": 0, "at_us": 1}),
            )
        };
        for state in ["speaking", "pausing", "resumed"] {
            assert_eq!(of(state, false, None, None), hears, "{state}");
            assert_eq!(
                of(state, false, None, verdict("before", false, true)),
                hears
            );
            assert_eq!(of(state, false, None, verdict("now", false, false)), hears);
            assert_eq!(of(state, false, None, verdict("now", true, false)), listens);
            assert_eq!(of(state, false, None, verdict("now", true, true)), listens);
            assert_eq!(of(state, false, None, verdict("now", false, true)), neither);
            assert_eq!(of(state, true, None, None), listens, "in a talk");
        }
        assert_eq!(
            of("goes_on", false, None, None),
            neither,
            "a radio beside it"
        );
        // It is over: heard no more, and listened to until it is judged, if it had words.
        assert_eq!(of("ended", false, None, None), neither);
        for words in [None, Some(true)] {
            assert_eq!(of("ended", true, words, None), listens);
            // It is thought of from its end on.
            assert_eq!(
                of("ended", true, words, verdict("now", true, false)),
                neither
            );
            let mut seems = verdict("now", false, false);
            seems.as_mut().unwrap()["seems_for_it"] = json!(true);
            assert_eq!(of("ended", false, words, seems), listens);
            assert_eq!(
                of("ended", true, words, verdict("now", true, true)),
                neither
            );
            assert_eq!(
                of("ended", true, words, verdict("now", false, true)),
                neither
            );
        }
        assert_eq!(of("ended", true, Some(false), None), neither);
    }

    /// While a line is said that may be for the lamp, no lift for a look or somebody who comes begins.
    #[test]
    fn a_line_that_may_be_for_it_takes_the_place_of_a_lift() {
        let mut notice = Notice::default();
        for now in (S..3 * S).step_by(20_000) {
            let said = line_said("l-1");
            let here = room(Some(now > 2 * S));
            let light = white(1);
            let ask = notice.step(
                now,
                "boot",
                Some(&said),
                here,
                None,
                0.5,
                all(true),
                Some(&light),
            );
            assert!(ask.is_none(), "{ask:?}");
        }
    }

    /// Two people talk: their next line is none that may be for the lamp, however long ago the last was, unless it is
    /// called or a conversation is open. A sound with no words changes nothing, and a line judged
    /// for the lamp, or none judged yet, has the next one lift again.
    #[test]
    fn a_line_after_one_to_somebody_else_may_be_for_it_only_when_called() {
        use serde_json::Value;
        let called = |open: bool| match open {
            true => json!({"open": true, "why": "for_me"}),
            false => json!({"open": false}),
        };
        let heard = |n: u64, words: Option<&str>, judged: Option<bool>| {
            let mut line = json!({"faced": false});
            if let Some(words) = words {
                line["words"] = json!(words);
            }
            if let Some(open) = judged {
                line["called"] = called(open);
            }
            json!({"n": n, "kind": "heard", "at_us": n, "since_us": n, "ref": format!("l{n}"),
                   "to_the_lamp": judged, "heard": line})
        };
        let judged = |n: u64, of: u64, open: bool| {
            json!({"n": n, "kind": "judged", "at_us": n, "since_us": n, "ref": format!("l{of}"),
                   "to_the_lamp": open, "judged": called(open)})
        };
        let lifts = |entries: Vec<Value>, conversation: bool, verdict: Option<(&str, bool)>| {
            let mut view = json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                "conversation_open": conversation, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1,
                "focus": {"track": "f1", "why": "heard", "line": "now"},
                "happened": {"n": entries.len(), "entries": entries},
            });
            if let Some((line, open)) = verdict {
                view["signals"] = json!({"verdict": {
                    "line": line, "called": called(open), "waited_ms": 0, "at_us": 1 }});
            }
            let view: WorldView = serde_json::from_value(view).unwrap();
            view.check().unwrap();
            line_for_it(&view) == Some("now")
        };
        let words = Some("Did you feed the cat?");
        for open in [false, true] {
            assert!(!lifts(vec![], open, None), "none judged yet");
            assert!(!lifts(vec![heard(1, words, None)], open, None));
        }
        let mut to_others = vec![heard(1, words, Some(true)), heard(2, words, Some(false))];
        for _ in 0..2 {
            assert!(!lifts(to_others.clone(), false, None));
            assert!(!lifts(to_others.clone(), false, Some(("l2", true))));
            assert!(lifts(to_others.clone(), false, Some(("now", true))));
            assert!(!lifts(to_others.clone(), true, None), "to each other");
            // Then a sound with no words, which is never for the lamp, nor for anybody.
            to_others = vec![
                heard(1, words, None),
                judged(2, 1, false),
                heard(3, None, None),
                judged(4, 3, false),
            ];
        }
        let sound = vec![heard(1, words, Some(true)), heard(2, None, Some(false))];
        assert!(lifts(sound, false, None));
        let to_it = vec![
            heard(1, words, None),
            judged(2, 1, false),
            heard(3, words, None),
            judged(4, 3, true),
        ];
        assert!(lifts(to_it, false, None));
        // A stop opens nothing and was for the lamp: whoever goes on after it isn't talking to others.
        let mut stop = vec![heard(1, words, None), judged(2, 1, false)];
        assert!(!lifts(stop.clone(), false, None));
        stop[1]["to_the_lamp"] = json!(true);
        assert!(lifts(stop, false, None));
    }

    /// A line that calls it with no name in it, as in a talk with it, shows from its first tick to its
    /// end, over every light: the ring has no other sign that the lamp listens.
    #[test]
    fn a_line_in_a_talk_is_seen_over_every_light() {
        let off = Light {
            on: false,
            ..white(3)
        };
        let lights = (1..=Light::BRIGHTEST).map(white).chain([off]);
        for person in lights {
            let mut notice = Notice::default();
            let mut said = line_said("l-1");
            said.call = said.line.clone();
            let asks = named(&mut notice, (S, 4 * S), &said, &person);
            let wanted = person.answering_call(false);
            assert_ne!(wanted, person);
            assert_eq!(asks[0].0, S);
            for (at, why, ask) in &asks {
                assert_eq!((*why, &ask.id), (Why::Called, &asks[0].2.id));
                assert_eq!(ask.action.what, wanted.colour, "{at}");
                assert_eq!(ask.action.args["level"], wanted.level);
            }
            for two in asks.windows(2) {
                assert!(two[1].0 < two[0].2.at_us + LOOK_US, "a gap: {two:?}");
            }
            said = Said::default();
            assert!(named(&mut notice, (4 * S, 6 * S), &said, &person).is_empty());
        }
    }

    /// Someone comes to the lamp: the ring lifts one level in the tick
    /// presence says so, with the ring's own quick ease, for a moment, and
    /// only once while they stay. Each ask is one the ring takes.
    #[test]
    fn an_arrival_lifts_the_light_at_once_and_once() {
        let mut notice = Notice::default();
        let person = white(3);
        let nobody = seen(vec![]);
        assert!(run(&mut notice, 0, 5 * S, Some(false), &nobody, true, &person).is_empty());
        let one = seen(vec![face(None, None)]);
        let asks = run(&mut notice, 5 * S, 60 * S, Some(true), &one, true, &person);
        assert_eq!(asks.len(), 1, "{asks:?}");
        let (at, why, ask) = &asks[0];
        assert_eq!((*at, *why), (5 * S, Why::Arrival));
        ask.check().unwrap();
        assert_eq!(ask.action.what, "white");
        assert_eq!(ask.action.args["level"], 4);
        assert!(!ask.action.args.contains_key("fade_ms"));
        assert_eq!(ask.at_us, 5 * S);
        assert_eq!(ask.action.args["lasts_ms"], ARRIVAL_US / 1_000);
        assert_eq!(ask.from, pai_msgs::ActFrom::Expression);
        assert_eq!(ask.cause.as_deref(), Some(CAUSE));
        // With an id, so the ring tells its outcome; a new one each lift.
        assert_eq!(ask.id, "notice-boot-5000000");
        assert_eq!(
            glow::ask_id(CAUSE, "3f2a9c1e-77b0-4d1a-9e2f-0c1d2e3f4a5b", 7),
            "notice-3f2a9c1e-7"
        );
        // Its own asker, never the glow's: the ring keeps one request per
        // asker, so the two would cut each other.
        assert_ne!(CAUSE, glow::CAUSE);
    }

    fn company(n: u64, which: &str, event: &str) -> WorldView {
        let view: WorldView = serde_json::from_value(json!({
            "people_in_view": 2, "known_in_view": 0, "facing_lamp": 2,
            "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
            "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
            "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
            "at_ms": 1, "seq": n, "here": {"someone": true, "since_us": 1},
            "people": [
                {"track":"one","known":false,"near":true,"facing":true,"speaking":false,"here_s":8},
                {"track":"two","known":false,"near":true,"facing":true,"speaking":false,"here_s":0}
            ],
            "happened": {"n": n, "entries": [{"n": n, "kind": event, "at_us": n, "since_us": n, "ref": which}]}
        })).unwrap();
        view.check().unwrap();
        view
    }

    #[test]
    fn a_person_joining_the_first_gets_one_lift_even_if_both_faces_look() {
        let mut notice = Notice::default();
        let first = company(1, "one", "face_came");
        let second = company(2, "two", "face_came");
        let mut look = |now, view: &WorldView| {
            let here = notice.presence(Some(view));
            notice.step(
                now,
                "boot",
                None,
                here,
                None,
                0.5,
                all(true),
                Some(&white(2)),
            )
        };
        // Both can already be in the picture before the world confirms the arrival.
        assert!(look(S, &first).is_none());
        let (why, ask) = look(2 * S, &second).unwrap();
        assert_eq!(why, Why::Arrival);
        assert_eq!(ask.action.args["level"], 3);
        assert_eq!(ask.action.args["lasts_ms"], ARRIVAL_US / 1_000);
        ask.check().unwrap();
        assert!(look(5 * S, &second).is_none());
        assert!(look(6 * S, &company(3, "two", "known")).is_none());
        assert!(look(7 * S, &company(4, "gone", "face_came")).is_none());
    }

    #[test]
    fn a_known_reader_looking_up_after_seventy_seconds_is_still_here() {
        let mut notice = Notice::default();
        let first = company(1, "one", "face_came");
        let mut look = |view: &WorldView| {
            let presence = notice.presence(Some(view));
            notice.step(
                view.state.at_ms * 1_000,
                "boot",
                None,
                presence,
                None,
                0.5,
                all(true),
                Some(&white(2)),
            )
        };
        assert!(look(&first).is_none());
        // The room filled at 1 s. Last seen at 11 s, the reader looks up at 81 s.
        let return_of = |n, away| {
            let mut view = company(n, "two", "face_came");
            view.here.as_mut().unwrap().since_us = S;
            view.people[1].away_s = Some(away);
            view.people[1].person = Some("p-0000000000000001".into());
            view.state.at_ms = 82_000;
            let event = &mut view.happened.as_mut().unwrap().entries[0];
            event.at_us = 82 * S;
            event.since_us = 81 * S;
            view.check().unwrap();
            view
        };
        assert!(look(&return_of(2, 70)).is_none());
        // Someone last seen before this stay gets the arrival once.
        let visitor = return_of(3, 81);
        assert_eq!(look(&visitor).unwrap().0, Why::Arrival);
        assert!(look(&visitor).is_none());
    }

    #[test]
    fn past_faces_and_a_lift_the_gate_held_are_not_shown_later() {
        let mut notice = Notice::default();
        let mut look = |now, view: Option<&WorldView>, may| {
            let here = notice.presence(view);
            notice.step(
                now,
                "boot",
                None,
                here,
                None,
                0.5,
                all(may),
                Some(&white(2)),
            )
        };
        let old = company(6, "two", "face_came");
        assert!(look(S, Some(&old), true).is_none());
        assert!(look(2 * S, None, true).is_none());
        assert!(look(3 * S, Some(&company(7, "one", "face_came")), true).is_none());
        let back = company(1, "two", "face_came");
        assert!(look(4 * S, Some(&back), true).is_none());
        let new = company(2, "one", "face_came");
        assert!(look(5 * S, Some(&new), false).is_none());
        assert!(look(8 * S, Some(&new), true).is_none());
    }

    /// Presence holds a reader whose face drops: a face that comes and goes
    /// while presence stays is no arrival. Presence not known is none either;
    /// one who leaves and comes back is met again.
    #[test]
    fn a_single_face_returning_during_a_stay_is_not_an_arrival() {
        let mut notice = Notice::default();
        let person = white(2);
        let one = seen(vec![face(None, None)]);
        let nobody = seen(vec![]);
        // Already there at the first word: no arrival.
        assert!(run(&mut notice, 0, S, Some(true), &one, true, &person).is_empty());
        // The face drops for 15 s while presence holds them, and comes back.
        assert!(run(&mut notice, S, 16 * S, Some(true), &nobody, true, &person).is_empty());
        assert!(run(&mut notice, 16 * S, 17 * S, Some(true), &one, true, &person).is_empty());
        // Not known, then someone: no arrival.
        assert!(run(&mut notice, 17 * S, 20 * S, None, &nobody, true, &person).is_empty());
        assert!(run(&mut notice, 20 * S, 21 * S, Some(true), &one, true, &person).is_empty());
        // They leave and come back.
        assert!(
            run(
                &mut notice,
                21 * S,
                40 * S,
                Some(false),
                &nobody,
                true,
                &person
            )
            .is_empty()
        );
        let back = run(&mut notice, 40 * S, 41 * S, Some(true), &one, true, &person);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].1, Why::Arrival);
    }

    /// A person already there who turns back to the lamp gets the light
    /// after a moment's look; one who keeps looking is answered once; a turn
    /// back after looking away is answered again, at most once in
    /// `LOOK_REST_US`.
    #[test]
    fn a_turn_back_to_the_lamp_gets_the_light() {
        let mut notice = Notice::default();
        let person = white(3);
        let away = seen(vec![face(Some(false), Some(false))]);
        let looking = seen(vec![face(Some(true), Some(false))]);
        // There before presence was first said, looking elsewhere: nothing.
        assert!(run(&mut notice, 0, 10 * S, Some(true), &away, true, &person).is_empty());
        let asks = run(
            &mut notice,
            10 * S,
            300 * S,
            Some(true),
            &looking,
            true,
            &person,
        );
        assert_eq!(asks.len(), 1, "{asks:?}");
        let (at, why, ask) = &asks[0];
        assert_eq!(*why, Why::Look);
        assert!(*at >= 10 * S + LOOKED_US && *at <= 10 * S + LOOKED_US + 300 * MS);
        assert_eq!(ask.at_us, *at);
        assert_eq!(ask.action.args["lasts_ms"], LOOK_US / 1_000);
        // A glance away and back is no turn back.
        assert!(
            run(
                &mut notice,
                300 * S,
                302 * S,
                Some(true),
                &away,
                true,
                &person
            )
            .is_empty()
        );
        assert!(
            run(
                &mut notice,
                302 * S,
                320 * S,
                Some(true),
                &looking,
                true,
                &person
            )
            .is_empty()
        );
        // Looking elsewhere for a while, then back: answered again.
        assert!(
            run(
                &mut notice,
                320 * S,
                330 * S,
                Some(true),
                &away,
                true,
                &person
            )
            .is_empty()
        );
        let again = run(
            &mut notice,
            330 * S,
            340 * S,
            Some(true),
            &looking,
            true,
            &person,
        );
        assert_eq!(again.iter().map(|a| a.1).collect::<Vec<_>>(), [Why::Look]);
        // Another turn back soon after: not within LOOK_REST_US of the last,
        // and not later in that same look either.
        assert!(
            run(
                &mut notice,
                340 * S,
                345 * S,
                Some(true),
                &away,
                true,
                &person
            )
            .is_empty()
        );
        assert!(
            run(
                &mut notice,
                345 * S,
                400 * S,
                Some(true),
                &looking,
                true,
                &person
            )
            .is_empty()
        );
        // A head turned to the lamp counts where the eyes weren't read.
        let mut notice = Notice::default();
        let facing = seen(vec![face(None, Some(true))]);
        run(&mut notice, 0, 10 * S, Some(true), &away, true, &person);
        let asks = run(
            &mut notice,
            10 * S,
            20 * S,
            Some(true),
            &facing,
            true,
            &person,
        );
        assert_eq!(asks.iter().map(|a| a.1).collect::<Vec<_>>(), [Why::Look]);
    }

    /// Someone at work, face down over the page, glancing up every 30 s for
    /// 10 minutes: answered a few times at first, then rarely, as the rest
    /// doubles (20 s, 40, 80, 160, then 300); never 20 times. Back after
    /// leaving, the rest starts short again.
    #[test]
    fn glances_up_from_work_are_answered_less_and_less() {
        let mut notice = Notice::default();
        let person = white(3);
        let nobody = seen(vec![]);
        let looking = seen(vec![face(Some(true), None)]);
        let mut lifts = Vec::new();
        for n in 0..20 {
            let at = n * 30 * S;
            run(
                &mut notice,
                at,
                at + 28 * S,
                Some(true),
                &nobody,
                true,
                &person,
            );
            lifts.extend(run(
                &mut notice,
                at + 28 * S,
                at + 30 * S,
                Some(true),
                &looking,
                true,
                &person,
            ));
        }
        let times: Vec<u64> = lifts.iter().map(|(at, _, _)| at / S).collect();
        assert_eq!(times.len(), 5, "{times:?}");
        assert!(lifts.iter().all(|(_, why, _)| *why == Why::Look));
        for pair in times.windows(2) {
            assert!(pair[1] - pair[0] >= 20, "{times:?}");
        }
        // They leave and come back: met, and their first look back after
        // 20 s answered again.
        run(
            &mut notice,
            600 * S,
            640 * S,
            Some(false),
            &nobody,
            true,
            &person,
        );
        let back = run(
            &mut notice,
            640 * S,
            650 * S,
            Some(true),
            &nobody,
            true,
            &person,
        );
        assert_eq!(back.iter().map(|a| a.1).collect::<Vec<_>>(), [Why::Arrival]);
        run(
            &mut notice,
            650 * S,
            668 * S,
            Some(true),
            &nobody,
            true,
            &person,
        );
        let look = run(
            &mut notice,
            668 * S,
            670 * S,
            Some(true),
            &looking,
            true,
            &person,
        );
        assert_eq!(look.iter().map(|a| a.1).collect::<Vec<_>>(), [Why::Look]);
    }

    /// The virtual lamp's `first-look`: they arrive, sit, look away and look
    /// back 25 s after the arrival. The arrival lifts, and so does the look.
    #[test]
    fn an_arrival_then_a_look_back_each_get_the_light() {
        let mut notice = Notice::default();
        let person = white(3);
        let nobody = seen(vec![]);
        let looking = seen(vec![face(Some(true), None)]);
        let away = seen(vec![face(Some(false), None)]);
        run(&mut notice, 0, 5 * S, Some(false), &nobody, true, &person);
        let came = run(
            &mut notice,
            5 * S,
            15 * S,
            Some(true),
            &looking,
            true,
            &person,
        );
        assert_eq!(came.iter().map(|a| a.1).collect::<Vec<_>>(), [Why::Arrival]);
        assert!(
            run(
                &mut notice,
                15 * S,
                30 * S,
                Some(true),
                &away,
                true,
                &person
            )
            .is_empty()
        );
        let back = run(
            &mut notice,
            30 * S,
            45 * S,
            Some(true),
            &looking,
            true,
            &person,
        );
        assert_eq!(back.len(), 1, "{back:?}");
        assert_eq!(back[0].1, Why::Look);
        assert!(back[0].0 <= 30 * S + LOOKED_US + 300 * MS);
    }

    /// A glance that doesn't stay is no look.
    #[test]
    fn a_passing_glance_is_no_look() {
        let mut notice = Notice::default();
        let person = white(3);
        let away = seen(vec![face(Some(false), None)]);
        let looking = seen(vec![face(Some(true), None)]);
        run(&mut notice, 0, 10 * S, Some(true), &away, true, &person);
        for start in [10, 12, 14] {
            let at = start * S;
            let glance = run(
                &mut notice,
                at,
                at + 400 * MS,
                Some(true),
                &looking,
                true,
                &person,
            );
            assert!(glance.is_empty());
            let after = run(
                &mut notice,
                at + 400 * MS,
                at + 2 * S,
                Some(true),
                &away,
                true,
                &person,
            );
            assert!(after.is_empty());
        }
    }

    /// Never over a light they put out, never while held, never late.
    #[test]
    fn it_keeps_the_persons_light_and_the_gate() {
        let one = seen(vec![face(Some(true), None)]);
        let nobody = seen(vec![]);
        let off = Light {
            on: false,
            ..white(3)
        };
        let mut notice = Notice::default();
        run(&mut notice, 0, S, Some(false), &nobody, true, &off);
        assert!(run(&mut notice, S, 70 * S, Some(true), &one, true, &off).is_empty());
        let mut notice = Notice::default();
        run(&mut notice, 0, S, Some(false), &nobody, false, &white(3));
        assert!(run(&mut notice, S, 30 * S, Some(true), &one, false, &white(3)).is_empty());
        // Let go of the hold with them still there: nothing shown late.
        assert!(
            run(
                &mut notice,
                30 * S,
                90 * S,
                Some(true),
                &one,
                true,
                &white(3)
            )
            .is_empty()
        );
        // Stale faces say nothing: no look once they've aged.
        let mut notice = Notice::default();
        for now in (0..10 * S).step_by(20_000) {
            let shown = notice.step(
                now,
                "boot",
                None,
                room(Some(true)),
                Some((0, &one)),
                0.5,
                all(true),
                Some(&white(3)),
            );
            assert!(now < 2 * S || shown.is_none());
        }
        // A detection under the bar is no look.
        let mut weak = face(Some(true), None);
        weak.confidence = 0.2;
        let mut notice = Notice::default();
        let weak = seen(vec![weak]);
        assert!(run(&mut notice, 0, 10 * S, Some(true), &weak, true, &white(3)).is_empty());
    }

    /// Before anyone set a light, the lift is over the ring's first light:
    /// warm, one level up from its lowest.
    #[test]
    fn with_no_light_set_it_lifts_the_rings_first_light() {
        let mut notice = Notice::default();
        let one = seen(vec![face(None, None)]);
        assert!(
            notice
                .step(
                    0,
                    "boot",
                    None,
                    room(Some(false)),
                    None,
                    0.5,
                    all(true),
                    None
                )
                .is_none()
        );
        let (why, ask) = notice
            .step(
                20_000,
                "boot",
                None,
                room(Some(true)),
                Some((20_000, &one)),
                0.5,
                all(true),
                None,
            )
            .unwrap();
        assert_eq!(why, Why::Arrival);
        assert_eq!(ask.action.what, "warm");
        assert_eq!(ask.action.args["level"], 2);
        ask.check().unwrap();
    }

    /// One level up; at the top white goes warm, a chosen colour stays.
    #[test]
    fn the_lift_is_one_step() {
        for level in 1..Light::BRIGHTEST {
            assert_eq!(lifted(&white(level)), Some(white(level + 1)));
        }
        let top = white(Light::BRIGHTEST);
        assert_eq!(lifted(&top).unwrap().colour, "warm");
        assert_eq!(lifted(&top).unwrap().level, Light::BRIGHTEST);
        let blue = Light::new(true, "blue", Light::BRIGHTEST).unwrap();
        assert_eq!(lifted(&blue), None);
    }
}
