//! Brain v3's world view (`docs/brain-v3-contract.md`, `world/state` and
//! `world/events`): today's snapshot, and the lamp itself (its posture, what
//! it is doing and how its last acts went), the newest touch, the air, whether
//! someone is here and where their line is. Each added part is left out while
//! it is not known. Facts only: whether now is a good moment for anything is
//! not said here.
use crate::changes::Changes;
use crate::contract::{
    BodyPosture, FocusSeen, GateHold, HearingTurn, Impulse, Impulses, LastAct, LineSeen, MoodSeen,
    RobotOutcome, SelfMood, SelfPosture, TurnState, Waiting, WorldAir, WorldEvent, WorldEventKind,
    WorldFocus, WorldHeard, WorldHere, WorldHold, WorldPerson, WorldPlace, WorldSeen, WorldSelf,
    WorldTouch, WorldTurn, WorldView, to_code,
};
use crate::outcome::Outcomes;
use crate::{World, same};
use pai_msgs::{
    ActRequest, ActionDone, ActionKind, AirState, BodyGesture, ConsentState, DoingNow, Faces,
    Health, HumanDoingNow, HumanGesture, HumanGestureKind, Level, Light, LightOwner, LightShow,
    MusicStyle, SpeakingState, StandingAsk, SuddenSound, TouchEvent, Voice, WorldAsked, WorldDoing,
    WorldLight, WorldState, consent,
};
use std::collections::VecDeque;

/// Someone who comes again this soon after an arrival is the same arrival.
pub const ARRIVED_US: u64 = 10_000_000;
/// Someone not seen or heard is still here this long after the held
/// presence says nobody (which itself holds 20 s): a face lost while they
/// look down or the head turns is not a leaving, and coming back into view
/// is not coming back (the product owner was told "you're back" at his desk,
/// 23 Dec). A lone face found again within it is the same person's.
pub const STAY_US: u64 = 60_000_000;
/// `light/show` and `light/drawn` are said each second, and each holds this
/// long.
pub const LIGHT_US: u64 = pai_msgs::LightShow::LASTS_MS * 1_000;
/// The body says `body/hand` at least every 100 ms: ten periods old, a hand
/// is not known, and `self.hand` is null.
pub const HAND_US: u64 = 1_000_000;
/// The air is said every 5 s: three periods old, it is not known.
pub const AIR_US: u64 = 15_000_000;
/// `world/state` is said at most 10 times a second.
pub const MOST_OFTEN_US: u64 = 100_000;
/// At most this many events wait to be said.
const EVENTS_KEPT: usize = 64;
/// A change is in `news` this long after it.
pub const NEWS_US: u64 = 30_000_000;
/// At most this many changes are in `news`, the newest.
const NEWS_KEPT: usize = 4;
/// A face this tall a share of the picture is near enough to sit at the
/// lamp: the voice's own bar for someone come to sit in front of it
/// (`crates/voice/src/speak_up.rs`, `NEAR`).
pub const NEAR_SHARE: f32 = 0.14;
/// The lamp's health is said every 5 s and means nothing after 15
/// (`Health::declaration`).
pub const HEALTH_US: u64 = 15_000_000;
/// What the person at the desk is doing is taken this long after the eyes
/// said it, at most (contract 0.5: fresh, 15 s at most).
pub const DOING_US: u64 = 15_000_000;
/// The consents are said each second, each good for three
/// (`ConsentState::LASTS`): older, the seen-activity yes has lapsed.
pub const CONSENT_US: u64 = 3_000_000;
/// At most this many lines are remembered, for an ask to name.
const LINES_KEPT: usize = 64;
/// At most this many faces' tracks are remembered.
const TRACKS_KEPT: usize = 16;
/// A laughter score over this, in a window the lamp wasn't speaking in, is a
/// laugh: the laugh-glance skill's `above` (`skills/laugh-glance/skill.toml`,
/// `crates/ears/examples/score_wav.rs`).
pub const LAUGHTER_ABOVE: f32 = 0.05;
/// The faces of a line are looked for from this long before it began: the
/// eyes look every 250 to 600 ms, so a short line still has a look or two.
pub const FACED_BEFORE_US: u64 = 1_000_000;
/// At most this many looks with someone turned to the lamp are remembered:
/// a minute or more of them, longer than a line.
const FACED_KEPT: usize = 256;
/// A laugh after none for this long is a new one, told on `world/events`.
pub const LAUGH_APART_US: u64 = 3_000_000;
/// A sudden sound after none for this long is a new one: a door's slam and
/// its rattle are one.
pub const SUDDEN_APART_US: u64 = 3_000_000;
/// A music score over this, in a window the lamp wasn't speaking in, is
/// music: the music-sway skill's `above` (`skills/music-sway/skill.toml`).
pub const MUSIC_ABOVE: f32 = 0.6;
/// Music is over after this long without it, a quiet bar not ending it: the
/// music-sway skill's `gap`.
pub const MUSIC_GAP_US: u64 = 5_000_000;
/// Music not heard for this long, the windows since all perhaps the lamp's
/// own sound, isn't known to play any more: longer than most answers.
pub const MUSIC_UNSURE_US: u64 = 60_000_000;
/// With no window of the room's sound for this long (a mute, the slide,
/// `pai-ears` gone), whether music plays is not known: twice what
/// `ears/classes` lasts (`SoundClasses::declaration`).
pub const SOUND_US: u64 = 3_000_000;

/// A raised hand after none for this long is a new one, told on
/// `world/events`: both hands up at once are two gestures of the eyes, and a
/// hand they lost for most of a second and found again is another.
pub const HAND_APART_US: u64 = 3_000_000;

/// A line heard, as an ask names it: no words.
#[derive(Clone, Debug)]
struct LineKept {
    line: String,
    start_us: u64,
    /// The track of the face that said it, when the eyes saw one.
    track: Option<String>,
    care: bool,
    /// What was asked in it is over: whoever says it again, late, is.
    over: bool,
}

/// One face in view, as the world keeps it: no box, no picture.
#[derive(Clone, Debug)]
struct FaceSeen {
    track: String,
    height: f32,
    facing: bool,
    speaking: Option<SpeakingState>,
}

/// Music in the room: its times, and its likeliest styles.
#[derive(Clone, Debug)]
struct MusicSeen {
    since: u64,
    /// The newest window it was in.
    last: u64,
    /// The first window without it since then, and since the lamp's own
    /// sound.
    missed: Option<u64>,
    /// The newest order the ears told, likeliest first; none yet, empty.
    styles: Vec<MusicStyle>,
}

/// The parts of the moment Brain v3 adds, as times and states.
#[derive(Debug, Default)]
pub(crate) struct Grown {
    pub(crate) outcomes: Outcomes,
    last: VecDeque<LastAct>,
    /// The asks that never began, apart from what the lamp did.
    passed: VecDeque<LastAct>,
    /// Outcomes made by the bridge, for the program to publish.
    made: Vec<RobotOutcome>,
    posture: Option<(u64, BodyPosture)>,
    /// The body's newest `body/hand`: when it was heard, whether pushed, and
    /// since when it has been so.
    hand: Option<(u64, bool, u64)>,
    touch: Option<(u64, pai_msgs::TouchGesture)>,
    air: Option<(u64, AirState)>,
    /// The newest turn, and when it was said.
    turn: Option<(u64, WorldTurn)>,
    /// Whether someone was at the lamp, by the newest presence, and since
    /// when it has said so.
    here: Option<WorldHere>,
    /// While `here` says someone: since when nothing has shown them.
    unseen_since: Option<u64>,
    /// The face last in view alone: its track, since when, and when it was
    /// last seen.
    lone: Option<(String, u64, u64)>,
    arrived_at: Option<u64>,
    events: Vec<WorldEvent>,
    changes: Changes,
    /// The faces in view, and when the eyes said them.
    faces: Option<(u64, Vec<FaceSeen>)>,
    /// When the eyes last saw a face turned to the lamp whose mouth they
    /// did not see still: times only.
    faced: VecDeque<u64>,
    /// Each face's passing id, the track it is kept as, and since when it
    /// is in view. One out of view is kept, for the id that follows it.
    tracks: VecDeque<(String, String, u64)>,
    /// The lines heard lately, the newest last: which a person's ask names.
    lines: VecDeque<LineKept>,
    /// What people asked that still holds, the oldest first.
    asks: Vec<StandingAsk>,
    /// Which start of the eyes' publisher the ids are of.
    eyes_boot: String,
    mood: Option<(u64, MoodSeen)>,
    health: Option<(u64, String)>,
    impulses: Option<(u64, Vec<Impulse>)>,
    hold: Option<(u64, GateHold)>,
    /// The eyes' newest reading of what the person at the desk is doing:
    /// when, the kind and how sure. Dropped at once when the seen-activity
    /// yes lapses (contract 0.5).
    doing_now: Option<(u64, DoingNow, f32)>,
    /// The kind held, and since when: for `world/doing`'s `since_s`.
    doing_since: Option<(DoingNow, u64)>,
    /// The seen-activity yes, as the voice last said it, and when.
    seen_activity: Option<(u64, bool)>,
    focus: Option<(u64, FocusSeen)>,
    /// When a laugh was last heard.
    laughed_at: Option<u64>,
    /// The music playing, however short yet.
    music: Option<MusicSeen>,
    /// When the ears' newest scores came, the lamp's own voice in them or not.
    scored_at: Option<u64>,
    /// When the eyes last said a raised hand.
    hand_raised_at: Option<u64>,
    /// When a short sudden sound was last heard.
    sudden_at: Option<u64>,
    /// When a person's words were last heard (`hearing/line`), said to the lamp or not.
    spoke_at: Option<u64>,
    /// The light at rest and whose it is, and when that was said: none while
    /// `pai-light` has heard nobody ask since it began.
    light: Option<(u64, Option<WorldLight>)>,
    /// The person's own light as the ring keeps it, and when it was said.
    kept: Option<(u64, Light)>,
    /// When the person asked for their own light, on the wall clock, and the
    /// same on the lamp's.
    person_lit: Option<(u64, u64)>,
    /// The light the ring last drew, and when.
    drawn: Option<(u64, Light)>,
    /// When its name was last heard.
    called_at: Option<u64>,
    /// When a face was last in view, and where: the tallest's middle.
    face_at: Option<(u64, WorldPlace)>,
    /// When a hand on the lamp or its name last showed someone there.
    shown_at: Option<u64>,
    /// The newest changes `news` tells, each kind once.
    news: VecDeque<(WorldEventKind, u64)>,
}

/// How `news` tells a change; nothing for the lamp's own doing, and for what the rest of the
/// picture says better (where a line is, how long since anyone spoke).
fn news_of(kind: WorldEventKind) -> Option<&'static str> {
    use WorldEventKind as Kind;
    Some(match kind {
        Kind::Arrived => "someone arrived",
        Kind::Left => "everyone left",
        Kind::Touch => "you were touched",
        Kind::HandOn => "a hand took hold of you",
        Kind::HandOff => "the hand let go",
        Kind::FaceCame => "a face came into view",
        Kind::FaceGone => "a face went out of view",
        Kind::Known => "you recognised someone",
        Kind::Facing => "someone turned to you",
        Kind::FacingAway => "someone turned away",
        Kind::Near => "someone came close",
        Kind::MovedBack => "someone moved back",
        Kind::Laughed => "someone laughed",
        Kind::HandRaised => "someone raised a hand",
        Kind::SuddenSound => "there was a sudden sound",
        Kind::Called => "someone said your name",
        Kind::Conversation => "a talk with you began",
        Kind::ConversationOver => "the talk with you ended",
        Kind::RoomQuiet => "the room went quiet",
        Kind::RoomBusy => "the room got busy",
        Kind::Air => "the air changed",
        Kind::TaskEnded => "a task ended",
        Kind::Muted => "you were muted",
        Kind::Unmuted => "you were unmuted",
        Kind::SlideShut => "your microphone was shut",
        Kind::SlideOpen => "your microphone was opened",
        Kind::QuietHours => "quiet hours began",
        Kind::QuietHoursOver => "quiet hours ended",
        Kind::Outcome
        | Kind::TaskBegan
        | Kind::Paused
        | Kind::Talking
        | Kind::TalkingOver
        | Kind::FacedLine
        | Kind::Health => return None,
    })
}

impl Grown {
    /// A person's words heard at `at_us`.
    pub(crate) fn spoke(&mut self, at_us: u64) {
        self.spoke_at = self.spoke_at.max(Some(at_us));
    }

    /// What changed in the last [`NEWS_US`], oldest first, in one line.
    fn news(&self, now_us: u64) -> Option<String> {
        let told: Vec<String> = self
            .news
            .iter()
            .filter_map(|(kind, at)| {
                let ago = now_us.saturating_sub(*at);
                let ago = (ago <= NEWS_US).then_some(ago / 1_000_000)?;
                Some(match ago {
                    0 => format!("{} just now", news_of(*kind)?),
                    s => format!("{} {s} s ago", news_of(*kind)?),
                })
            })
            .collect();
        (!told.is_empty()).then(|| told.join(", "))
    }

    fn event(&mut self, kind: WorldEventKind, at_us: u64, reference: Option<String>) {
        self.event_since(kind, at_us, reference, at_us);
    }

    /// An event told at `at_us` of what has been so since `since_us`.
    fn event_since(
        &mut self,
        kind: WorldEventKind,
        at_us: u64,
        reference: Option<String>,
        since_us: u64,
    ) {
        if news_of(kind).is_some() {
            self.news.retain(|(told, _)| *told != kind);
            self.news.push_back((kind, at_us));
            if self.news.len() > NEWS_KEPT {
                self.news.pop_front();
            }
        }
        self.events.push(WorldEvent {
            kind,
            at_us,
            r#ref: reference,
            since_us: Some(since_us.min(at_us)),
        });
        if self.events.len() > EVENTS_KEPT {
            self.events.remove(0);
        }
    }

    fn arrived(&mut self, at_us: u64) {
        if self
            .arrived_at
            .is_some_and(|at| at_us.saturating_sub(at) <= ARRIVED_US)
        {
            return;
        }
        self.arrived_at = Some(at_us);
        self.event(WorldEventKind::Arrived, at_us, None);
    }

    /// A hand on the lamp or its name called: someone is there, seen or not.
    fn shown(&mut self, at_us: u64) {
        self.unseen_since = self.unseen_since.map(|_| at_us);
        self.shown_at = Some(at_us);
    }

    /// Its name heard.
    pub(crate) fn called(&mut self, at_us: u64) {
        self.shown(at_us);
        self.called_at = Some(at_us);
        self.event(WorldEventKind::Called, at_us, None);
    }

    /// An outcome, from the bridge or an actor: one of the last acts. The
    /// body's own moves at rest, done or cut without a cause, are its life and not
    /// an act: they would fill the last eight within a minute.
    fn outcome(&mut self, outcome: &RobotOutcome) {
        if outcome.who == crate::contract::Actor::Body
            && outcome.cause.is_none()
            && matches!(
                outcome.outcome,
                crate::contract::Went::Did | crate::contract::Went::Cut
            )
            && outcome
                .what
                .strip_prefix("move.")
                .is_some_and(|name| crate::outcome::REST_MOVES.contains(&name))
        {
            return;
        }
        let acts = if outcome.outcome == crate::contract::Went::Dropped {
            &mut self.passed
        } else {
            &mut self.last
        };
        acts.push_back(LastAct {
            ask: outcome.ask.clone(),
            cause: outcome.cause.clone(),
            act: outcome.what.clone(),
            outcome: outcome.outcome,
            why: outcome.why.clone(),
            by: outcome.by.clone(),
            by_ask: outcome.by_ask.clone(),
        });
        while acts.len() > WorldSelf::LAST_MOST {
            acts.pop_front();
        }
        self.event(
            WorldEventKind::Outcome,
            outcome.at_us,
            Some(outcome.ask.clone()),
        );
    }

    /// The bridge's new outcomes taken into the moment, and kept to be
    /// published.
    fn settle(&mut self) {
        for outcome in self.outcomes.take() {
            self.outcome(&outcome);
            self.made.push(outcome);
        }
        // Taken each look by the program; a reader that never takes them
        // (a replay) keeps only the newest.
        if self.made.len() > EVENTS_KEPT {
            self.made.drain(..self.made.len() - EVENTS_KEPT);
        }
    }

    /// Whether someone is at the lamp, as presence says it now: a change
    /// is an arrival or a leaving. The first reading is neither, and nobody
    /// for less than [`STAY_US`] is no leaving: the stay goes on from when it
    /// began. The leaving is told with when the last sign of anyone was:
    /// `last_sign_us`, presence's own, or a touch or its name since.
    pub(crate) fn presence(&mut self, someone: bool, last_sign_us: Option<u64>, at_us: u64) {
        let was = self.here.map(|here| here.someone);
        if someone {
            self.unseen_since = None;
        } else if was == Some(true) {
            let since = *self.unseen_since.get_or_insert(at_us);
            if at_us.saturating_sub(since) < STAY_US {
                return;
            }
            // The next face is someone who comes.
            self.lone = None;
        }
        if was == Some(someone) {
            return;
        }
        self.here = Some(WorldHere {
            someone,
            since_us: self.unseen_since.take().unwrap_or(at_us),
        });
        match was {
            Some(false) => self.arrived(at_us),
            Some(true) => {
                let since = last_sign_us.max(self.shown_at).unwrap_or(at_us);
                self.event_since(WorldEventKind::Left, at_us, None, since);
            }
            None => {}
        }
    }

    /// The start of the eyes' publisher a look came from: another one counts
    /// its ids from one again, so the old ids are nobody's.
    pub(crate) fn eyes_boot(&mut self, boot: &str) {
        if self.eyes_boot != boot {
            self.eyes_boot = boot.into();
            self.tracks.clear();
        }
    }

    /// The faces in view: each kept by its track, a face the eyes say
    /// follows another kept as that one, with when it came into view.
    pub(crate) fn faces(&mut self, faces: &Faces, at_us: u64) {
        let mut seen = Vec::with_capacity(faces.faces.len());
        // Two in view: whoever comes next may be either's, so nobody's.
        let alone = faces.faces.len() == 1 && self.here.is_some_and(|here| here.someone);
        if faces.faces.len() > 1 {
            self.lone = None;
        }
        for face in &faces.faces {
            let Some(id) = to_code(&face.id) else {
                continue;
            };
            let held = self.track_of(&id);
            let (track, since) = held
                .clone()
                .or_else(|| {
                    face.follows
                        .as_deref()
                        .and_then(to_code)
                        .and_then(|was| self.track_of(&was))
                })
                .or_else(|| {
                    self.lone
                        .clone()
                        .filter(|(_, _, seen)| alone && at_us.saturating_sub(*seen) < STAY_US)
                        .map(|(track, since, _)| (track, since))
                })
                .unwrap_or_else(|| (id.clone(), at_us));
            if held.is_none() {
                self.tracks.push_back((id, track.clone(), since));
            }
            if alone {
                self.lone = Some((track.clone(), since, at_us));
            }
            seen.push(FaceSeen {
                track,
                height: (face.ymax - face.ymin).clamp(0.0, 1.0),
                facing: face.facing == Some(true),
                speaking: face.speaking.map(|speaking| speaking.state),
            });
        }
        // One a look missed keeps its track: whether an id is that face again,
        // or a new one follows it, is the eyes' to say. The oldest out of
        // view goes for room.
        let in_look = |id: &String| {
            faces
                .faces
                .iter()
                .any(|f| to_code(&f.id).as_ref() == Some(id))
        };
        while self.tracks.len() > TRACKS_KEPT
            && let Some(gone) = self.tracks.iter().position(|(id, _, _)| !in_look(id))
        {
            self.tracks.remove(gone);
        }
        if seen
            .iter()
            .any(|face| face.facing && face.speaking != Some(SpeakingState::No))
        {
            self.faced.push_back(at_us);
            if self.faced.len() > FACED_KEPT {
                self.faced.pop_front();
            }
        }
        seen.sort_by(|a, b| b.height.total_cmp(&a.height));
        if let Some(face) = faces
            .faces
            .iter()
            .max_by(|a, b| (a.ymax - a.ymin).total_cmp(&(b.ymax - b.ymin)))
        {
            let middle = |low: f32, high: f32| {
                (f64::from(f32::midpoint(low, high)).clamp(0.0, 1.0) * 100.0).round() / 100.0
            };
            let place = WorldPlace {
                x: middle(face.xmin, face.xmax),
                y: middle(face.ymin, face.ymax),
            };
            self.face_at = Some((at_us, place));
        }
        self.faces = Some((at_us, seen));
    }

    /// Keeps a line for an ask to name: its times and whose it is.
    fn line(&mut self, line: &LineSeen) {
        if !pai_msgs::is_id(&line.line) {
            return;
        }
        let track = (line.face.as_deref())
            .and_then(to_code)
            .and_then(|id| self.track_of(&id))
            .map(|(track, _)| track);
        if let Some(kept) = self.lines.iter_mut().find(|kept| kept.line == line.line) {
            kept.track = track.or(kept.track.take());
            kept.care |= line.care;
            if line.care {
                self.asks.retain(|ask| ask.line != line.line);
            }
            return;
        }
        self.lines.push_back(LineKept {
            line: line.line.clone(),
            start_us: line.start_us,
            track,
            care: line.care,
            over: false,
        });
        if self.lines.len() > LINES_KEPT {
            self.lines.pop_front();
        }
    }

    /// The track a passing id is kept as, and since when.
    fn track_of(&self, id: &str) -> Option<(String, u64)> {
        self.tracks
            .iter()
            .find(|(held, _, _)| held == id)
            .map(|(_, track, since)| (track.clone(), *since))
    }
}

impl World {
    /// `body/posture`, from `pai-posture`.
    pub fn posture(&mut self, posture: &BodyPosture, at_us: u64) {
        self.grown.posture = Some((at_us, *posture));
    }

    /// `body/hand`, from the body: whether a hand pushes it. A change seen
    /// against a fresh reading is a `hand_on` or `hand_off` event; after a
    /// silence the first reading starts again, and only a push is told.
    pub fn hand(&mut self, hand: &pai_msgs::Hand, at_us: u64) {
        let was = self
            .grown
            .hand
            .filter(|(heard, _, _)| at_us.saturating_sub(*heard) <= HAND_US)
            .map(|(_, pushed, since)| (pushed, since));
        let since = match was {
            Some((pushed, since)) if pushed == hand.pushed => since,
            _ => at_us,
        };
        match (was.map(|(pushed, _)| pushed), hand.pushed) {
            (Some(false) | None, true) => {
                self.grown.shown(at_us);
                self.grown.event(WorldEventKind::HandOn, at_us, None);
            }
            (Some(true), false) => self.grown.event(WorldEventKind::HandOff, at_us, None),
            _ => {}
        }
        self.grown.hand = Some((at_us, hand.pushed, since));
    }

    /// A touch the controls recognised (`controls/touch`). One with touch
    /// controls switched off is not taken.
    pub fn touch(&mut self, touch: &TouchEvent, at_us: u64) {
        if !touch.enabled {
            return;
        }
        self.grown.touch = Some((at_us, touch.gesture));
        self.grown.shown(at_us);
        self.grown.event(WorldEventKind::Touch, at_us, None);
    }

    /// A window's laughter score (`ears/classes`). A window with the lamp's
    /// own voice in it is no laugh, and one not known clear of it is one only
    /// when the lamp was quiet through it (`lamp_quiet`): the lamp would
    /// hear itself. A laugh after none for [`LAUGH_APART_US`] is a `laughed`
    /// event.
    pub fn laughter(
        &mut self,
        score: f32,
        own_voice: pai_msgs::OwnVoiceEvidence,
        lamp_quiet: bool,
        at_us: u64,
    ) {
        if score <= LAUGHTER_ABOVE || lamps_own(own_voice, lamp_quiet) {
            return;
        }
        let apart = self
            .grown
            .laughed_at
            .is_none_or(|at| at_us.saturating_sub(at) > LAUGH_APART_US);
        if apart {
            self.grown.event(WorldEventKind::Laughed, at_us, None);
        }
        self.grown.laughed_at = Some(at_us);
    }

    /// A window's music score (`ears/classes`). A window that may hold the
    /// lamp's own sound, as in [`World::laughter`], says nothing either way:
    /// it begins no music, and the room's music plays on under the lamp's
    /// words, for [`MUSIC_UNSURE_US`] at most. A quiet bar shorter than
    /// [`MUSIC_GAP_US`] doesn't end it, and a window with no styles in it
    /// leaves the newest told.
    pub fn music(
        &mut self,
        score: f32,
        styles: &[MusicStyle],
        own_voice: pai_msgs::OwnVoiceEvidence,
        lamp_quiet: bool,
        at_us: u64,
    ) {
        let before = self.grown.scored_at.replace(at_us);
        if before.is_none_or(|at| at_us.saturating_sub(at) > SOUND_US) {
            self.grown.music = None;
        }
        let playing = &mut self.grown.music;
        if playing
            .as_ref()
            .is_some_and(|music| at_us.saturating_sub(music.last) > MUSIC_UNSURE_US)
        {
            *playing = None;
        }
        if lamps_own(own_voice, lamp_quiet) {
            if let Some(music) = playing {
                music.missed = None;
            }
            return;
        }
        if score > MUSIC_ABOVE {
            let music = playing.get_or_insert(MusicSeen {
                since: at_us,
                last: at_us,
                missed: None,
                styles: Vec::new(),
            });
            music.last = at_us;
            music.missed = None;
            if !styles.is_empty() {
                music.styles = styles.to_vec();
            }
        } else if let Some(music) = playing {
            let missed = *music.missed.get_or_insert(at_us);
            if at_us.saturating_sub(missed) >= MUSIC_GAP_US {
                *playing = None;
            }
        }
    }

    /// A person's gesture the eyes saw (`humans/gestures`): a raised hand
    /// after none for [`HAND_APART_US`] is a `hand_raised` event. The eyes say
    /// a hand once, when it has been held long enough, and not again while
    /// they follow it. Its time alone is kept: where the hand is and how sure
    /// the eyes are, are dropped. The other kinds are not said yet and not
    /// taken.
    pub fn gesture_seen(&mut self, seen: &HumanGesture, at_us: u64) {
        if seen.kind != HumanGestureKind::RaisedHand {
            return;
        }
        let apart = self
            .grown
            .hand_raised_at
            .is_none_or(|at| at_us.saturating_sub(at) > HAND_APART_US);
        if apart {
            self.grown.event(WorldEventKind::HandRaised, at_us, None);
        }
        self.grown.hand_raised_at = Some(at_us);
    }

    /// A sound that rose out of the room's quiet (`ears/sudden`, which says
    /// none while the lamp speaks). Only a short one, as the startle takes
    /// it: a knock, a clap, something dropped, and not a voice beginning or
    /// a chair. One that began while a gesture of the lamp's own played isn't
    /// told: it may be its motors, and a step on it could move the lamp
    /// again. The ears say a sound `ago_ms` after it began, so a gesture's
    /// last click comes after its end. One
    /// after none for [`SUDDEN_APART_US`] is a `sudden_sound` event. Returns
    /// what became of it, for the journal: `told`, or why it wasn't.
    pub fn sudden(&mut self, sound: &SuddenSound, at_us: u64) -> &'static str {
        let began = at_us.saturating_sub(u64::from(sound.ago_ms) * 1_000);
        if !sound.short {
            return "not told: it went on";
        }
        if self.grown.outcomes.gesturing(began, at_us) {
            return "not told: the lamp's own move";
        }
        let apart = self
            .grown
            .sudden_at
            .is_none_or(|at| at_us.saturating_sub(at) > SUDDEN_APART_US);
        if apart {
            self.grown.event(WorldEventKind::SuddenSound, at_us, None);
        }
        self.grown.sudden_at = Some(at_us);
        if apart {
            "told"
        } else {
            "not told: just after another"
        }
    }

    /// `air/state`.
    pub fn air(&mut self, air: &AirState, at_us: u64) {
        self.grown.air = Some((at_us, *air));
    }

    /// `mood/state`: the feeling's numbers. A value outside 0 to 1 is not
    /// taken.
    pub fn mood(&mut self, mood: &MoodSeen, at_us: u64) {
        let unit = |value: f32| (0.0..=1.0).contains(&value);
        if unit(mood.awake) && unit(mood.energy) && unit(mood.warmth) {
            self.grown.mood = Some((at_us, mood.clone()));
        }
    }

    /// `robot/health`, as a short code: `ok`, or the level and the worst
    /// part.
    pub fn health(&mut self, health: &Health, at_us: u64) {
        let level = health.level.as_str();
        let code = match health.items.first() {
            Some(worst) if health.level != Level::Ok => {
                to_code(&format!("{level}:{}", worst.name)).unwrap_or_else(|| level.into())
            }
            _ => level.into(),
        };
        self.grown.health = Some((at_us, code));
    }

    /// `skills/impulses`: what the lamp holds to start.
    pub fn impulses(&mut self, impulses: &Impulses, at_us: u64) {
        self.grown.impulses = Some((at_us, impulses.impulses.clone()));
    }

    /// `gate/hold`.
    pub fn gate_hold(&mut self, hold: &GateHold, at_us: u64) {
        self.grown.hold = Some((at_us, hold.clone()));
    }

    /// `humans/doing_now` (contract 0.5, #10529): taken only while the
    /// seen-activity yes holds. It sets `world/doing` alone: nothing in
    /// `world/state` or `world/events` comes of it.
    pub fn doing_now(&mut self, doing: &HumanDoingNow, at_us: u64) {
        if !self.seen_activity(at_us) || !(0.0..=1.0).contains(&doing.confidence) {
            self.drop_doing();
            return;
        }
        if self
            .grown
            .doing_since
            .is_none_or(|(kind, _)| kind != doing.doing)
        {
            self.grown.doing_since = Some((doing.doing, at_us));
        }
        self.grown.doing_now = Some((at_us, doing.doing, doing.confidence));
    }

    /// `consent/state`, from the voice: a seen-activity yes no longer said
    /// drops what the person is doing at once.
    pub fn consent(&mut self, consents: &ConsentState, at_us: u64) {
        let allowed = consents.allowed(consent::SEEN_ACTIVITY);
        self.grown.seen_activity = Some((at_us, allowed));
        if !allowed {
            self.drop_doing();
        }
    }

    /// Whether the seen-activity yes holds at `now_us`: said, yes, and said
    /// within [`CONSENT_US`].
    fn seen_activity(&self, now_us: u64) -> bool {
        self.grown
            .seen_activity
            .is_some_and(|(at, allowed)| allowed && now_us.saturating_sub(at) <= CONSENT_US)
    }

    fn drop_doing(&mut self) {
        self.grown.doing_now = None;
        self.grown.doing_since = None;
    }

    /// What the person at the desk is doing now, how sure and since when:
    /// only while the yes holds and the reading is fresh, and never `none`.
    /// A lapsed yes drops the reading for good.
    fn doing_now_held(&mut self, now_us: u64) -> Option<(DoingNow, f32, u64)> {
        if !self.seen_activity(now_us) {
            self.drop_doing();
            return None;
        }
        let (at, kind, sure) = self.grown.doing_now?;
        let since = self.grown.doing_since.map_or(at, |(_, since)| since);
        (now_us.saturating_sub(at) <= DOING_US && kind != DoingNow::None)
            .then_some((kind, sure, since))
    }

    /// `world/doing` as of `now_us`, for `pai-mind` alone: the kind of the
    /// nearest person, or cleared.
    pub fn doing_view(&mut self, now_us: u64) -> WorldDoing {
        let Some((kind, sure, since)) = self.doing_now_held(now_us) else {
            return WorldDoing::cleared();
        };
        let Some(kind) = crate::contract::wire_name(&kind) else {
            return WorldDoing::cleared();
        };
        let track = self
            .grown
            .faces
            .as_ref()
            .filter(|(at, _)| now_us.saturating_sub(*at) <= crate::SEEN_US)
            .and_then(|(_, faces)| faces.first())
            .map(|face| face.track.clone());
        WorldDoing {
            track,
            kind,
            sure,
            since_s: u32::try_from(now_us.saturating_sub(since) / 1_000_000).unwrap_or(u32::MAX),
        }
    }

    /// An act that says a person's ask still holds, or is over (contract
    /// 0.138). One of a line never heard, or of one nothing may keep, is
    /// passed over; one of a line that has an ask changes nothing.
    pub fn asked(&mut self, request: &ActRequest) {
        let grown = &mut self.grown;
        let action = &request.action;
        match action.kind {
            ActionKind::Asked => {
                let heard = grown.lines.iter().find(|kept| {
                    Some(&kept.line) == request.asked_by.as_ref() && !kept.care && !kept.over
                });
                let Some(heard) = heard else { return };
                if grown.asks.iter().any(|ask| ask.line == heard.line) {
                    return;
                }
                grown.asks.push(StandingAsk {
                    line: heard.line.clone(),
                    what: action.what.trim().to_owned(),
                    track: heard.track.clone(),
                    since_us: heard.start_us,
                });
                if grown.asks.len() > WorldAsked::ASKS_MOST {
                    grown.asks.remove(0);
                }
            }
            ActionKind::AskedOver => {
                grown.asks.retain(|ask| ask.line != action.what);
                for kept in &mut grown.lines {
                    kept.over |= kept.line == action.what;
                }
            }
            _ => {}
        }
    }

    /// Memory let something go: every ask goes with it, as nobody can tell
    /// here which one held it, and no line heard before makes one again.
    pub fn forget_asked(&mut self) {
        self.grown.asks.clear();
        self.grown.lines.clear();
    }

    /// `world/asked`, for `pai-thought` and `pai-mind` alone.
    pub fn asked_view(&self) -> WorldAsked {
        WorldAsked {
            asks: self.grown.asks.clone(),
        }
    }

    /// What held before `pai-world` began again, from its own last word. One
    /// from another boot's clock, or not as it should be, is none.
    pub fn asked_before(&mut self, asked: WorldAsked, now_us: u64) {
        if asked.check().is_ok() && asked.asks.iter().all(|ask| ask.since_us <= now_us) {
            self.grown.asks = asked.asks;
        }
    }

    /// `attention/focus`, from `pai-attention`.
    pub fn focus(&mut self, focus: &FocusSeen, at_us: u64) {
        self.grown.focus = Some((at_us, focus.clone()));
    }

    /// `light/show`: the light at rest, and whose it is by the claim that
    /// asked for it.
    pub fn light_show(&mut self, show: &LightShow, at_us: u64, now_us: u64, now_unix_ms: u64) {
        let light = if let Some(request) = &show.request {
            let source = request.claim.source.as_str();
            let mut asked = WorldLight {
                light: request.light.clone(),
                pattern: request.pattern.map(|pattern| pattern.kind),
                whose: LightOwner::of(source),
                skill: source.strip_prefix("skill:").and_then(to_code),
                ask: request.id.clone(),
                since_us: Some(at_us),
                drawn: false,
            };
            // The same light of the same asker, asked for again, also under a
            // new id: since it began.
            if let Some((_, Some(was))) = &self.grown.light {
                let same = WorldLight {
                    ask: was.ask.clone(),
                    since_us: was.since_us,
                    ..asked.clone()
                };
                if same == *was {
                    asked.since_us = was.since_us;
                }
            }
            Some(asked)
        } else if let (Some(light), Some(asked_ms)) = (&show.person, show.person_at_ms) {
            let since_us = match self.grown.person_lit {
                Some((at_ms, since_us)) if at_ms == asked_ms => since_us,
                _ => now_us.saturating_sub(now_unix_ms.saturating_sub(asked_ms) * 1_000),
            };
            self.grown.person_lit = Some((asked_ms, since_us));
            Some(WorldLight {
                light: light.clone(),
                pattern: None,
                whose: LightOwner::Person,
                skill: None,
                ask: None,
                since_us: Some(since_us),
                drawn: false,
            })
        } else {
            None
        };
        self.grown.light = Some((at_us, light));
    }

    /// `light/state`: the person's own light as the ring keeps it, also from
    /// before the lamp started.
    pub fn light_kept(&mut self, light: Light, at_us: u64) {
        self.grown.kept = Some((at_us, light));
    }

    /// `light/drawn`: what the ring shows, by its own write.
    pub fn light_drawn(&mut self, light: Light, at_us: u64) {
        self.grown.drawn = Some((at_us, light));
    }

    /// `hearing/turn`: a pause begun is news.
    pub fn hearing_turn(&mut self, turn: &HearingTurn, at_us: u64) {
        let was = self.grown.turn.map(|(_, was)| was.state);
        self.grown.turn = Some((
            at_us,
            WorldTurn {
                state: turn.state,
                since_us: turn.since_us,
            },
        ));
        if turn.state == TurnState::Pausing && was != Some(TurnState::Pausing) {
            self.grown.event(WorldEventKind::Paused, at_us, None);
        }
    }

    /// `hearing/line`, once it is over: news when someone was turned to the
    /// lamp as it was said. A face whose mouth the eyes saw still did not say
    /// it: someone at the desk while others talk. A mouth not read counts.
    pub fn hearing_line(&mut self, line: &LineSeen, at_us: u64) {
        if line.worded {
            self.grown.spoke(at_us);
        }
        self.grown.line(line);
        let from = line.start_us.saturating_sub(FACED_BEFORE_US);
        let looks = &self.grown.faced;
        if line.r#final
            && pai_msgs::is_id(&line.line)
            && looks.iter().any(|look| (from..=at_us).contains(look))
        {
            self.grown
                .event(WorldEventKind::FacedLine, at_us, Some(line.line.clone()));
        }
    }

    /// `body/gesture`, through the bridge.
    pub fn gesture(&mut self, gesture: &BodyGesture, at_us: u64) {
        self.grown.outcomes.gesture(gesture, at_us);
        self.grown.settle();
    }

    /// `actions/done`, through the bridge.
    pub fn action(&mut self, done: &ActionDone, at_us: u64) {
        self.grown.outcomes.action(done, at_us);
        self.grown.settle();
    }

    /// `mind/decision`: the cause of the reply to the line it answers.
    pub fn decision(&mut self, decision: &crate::contract::MindDecision) {
        self.grown.outcomes.decision(decision);
    }

    /// An actor's own `robot/outcome`.
    pub fn outcome(&mut self, outcome: &RobotOutcome) {
        self.grown.outcomes.moved(outcome);
        self.grown.outcome(outcome);
    }

    /// The bridge's outcomes made since the last take, to be published.
    pub fn take_outcomes(&mut self) -> Vec<RobotOutcome> {
        self.grown.settle();
        std::mem::take(&mut self.grown.made)
    }

    /// The events since the last take, oldest first.
    pub fn take_events(&mut self) -> Vec<WorldEvent> {
        self.grown.settle();
        std::mem::take(&mut self.grown.events)
    }

    /// The moment with Brain v3's parts, as of `now_us`. What changed in it
    /// since the last one waits in [`World::take_events`].
    pub fn view(&mut self, now_us: u64, quiet_hours: bool) -> WorldView {
        let begun_at = *self.begun_at.get_or_insert(now_us);
        let state = self.snapshot(now_us, quiet_hours);
        self.grown.outcomes.tick(now_us);
        self.grown.settle();
        let fresh = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        let grown = &self.grown;
        let posture = grown
            .posture
            .filter(|(at, _)| fresh(*at, crate::contract::POSTURE_US))
            .map(|(_, posture)| SelfPosture {
                stand: posture.stand,
                share: posture.share.min(100),
                since_us: posture.since_us,
                asked: posture.asked,
                by_hand: posture.by_hand,
            });
        let hand = grown
            .hand
            .filter(|(at, _, _)| fresh(*at, HAND_US))
            .map(|(_, pushed, since_us)| pai_msgs::SelfHand { pushed, since_us });
        let light = grown
            .light
            .as_ref()
            .filter(|(at, _)| fresh(*at, LIGHT_US))
            .and_then(|(_, light)| {
                light.clone().or_else(|| {
                    let (_, kept) = grown.kept.as_ref().filter(|(at, _)| fresh(*at, LIGHT_US))?;
                    Some(WorldLight {
                        light: kept.clone(),
                        pattern: None,
                        whose: LightOwner::Person,
                        skill: None,
                        ask: None,
                        since_us: None,
                        drawn: false,
                    })
                })
            })
            .map(|light| WorldLight {
                drawn: grown
                    .drawn
                    .as_ref()
                    .is_some_and(|(at, drawn)| fresh(*at, LIGHT_US) && *drawn == light.light),
                ..light
            });
        let touch = grown.touch.map(|(at, kind)| WorldTouch {
            kind,
            ms_ago: now_us.saturating_sub(at) / 1_000,
        });
        let air = grown
            .air
            .filter(|(at, _)| fresh(*at, AIR_US))
            .map(|(_, air)| WorldAir {
                feel: air.feel,
                co2_ppm: air.co2_ppm,
            });
        let turn = grown
            .turn
            .filter(|(at, turn)| {
                turn.state != TurnState::Ended && fresh(*at, crate::contract::TURN_US)
            })
            .map(|(_, turn)| turn);
        let here = grown.here.filter(|_| {
            self.presence
                .is_some_and(|(at, _)| fresh(at, crate::PRESENCE_US))
        });
        let people = self.people(&state, now_us);
        let waiting = self.waiting(now_us);
        let grown = &self.grown;
        let mood = grown
            .mood
            .as_ref()
            .filter(|(at, _)| fresh(*at, pai_msgs::MOOD_STATE_TTL_US));
        let mood = mood.map(|(_, mood)| SelfMood {
            awake: mood.awake,
            energy: mood.energy,
            warmth: mood.warmth,
            // What the lamp felt stays out: a face read starts some of it, so
            // `mood/state` gives it to a skill only with the face-expressions
            // yes (`MoodState::for_skills`), and `world/state` reaches every
            // skill. A part that needs it reads `mood/state`.
            felt: None,
        });
        let health = grown
            .health
            .as_ref()
            .filter(|(at, _)| fresh(*at, HEALTH_US))
            .map(|(_, code)| code.clone());
        let hold = grown
            .hold
            .as_ref()
            .filter(|(at, _)| fresh(*at, crate::contract::HOLD_US))
            .map(|(_, hold)| {
                let why = hold
                    .why
                    .as_deref()
                    .and_then(to_code)
                    .unwrap_or_else(|| "gate".into());
                hold.scopes
                    .iter()
                    .filter_map(|scope| to_code(scope))
                    .map(|scope| WorldHold {
                        scope,
                        why: why.clone(),
                    })
                    .take(WorldView::HOLDS_MOST)
                    .collect()
            })
            .unwrap_or_default();
        let focus = grown
            .focus
            .as_ref()
            .filter(|(at, _)| fresh(*at, FocusSeen::LASTS_US))
            .and_then(|(_, focus)| {
                Some(WorldFocus {
                    track: to_code(focus.track.as_deref()?)?,
                    why: focus.why?,
                })
            });
        let ago = |at: u64| now_us.saturating_sub(at) / 1_000;
        let music = grown
            .music
            .as_ref()
            .filter(|_| grown.scored_at.is_some_and(|at| fresh(at, SOUND_US)))
            .filter(|music| {
                music.last.saturating_sub(music.since) >= WorldHeard::MUSIC_HELD_S * 1_000_000
            });
        let heard = WorldHeard {
            laughed_ms_ago: grown
                .laughed_at
                .filter(|at| fresh(*at, WorldHeard::LAUGH_KEPT_MS * 1_000))
                .map(ago),
            spoke_ms_ago: grown.spoke_at.map(ago),
            called_ms_ago: grown.called_at.map(ago),
            music_playing_s: music.map(|music| now_us.saturating_sub(music.since) / 1_000_000),
            music_style_guess_best_first: music
                .map(|music| music.styles.clone())
                .unwrap_or_default(),
        };
        let heard = (heard != WorldHeard::default()).then_some(heard);
        let in_view = !people.is_empty();
        let seen = WorldSeen {
            raised_hand_ms_ago: grown
                .hand_raised_at
                .filter(|at| fresh(*at, WorldSeen::HAND_KEPT_MS * 1_000))
                .map(ago),
            face_ms_ago: grown
                .face_at
                .map(|(at, _)| if in_view { 0 } else { ago(at) }),
            face_at: grown.face_at.filter(|_| !in_view).map(|(_, place)| place),
        };
        let seen = (seen != WorldSeen::default()).then_some(seen);
        let mut view = WorldView {
            state,
            people,
            here,
            turn,
            lamp: Some(WorldSelf {
                doing: grown.outcomes.doing(),
                last: grown.last.iter().cloned().collect(),
                passed: grown.passed.iter().cloned().collect(),
                mood,
                health,
                posture,
                waiting,
                hand,
                light,
            }),
            touch,
            air,
            hold,
            focus,
            heard,
            seen,
            news: None,
            watching_s: Some(now_us.saturating_sub(begun_at) / 1_000_000),
        };
        let called = self
            .called_at
            .is_some_and(|at| fresh(at, crate::CALL_CARRIES_US));
        let person_in = called || view.turn.is_some();
        for (kind, about, since) in self.grown.changes.take(&view, person_in, now_us) {
            self.grown.event_since(kind, now_us, about, since);
        }
        // Last: a change seen in this look is news in it.
        view.news = self.grown.news(now_us);
        view
    }

    /// The people in view, nearest first, at most four. The recognition
    /// and the familiarity are said of the person at the lamp, the nearest. One whose mouth the eyes did not judge is
    /// talking while a person is heard and nobody else is in view.
    fn people(&self, state: &WorldState, now_us: u64) -> Vec<WorldPerson> {
        let fresh = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        let Some((_, faces)) = self
            .grown
            .faces
            .as_ref()
            .filter(|(at, _)| fresh(*at, crate::SEEN_US))
        else {
            return Vec::new();
        };
        let known = matches!(self.familiar, Some((at, true)) if fresh(at, crate::SEEN_US));
        let familiar = if known { self.familiar_level } else { None };
        let alone = faces.len() == 1;
        faces
            .iter()
            .take(WorldView::PEOPLE_MOST)
            .enumerate()
            .map(|(at, face)| {
                let nearest = at == 0;
                let since = self
                    .grown
                    .tracks
                    .iter()
                    .find(|(_, track, _)| *track == face.track)
                    .map_or(now_us, |(_, _, since)| *since);
                WorldPerson {
                    track: face.track.clone(),
                    ids: self
                        .grown
                        .tracks
                        .iter()
                        .filter(|(_, track, _)| *track == face.track)
                        .map(|(id, ..)| id.clone())
                        .collect(),
                    known: nearest && known,
                    familiar: if nearest { familiar } else { None },
                    near: face.height >= NEAR_SHARE,
                    facing: face.facing,
                    speaking: match face.speaking {
                        Some(SpeakingState::Yes) => true,
                        Some(SpeakingState::No) => false,
                        _ => alone && state.someone_talking,
                    },
                    // What a person is doing stays out of the world view
                    // (contract 0.3): `WorldPerson` has no field for it, and
                    // the eyes' read of it stays on the lamp (#10529).
                    here_s: u32::try_from(now_us.saturating_sub(since) / 1_000_000)
                        .unwrap_or(u32::MAX),
                }
            })
            .collect()
    }

    /// What the lamp is waiting on: each impulse held, as its kind and
    /// skill (`owed:reminders`), and an answer while the voice thinks.
    fn waiting(&self, now_us: u64) -> Vec<Waiting> {
        let mut waiting: Vec<Waiting> = self
            .grown
            .impulses
            .as_ref()
            .filter(|(at, _)| now_us.saturating_sub(*at) <= crate::contract::IMPULSES_US)
            .map(|(_, impulses)| {
                impulses
                    .iter()
                    .filter_map(|impulse| {
                        crate::contract::wire_name(&impulse.kind)
                            .and_then(|kind| to_code(&format!("{kind}:{}", impulse.skill)))
                            .map(|kind| Waiting {
                                kind,
                                since_us: impulse.since_us,
                            })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if let Some(since) = self.grown.outcomes.voice_since(Voice::Thinking) {
            waiting.push(Waiting {
                kind: "answer".into(),
                since_us: since,
            });
        }
        waiting.truncate(WorldSelf::LIST_MOST);
        waiting
    }
}

/// Two views say the same moment: everything but when, which, how long ago
/// the touch, a laugh or a word was, and how long each person has been there.
/// `news` is told with the event it is made of.
pub fn same_view(a: &WorldView, b: &WorldView) -> bool {
    same(&a.state, &b.state)
        && a.here == b.here
        && a.turn == b.turn
        && a.lamp == b.lamp
        && a.hold == b.hold
        && people_same(&a.people, &b.people)
        && a.air == b.air
        && a.focus == b.focus
        && a.touch.map(|touch| touch.kind) == b.touch.map(|touch| touch.kind)
        && heard_same(a.heard.as_ref(), b.heard.as_ref())
        && seen_same(a.seen.as_ref(), b.seen.as_ref())
}

/// The same was heard: everything but how long ago, or for how long, and in
/// what order the music's styles come.
fn heard_same(a: Option<&WorldHeard>, b: Option<&WorldHeard>) -> bool {
    let kinds = |heard: Option<&WorldHeard>| {
        heard.map_or((false, false, false, false), |heard| {
            (
                heard.laughed_ms_ago.is_some(),
                heard.spoke_ms_ago.is_some(),
                heard.called_ms_ago.is_some(),
                heard.music_playing_s.is_some(),
            )
        })
    };
    kinds(a) == kinds(b)
}

/// The same was seen: everything but how long ago.
fn seen_same(a: Option<&WorldSeen>, b: Option<&WorldSeen>) -> bool {
    let kinds = |seen: Option<&WorldSeen>| {
        seen.map_or((false, false, false), |seen| {
            (
                seen.raised_hand_ms_ago.is_some(),
                seen.face_ms_ago.is_some(),
                seen.face_at.is_some(),
            )
        })
    };
    kinds(a) == kinds(b)
}

/// Whether a window of the room's sound may be the lamp's own: marked so by
/// `pai-ears`, or not known clear of it with the lamp not known quiet
/// through it.
fn lamps_own(own_voice: pai_msgs::OwnVoiceEvidence, lamp_quiet: bool) -> bool {
    match own_voice {
        pai_msgs::OwnVoiceEvidence::Clear => false,
        pai_msgs::OwnVoiceEvidence::Present => true,
        pai_msgs::OwnVoiceEvidence::Unknown => !lamp_quiet,
    }
}

/// The same people: everything but how long each has been there.
fn people_same(a: &[WorldPerson], b: &[WorldPerson]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            WorldPerson {
                here_s: 0,
                ..a.clone()
            } == WorldPerson {
                here_s: 0,
                ..b.clone()
            }
        })
}

/// When a view is said: at once when the moment changes, but at most
/// once each [`MOST_OFTEN_US`], once a second when it doesn't, and with each
/// event. Each
/// one said is numbered from 1.
#[derive(Debug, Default)]
pub struct ViewCadence {
    last: Option<(WorldView, u64)>,
    seq: u64,
}

impl ViewCadence {
    /// `view`, numbered, if it is to be said at `now_us`; else nothing. A
    /// change held back for the limit is said at the next look after it. With
    /// `news` (an event is about to be said) it is said now, so a reader the
    /// event wakes finds it in the state.
    pub fn take(&mut self, mut view: WorldView, now_us: u64, news: bool) -> Option<WorldView> {
        let due = news
            || self.last.as_ref().is_none_or(|(last, at)| {
                let since = now_us.saturating_sub(*at);
                since >= crate::HEARTBEAT_US || (since >= MOST_OFTEN_US && !same_view(last, &view))
            });
        if !due {
            return None;
        }
        self.seq += 1;
        view.state.seq = self.seq;
        self.last = Some((view.clone(), now_us));
        Some(view)
    }
}

/// When `world/doing` is said: at once when it changes (a clear above all),
/// and once a second while it holds. `since_s` alone is no change.
#[derive(Debug, Default)]
pub struct DoingCadence {
    last: Option<(WorldDoing, u64)>,
}

impl DoingCadence {
    pub fn take(&mut self, doing: WorldDoing, now_us: u64) -> Option<WorldDoing> {
        let due = self.last.as_ref().is_none_or(|(last, at)| {
            let changed = WorldDoing {
                since_s: 0,
                ..last.clone()
            } != WorldDoing {
                since_s: 0,
                ..doing.clone()
            };
            changed || now_us.saturating_sub(*at) >= crate::HEARTBEAT_US
        });
        if !due {
            return None;
        }
        self.last = Some((doing.clone(), now_us));
        Some(doing)
    }
}

/// When `world/asked` is said: at once when it changes, and once a second.
#[derive(Debug, Default)]
pub struct AskedCadence {
    last: Option<(WorldAsked, u64)>,
}

impl AskedCadence {
    pub fn take(&mut self, asked: WorldAsked, now_us: u64) -> Option<WorldAsked> {
        let due = self.last.as_ref().is_none_or(|(last, at)| {
            *last != asked || now_us.saturating_sub(*at) >= crate::HEARTBEAT_US
        });
        due.then(|| {
            self.last = Some((asked.clone(), now_us));
            asked
        })
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
