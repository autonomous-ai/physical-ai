//! Brain v3's world view (`docs/brain-v3-contract.md`, `world/state` and
//! `world/events`): today's snapshot, and the lamp itself (its posture, what
//! it is doing and how its last acts went), the newest touch, the air, whether
//! someone is here and where their line is. Each added part is left out while
//! it is not known. Facts only: whether now is a good moment for anything is
//! not said here.
use crate::changes::{Changes, Told};
use crate::contract::{
    BodyPosture, FocusSeen, GateHold, HearingTurn, LastAct, LineSeen, RobotOutcome, SelfPosture,
    TurnState, Waiting, WorldAir, WorldEvent, WorldEventKind, WorldFace, WorldFocus, WorldHeard,
    WorldHere, WorldHold, WorldPerson, WorldPlace, WorldSeen, WorldSelf, WorldTouch, WorldTurn,
    WorldView, to_code,
};
use crate::signals::us;
use crate::speaker::{Mouth, SaidBy};
use crate::under_way::UnderWay;
use crate::{World, same};
use pai_msgs::{
    AirFeel, AirState, BodyGesture, BodyMotors, ConsentState, DoingNow, EyesLight, Faces,
    HappenedFace, Health, HumanDoingNow, HumanGesture, HumanGestureKind, Level, Light, LightOwner,
    LightShow, LipsRead, MusicStyle, OpenedBy, PhotoAsk, PutRightWhat, SeenLight, SelfUnwell,
    SpeakingState, SuddenSound, TouchEvent, Voice, WorldDoing, WorldHappened, WorldLight,
    WorldSignals, WorldState, WorldSteps, consent,
};
use std::collections::VecDeque;

/// Someone who comes again this soon after an arrival is the same arrival.
pub const ARRIVED_US: u64 = 10_000_000;
/// Someone not seen or heard is still here this long after the held
/// presence says nobody (which itself holds 20 s): a face lost while they
/// look down or the head turns is not a leaving, and coming back into view
/// is not coming back (the product owner was told "you're back" at his desk,
/// 23 Dec). A face found again within it is the same person's, when only one was lost.
pub const STAY_US: u64 = 60_000_000;
/// `light/show` and `light/drawn` are said each second, and each holds this
/// long.
pub const LIGHT_US: u64 = pai_msgs::LightShow::LASTS_MS * 1_000;
/// `schedule/next`'s own life on the bus.
pub const TIMERS_US: u64 = pai_msgs::ScheduleNext::LASTS.as_micros() as u64;
/// `account/state`'s own life on the bus.
const ACCOUNT_US: u64 = pai_msgs::AccountState::LASTS.as_micros() as u64;
/// `body/motors` is said each second: three periods old, `self.motors` is null.
const MOTORS_US: u64 = BodyMotors::LASTS.as_micros() as u64;
/// The body says `body/hand` at least every 100 ms: ten periods old, a hand
/// is not known, and `self.hand` is null.
pub const HAND_US: u64 = 1_000_000;
/// The air is said every 5 s: three periods old, it is not known.
pub const AIR_US: u64 = 15_000_000;
/// pai-air holds CO₂ unknown while a breath is on its sensor (a 300 ppm step in 5 s, then 30 s calm; a breath on Kai's
/// held ~100 s, 29 Dec). Known readings either side of an unbroken run of unknown ones no longer than this are one stretch
/// of air; a sensor that knows nothing for longer ends what was known.
pub const AIR_HELD_US: u64 = 180_000_000;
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
/// What is told of a part that `pai-health` waits for and has never heard ([`Health::missing`]).
const NEVER_REPORTED: &str = "has never reported";
/// What the person at the desk is doing is taken this long after the eyes
/// said it, at most (contract 0.5: fresh, 15 s at most).
pub const DOING_US: u64 = 15_000_000;
/// The consents are said each second, each good for three
/// (`ConsentState::LASTS`): older, the seen-activity yes has lapsed.
pub const CONSENT_US: u64 = 3_000_000;
/// At most this many faces' tracks are remembered.
const TRACKS_KEPT: usize = 16;
/// A laughter score over this, in a window the lamp wasn't speaking in, is a
/// laugh (`crates/ears/examples/score_wav.rs`).
pub const LAUGHTER_ABOVE: f32 = 0.05;
/// A laugh after none for this long is a new one, told on `world/events`.
pub const LAUGH_APART_US: u64 = 3_000_000;
/// A sudden sound after none for this long is a new one: a door's slam and
/// its rattle are one.
pub const SUDDEN_APART_US: u64 = 3_000_000;
/// A music score over this, in a window the lamp wasn't speaking in, is
/// music.
pub const MUSIC_ABOVE: f32 = 0.6;
/// Music is over after this long without it, a quiet bar not ending it.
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

/// One face in view, as the world keeps it: no box, no picture.
#[derive(Clone, Debug)]
struct FaceSeen {
    /// The eyes' passing id for it now.
    id: String,
    track: String,
    height: f32,
    /// Turned to the lamp or away from it, where the eyes could tell.
    turned: Option<bool>,
    speaking: Option<SpeakingState>,
    lips: Option<LipsRead>,
}

/// How far a face moved is told over this long, up to when it was last in view.
const MOVED_US: u64 = 1_000_000;

/// The middle of `face` in the picture.
fn middle_of(face: &pai_msgs::Face) -> WorldPlace {
    let middle = |low: f32, high: f32| {
        (f64::from(f32::midpoint(low, high)).clamp(0.0, 1.0) * 100.0).round() / 100.0
    };
    WorldPlace {
        x: middle(face.xmin, face.xmax),
        y: middle(face.ymin, face.ymax),
    }
}

/// A face's passing id, as it is kept.
#[derive(Clone, Debug)]
struct FaceKept {
    /// Empty once the eyes have started again: an id from before is nobody's.
    id: String,
    /// Its own number, or that of the one it follows by its place.
    n: u64,
    /// The one it is told as: itself, or a lost one it was taken for.
    track: String,
    /// Since when that one is in view.
    since: u64,
    /// The passing id that this visit began with, and keeps its name by: who it was may be known a look later ([`Grown::visit_of`]).
    visit: String,
    /// When this id was last in a look.
    seen: u64,
    /// When it came itself, whoever it was taken for.
    came: u64,
    /// Since when it is in every look: whoever comes back into one is only by their place who they were.
    back: u64,
    /// Since when their face is turned to the lamp ([`WorldPerson::toward_us`]); none while it is turned away, or nobody could tell yet.
    toward: Option<u64>,
    /// Since when their head is read as turned away, before that has held as any reading of a face must ([`crate::changes::HELD_US`]).
    off: Option<u64>,
    /// Memory's id for whose face it is, as the eyes knew it, each from when on; none while they don't.
    names: Vec<(u64, Option<String>)>,
    /// How long that person had been out of view before this stay, when they were here before.
    away: Option<u64>,
    /// It is told as another by its place or by the time alone, and no print or name has said so since:
    /// good enough to go on with, and no proof of whose words or name are whose.
    guessed: bool,
    /// The numbers it had before, by its print ([`pai_msgs::WorldFace::was`]).
    was: Vec<u64>,
    /// Where it was in the last second it was in view, and how wide: the oldest first.
    places: VecDeque<(u64, WorldPlace, f64)>,
    /// The numbers of those it is plainly not, by the eyes' prints.
    unlike: Vec<u64>,
    /// The body it was last seen on ([`crate::same_body`]).
    body: Option<u64>,
}

impl FaceKept {
    /// The eyes know the face now as `name`, in the look at `now_us`. Another name is somebody else, there
    /// since the id was last out of a look. Whether it is.
    fn is_called(&mut self, name: Option<&str>, now_us: u64) -> bool {
        let last = self.names.last().map(|(from, was)| (*from, was.as_deref()));
        if last.map_or(name.is_none(), |(_, was)| was == name) {
            return false;
        }
        let another = name.is_some() && self.person().is_some_and(|had| Some(had) != name);
        let from = match last {
            Some((from, None)) if self.back <= from => {
                self.names.pop();
                from
            }
            Some((from, _)) if self.back <= from => now_us,
            _ => self.back,
        };
        self.names.push((from, name.map(str::to_owned)));
        while (self.names.get(1)).is_some_and(|(from, _)| from + crate::speaker::KEPT_US < now_us) {
            self.names.remove(0);
        }
        if another {
            (self.came, self.since, self.away) = (from, from, None);
            self.was.clear();
        }
        another
    }

    /// Whether it came on the very body `before` had been seen on: one person, whatever a print from the side says. Two who were in
    /// one look are two.
    fn on_the_body_of(&self, before: &Self) -> bool {
        self.body.is_some() && self.body == before.body && before.seen < self.came
    }

    /// Whom the eyes last knew it as.
    fn person(&self) -> Option<&str> {
        self.names
            .iter()
            .rev()
            .find_map(|(_, name)| name.as_deref())
    }

    /// The one person they ever knew it as; none once two have had the id.
    fn one_person(&self) -> Option<&str> {
        let mut had = self.names.iter().filter_map(|(_, name)| name.as_deref());
        let one = had.next()?;
        had.all(|name| name == one).then_some(one)
    }

    /// Whom they knew it as at `at_us`.
    fn person_at(&self, at_us: u64) -> Option<&str> {
        let mut names = self.names.iter().rev();
        names.find(|(from, _)| *from <= at_us)?.1.as_deref()
    }
}

/// Whether what the eyes see is dark, by their own word, and when they last said so.
#[derive(Clone, Copy, Debug)]
struct LightSeen {
    seen: SeenLight,
    said_us: u64,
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

impl MusicSeen {
    /// Whether it has played long enough to be told.
    fn is_told(&self) -> bool {
        self.last.saturating_sub(self.since) >= WorldHeard::MUSIC_HELD_S * 1_000_000
    }
}

/// Where somebody near the lamp was in the picture, and how the base was turned as they were.
#[derive(Clone, Copy, Debug)]
struct Place {
    /// The middle of their face across the picture, from 0 to 1.
    across: f32,
    /// In radians to the right.
    turned: f64,
}

impl Place {
    /// Whether that place is in the picture with the base turned to `now`.
    fn in_picture(&self, now: f64) -> bool {
        let [moved, _] = pai_msgs::head_settle::picture_moved([self.turned, 0.0], [now, 0.0]);
        // Still, it is where they were seen, wherever that was.
        moved == 0.0 || (0.0..=1.0).contains(&(self.across + moved))
    }
}

/// The parts of the moment Brain v3 adds, as times and states.
#[derive(Debug, Default)]
pub(crate) struct Grown {
    /// Whether it can make out sounds in the room.
    pub(crate) ears: crate::listening::Ears,
    pub(crate) under_way: UnderWay,
    pub(crate) room: crate::room::Kept,
    last: VecDeque<LastAct>,
    /// The newest acts of the library's, by their ids: what a piece of one names as its cause.
    acts: VecDeque<String>,
    /// The asks that never began, apart from what the lamp did.
    passed: VecDeque<LastAct>,
    posture: Option<(u64, BodyPosture)>,
    /// How the base was turned, in radians to the right, at each word of it since a picture that still counts.
    turns: VecDeque<(u64, f64)>,
    /// The time zone a person gave the lamp.
    zone: Option<String>,
    /// What the lamp has met since it was set up.
    meeting: Option<pai_msgs::SetupMeeting>,
    update: Option<(u64, pai_msgs::FirstUpdatePhase)>,
    /// The first open gate report, last progress and whether input advanced.
    gate_since: Option<u64>,
    /// The ear for its name is at work, by the last `robot/health`: it says its first word once its model is loaded, and is
    /// the last to be up after a start.
    knows_its_name: bool,
    /// When it first heard, understood and spoke, all of it, since then.
    ready_since: Option<u64>,
    heard_through: Option<(u64, bool)>,
    /// The timers and reminders still to come, and when `pai-schedule` last said them.
    timers: Option<(u64, pai_msgs::ScheduleNext)>,
    /// The work `pai-tasks` last said it has.
    work: Option<Vec<pai_msgs::TaskWork>>,
    work_from: Option<pai_msgs::TasksFrom>,
    /// The newest sign-in of a person's computer, as `pai-tasks` last said it.
    sign_in: Option<pai_msgs::TaskSignIn>,
    /// When the lamp's account was last said to be signed out, and since when it is.
    signed_out: Option<(u64, u64)>,
    /// The body's newest `body/motors`, and what each motor read when the lamp last stood up or
    /// folded.
    motors: Option<(u64, BodyMotors)>,
    motors_were: Vec<(String, u8)>,
    /// The body's newest `body/hand`: when it was heard, whether pushed, and
    /// since when it has been so.
    hand: Option<(u64, bool, u64)>,
    /// The newest touch, when, and which contact's it is, of which run of the controls.
    touch: Option<(u64, (String, u64), WorldTouch)>,
    /// The newest contact with the head that was a pat.
    pat_of: Option<(String, u64)>,
    air: Option<(u64, AirState)>,
    /// Only an explicit report from the air sensor can say it is absent.
    air_not_fitted_at: Option<u64>,
    /// The last reading that knew how it feels: when, how, and since when, once it was heard to turn.
    air_felt: Option<(u64, AirFeel, Option<u64>)>,
    /// Since when it has been stuffy at all, by that same reading, once that was heard to begin.
    stuffy_since: Option<u64>,
    /// When a reading of the dust last came, whether it was dusty, and since when that is.
    dust_said: Option<(u64, bool, Option<u64>)>,
    /// Since when readings have come with no gap longer than `AIR_US` between them, known or not.
    air_unbroken_since: Option<u64>,
    /// The newest turn, and when it was said.
    turn: Option<(u64, WorldTurn)>,
    /// Whether someone was at the lamp, by the newest presence, and since
    /// when it has said so.
    pub(crate) here: Option<WorldHere>,
    /// While `here` says someone: since when nothing has shown them.
    unseen_since: Option<u64>,
    /// The eyes had stopped looking for longer than a stay is held, and have shown nobody since.
    unlooked: bool,
    /// Where those near the lamp stood in the picture at the last look that had one, and how the base was turned then.
    places: Vec<Place>,
    /// Of the time since `unseen_since`: for how long one of these places was out of the picture, and until when that is counted.
    looked_elsewhere_us: u64,
    counted_us: u64,
    /// Since when the eyes have told whom they see, without a stop.
    looks_since: Option<u64>,
    /// While `here` says nobody, after somebody left: the last sign of anyone.
    left_us: Option<u64>,
    /// When the stay before this one ended: a face from before it is no lost one.
    stay_over: u64,
    arrived_at: Option<u64>,
    events: Vec<WorldEvent>,
    pub(crate) happened: crate::happened::List,
    facts: crate::turned::Facts,
    changes: Changes,
    /// The faces in view, and when the eyes said them.
    faces: Option<(u64, Vec<FaceSeen>)>,
    /// Each face's passing id. One out of view is kept, for the id that follows it.
    tracks: VecDeque<FaceKept>,
    /// Whose face had gone out of view before this start ([`Self::gone`]), as the one before it last said: none of them is in `tracks`.
    gone_before: Vec<pai_msgs::WorldGone>,
    /// The number the newest face got.
    face_n: u64,
    /// Which start of the eyes' publisher the ids are of.
    eyes_boot: String,
    mood: Option<(u64, pai_msgs::Mood)>,
    health: Option<(u64, String)>,
    /// The parts that aren't well, as `health` came with them.
    unwell: Vec<SelfUnwell>,
    /// Those of them that don't work, each since when it hasn't: none where nobody heard it fail. None of all until its health was told.
    down: Option<Vec<(String, Option<u64>)>>,
    /// Whether all of it works, by the last word on its health.
    condition: Option<pai_msgs::SelfCondition>,
    hold: Option<(u64, GateHold)>,
    /// The eyes' newest reading of what the person at the desk is doing:
    /// when, the kind and how sure. Dropped at once when the seen-activity
    /// yes lapses (contract 0.5).
    doing_now: Option<(u64, DoingNow, f32)>,
    /// The kind held, and since when: for `world/doing`'s `since_s`.
    doing_since: Option<(DoingNow, u64)>,
    /// The seen-activity yes, as the voice last said it, and when.
    seen_activity: Option<(u64, bool)>,
    /// A kept no, as distinct from a missing or unreadable preference.
    desk_off: Option<pai_msgs::EyesShut>,
    focus: Option<(u64, FocusSeen)>,
    /// When a laugh was last heard.
    laughed_at: Option<u64>,
    /// The music playing, however short yet.
    music: Option<MusicSeen>,
    /// Since when the ears have made out sounds and no music among them.
    no_music_since: Option<u64>,
    /// When music that was long enough to be told was last heard, once it has stopped.
    music_stopped_at: Option<u64>,
    /// When the ears' newest scores came, the lamp's own voice in them or not.
    scored_at: Option<u64>,
    /// When the eyes last said a raised hand.
    hand_raised_at: Option<u64>,
    /// Whether what the eyes see is dark.
    light_seen: Option<LightSeen>,
    /// When a short sudden sound was last heard.
    sudden_at: Option<u64>,
    /// When a person's words were last heard (`hearing/line`), said to the lamp or not.
    said: crate::said::Said,
    /// Since when a talk is open, whoever opened it, and since when somebody has a part in it ([`WorldHeard::talks_us`]).
    talk_open: Option<(u64, Option<u64>)>,
    /// The latest change the eyes or touch attributed to somebody, even between two views.
    stirred_at: Option<u64>,
    /// The same without what was only heard: a radio talks and laughs too.
    seen_to_stir: Option<u64>,
    /// When the camera was last shut, by the gate's word.
    pub(crate) camera_shut_us: u64,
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
    /// The sign over it, as said last.
    sign: Option<(u64, pai_msgs::LightSign)>,
    /// The light the lamp chose as the ring is given it, with what it feels breathing in it (`light/show`'s `chosen`).
    breathes: Option<Light>,
    /// When its name was last heard.
    called_at: Option<u64>,
    /// When a face was last in view, and where: the tallest's middle.
    face_at: Option<(u64, WorldPlace)>,
    /// When a hand on the lamp last showed someone there.
    shown_at: Option<u64>,
    /// The calls by its name that nobody has taken back, the newest last: each shows someone there as well, for as long as it is one.
    calls: VecDeque<(String, u64)>,
    /// While `here` says someone: since when nobody had been, by all but its name.
    nobody_was: Option<u64>,
    /// The newest changes `news` tells, each kind once, with when it happened.
    news: VecDeque<(WorldEventKind, u64)>,
}

impl Grown {
    /// What changed in the last [`NEWS_US`], oldest first, in one line.
    fn news(&self, now_us: u64) -> Option<String> {
        let told: Vec<String> = self
            .news
            .iter()
            .filter_map(|(kind, at)| {
                let ago = now_us.saturating_sub(*at);
                let ago = (ago <= NEWS_US).then_some(ago / 1_000_000)?;
                Some(match ago {
                    0 => format!("{} just now", kind.in_words()?),
                    s => format!("{} {s} s ago", kind.in_words()?),
                })
            })
            .collect();
        (!told.is_empty()).then(|| told.join(", "))
    }

    /// The number of the very face told as `track`, and how long they had been away: of the one in
    /// view, else of the last who had it.
    fn face_of(&self, track: &str, people: &[WorldPerson]) -> Option<(u64, Option<u32>)> {
        let one = people.iter().find(|person| person.track == track);
        if let Some((one, face)) = one.and_then(|one| Some((one, one.face.as_ref()?))) {
            return Some((face.n, one.away_s));
        }
        let theirs = self.tracks.iter().filter(|kept| kept.track == track);
        theirs
            .max_by_key(|kept| kept.seen)
            .map(|kept| (kept.n, None))
    }

    fn event(&mut self, kind: WorldEventKind, at_us: u64, reference: Option<String>) {
        self.event_since(kind, at_us, reference, at_us, None);
    }

    /// An event told at `at_us` of what has been so since `since_us`.
    fn event_since(
        &mut self,
        kind: WorldEventKind,
        at_us: u64,
        reference: Option<String>,
        since_us: u64,
        face: Option<HappenedFace>,
    ) {
        self.stirs(kind, since_us.min(at_us));
        self.keep(kind, at_us, reference.clone(), since_us, face);
        self.tell(kind, at_us, reference, since_us);
    }

    /// Whether somebody stirred. A gesture of the lamp itself, a change of light and an anonymous sound are no evidence
    /// that somebody got up. A hand or a turn of a person is. Nor is that the eyes found somebody or lost them: they do
    /// that with a sleeper too.
    fn stirs(&mut self, kind: WorldEventKind, at_us: u64) {
        use WorldEventKind as Event;
        let heard = matches!(kind, Event::Talking | Event::Called | Event::Laughed);
        let seen = matches!(
            kind,
            Event::Touch
                | Event::HandOn
                | Event::HandOff
                | Event::HandRaised
                | Event::Near
                | Event::MovedBack
                | Event::Facing
                | Event::FacingAway
        );
        if heard || seen {
            self.stirred_at = self.stirred_at.max(Some(at_us));
        }
        if seen {
            self.seen_to_stir = self.seen_to_stir.max(Some(at_us));
        }
    }

    /// Kept for the lamp itself: its news, and what has happened.
    fn keep(
        &mut self,
        kind: WorldEventKind,
        at_us: u64,
        reference: Option<String>,
        since_us: u64,
        face: Option<HappenedFace>,
    ) {
        if kind.in_words().is_some() {
            self.news.retain(|(told, _)| *told != kind);
            // Its age is since it happened: a face that went is told some seconds later, and that they have
            // left a minute later, and read as just now it was one leaving with two ages.
            self.news.push_back((kind, since_us.min(at_us)));
            self.news.make_contiguous().sort_by_key(|(_, at)| *at);
            if self.news.len() > NEWS_KEPT {
                self.news.pop_front();
            }
        }
        // An outcome is told there with what it came to ([`Self::outcome`]), and a touch once it is over ([`World::touch_ended`]).
        if !kind.is_speech_edge()
            && !matches!(kind, WorldEventKind::Outcome | WorldEventKind::Touch)
        {
            // Whose it was, as nobody can ask once they have gone: a number is one person's alone. Never by a guess.
            let theirs = |n: u64| {
                let last = (self.tracks.iter()).filter(|kept| kept.n == n);
                last.max_by_key(|kept| kept.seen)
                    .filter(|kept| !kept.guessed)?
                    .person()
            };
            let person = (face.and_then(|face| theirs(face.n)))
                .filter(|id| pai_msgs::known::is_person_id(id))
                .map(str::to_owned);
            self.happened
                .room(kind, at_us, reference, since_us.min(at_us), (face, person));
            let sure = face.and_then(|face| {
                self.tracks
                    .iter()
                    .find(|kept| kept.n == face.n && !kept.unlike.is_empty())
            });
            if let Some((n, others)) = sure.map(|kept| (kept.n, kept.unlike.clone())) {
                self.happened.unlike(n, &others);
            }
        }
    }

    /// Told on `world/events`.
    fn tell(&mut self, kind: WorldEventKind, at_us: u64, reference: Option<String>, since_us: u64) {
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

    /// A hand on the lamp: someone is there, seen or not.
    pub(crate) fn shown(&mut self, at_us: u64) {
        self.unseen_since = self.unseen_since.map(|_| at_us);
        self.looked_elsewhere_us = 0;
        self.left_us = self.left_us.map(|_| at_us);
        self.shown_at = Some(at_us);
    }

    /// Its name heard in `line`: someone is there, seen or not, unless that call is taken back ([`Self::not_called`]).
    pub(crate) fn called(&mut self, line: &str, at_us: u64) {
        if self.calls.len() == crate::PENDING_MOST {
            self.calls.pop_front();
        }
        self.calls.push_back((line.to_owned(), at_us));
        self.called_at = self.called_at.max(Some(at_us));
        self.looked_elsewhere_us = 0;
        self.event(WorldEventKind::Called, at_us, None);
    }

    /// The call in `line` was none: it shows nobody there. Among people who talk near an empty desk one false call after the other had
    /// somebody "here" for 215 s, where nobody is after 81 (29 Dec, #13122).
    pub(crate) fn not_called(&mut self, line: &str) {
        // Whoever came while it stood was told with it, and only then is that told anew: just the newest calls are kept, so of a long visit the
        // one it began behind may be gone by now. What was called since they came says nothing of the time before.
        let told = self.here.and_then(|here| here.nobody_since_us);
        let told_with_it = (self.calls.iter()).any(|(call, at)| call == line && Some(*at) == told);
        self.calls.retain(|(call, _)| call != line);
        if let Some(here) = (self.here.as_mut()).filter(|here| here.someone && told_with_it) {
            let before = self.calls.iter().rfind(|(_, at)| *at <= here.since_us);
            here.nobody_since_us = (self.nobody_was)
                .map(|since| before.map_or(since, |(_, called)| since.max(*called)));
        }
    }

    /// `since`, or its name's last call where that is later.
    fn or_called(&self, since: Option<u64>) -> Option<u64> {
        since.map(|since| (self.calls.back()).map_or(since, |(_, called)| since.max(*called)))
    }

    /// An outcome, from the bridge or an actor: one of the last acts. The
    /// body's own moves at rest, done or cut without a cause, are its life and not
    /// an act: they would fill the last eight within a minute.
    fn outcome(&mut self, outcome: &RobotOutcome) {
        // An end can be told twice (contract 0.336), and it is one act.
        let mut told = self.last.iter().chain(&self.passed);
        if told.any(|act| act.ask == outcome.ask) {
            return;
        }
        // The voice told its words even when the ask was one piece of a larger act.
        self.happened.finish_say(outcome);
        // A piece of an act (contract 0.197): what the lamp did is the act, which has its own end.
        let of_an_act = outcome.cause.as_ref();
        if of_an_act.is_some_and(|cause| self.acts.contains(cause)) {
            return;
        }
        if outcome.who == crate::contract::Actor::Body
            && outcome.cause.is_none()
            && matches!(
                outcome.outcome,
                crate::contract::Went::Did | crate::contract::Went::Cut
            )
            && outcome
                .what
                .strip_prefix("move.")
                .is_some_and(|name| crate::under_way::REST_MOVES.contains(&name))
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
            heard: outcome.heard,
        });
        while acts.len() > WorldSelf::LAST_MOST {
            acts.pop_front();
        }
        self.happened.outcome(outcome);
        self.event(
            WorldEventKind::Outcome,
            outcome.at_us,
            Some(outcome.ask.clone()),
        );
    }

    /// `act` is an act of the library's: the ends already here of its pieces go, as [`Self::outcome`] lets none
    /// of them in once it knows the act.
    fn no_piece_of(&mut self, act: &str) {
        let of_it = |cause: &Option<String>| cause.as_deref() == Some(act);
        self.last.retain(|one| !of_it(&one.cause));
        self.passed.retain(|one| !of_it(&one.cause));
        for ask in self.happened.no_piece_of(act) {
            self.events
                .retain(|event| event.r#ref.as_ref() != Some(&ask));
        }
    }

    /// The eyes had stopped looking: somebody may have been here since the last one left.
    pub(crate) fn not_looked(&mut self, for_us: u64) {
        self.left_us = None;
        self.looks_since = None;
        if for_us >= STAY_US
            && let Some(here) = self.here.as_mut().filter(|here| here.someone)
        {
            here.unwatched = true;
            self.unlooked = true;
            // Out of view as they stopped looking is not out of view all the while.
            self.unseen_since = None;
        }
    }

    /// Whether somebody is at the lamp, a stay held through a look away included.
    pub(crate) fn someone_here(&self) -> bool {
        self.here.is_some_and(|here| here.someone)
    }

    /// How the lamp stands, if that was told since `since_us` and still holds at `at_us`.
    pub(crate) fn posture_since(&self, since_us: u64, at_us: u64) -> Option<BodyPosture> {
        let (said_us, posture) = self.posture?;
        let holds = at_us.saturating_sub(said_us) <= us(BodyPosture::LASTS);
        (holds && said_us >= since_us).then_some(posture)
    }

    /// How the base is turned at `at_us`, in radians to the right, as the joint counts.
    fn turned(&self, at_us: u64) -> Option<f64> {
        (self.posture_since(0, at_us)).map(|posture| posture.aim.yaw_rad)
    }

    /// Whether somebody may still sit where the lamp doesn't look: a place it has turned away from shows nobody, and says nothing of
    /// who is there. Up and down aren't asked, as `body/posture` doesn't tell how the arm carries the camera; it counts as looked at.
    fn looks_elsewhere(&self, at_us: u64) -> bool {
        self.turned(at_us)
            .is_some_and(|now| self.places.iter().any(|place| !place.in_picture(now)))
    }

    /// The lamp's own look had somebody near before it in the picture taken at `at_us`: their place is what it looked at then. It may have
    /// turned away since.
    pub(crate) fn looked_at(&mut self, at_us: u64) {
        let then = self.turns.iter().rev().find(|(at, _)| *at <= at_us);
        let place = |(_, turned): &(u64, f64)| Place {
            across: 0.5,
            turned: *turned,
        };
        self.places = then.map(place).into_iter().collect();
    }

    /// They look at `at_us`.
    pub(crate) fn looks(&mut self, at_us: u64) {
        self.looks_since.get_or_insert(at_us);
    }

    /// Whether someone is at the lamp, as presence says it now: a change
    /// is an arrival or a leaving. The first reading is neither, and nobody
    /// for less than [`STAY_US`] is no leaving: the stay goes on from when it
    /// began. The leaving is told with when the last sign of anyone was:
    /// `last_sign_us`, presence's own, or a touch or its name since.
    pub(crate) fn presence(&mut self, someone: bool, last_sign_us: Option<u64>, at_us: u64) {
        let was = self.here.map(|here| here.someone);
        let counted_us = std::mem::replace(&mut self.counted_us, at_us);
        if someone {
            self.unseen_since = None;
            self.looked_elsewhere_us = 0;
            self.unlooked = false;
        } else if was == Some(true) {
            if self.unseen_since.is_none() {
                self.looked_elsewhere_us = 0;
            } else if self.looks_elsewhere(at_us) {
                self.looked_elsewhere_us += at_us.saturating_sub(counted_us);
            }
            self.unseen_since.get_or_insert(at_us);
            // For as long as a stay is held it has to have looked at their place, and to have seen nobody. Whoever is only taken to be there
            // still is so for ten minutes at most, as with a body that doesn't move: the lamp may never look there again.
            let held_us = STAY_US
                + self
                    .looked_elsewhere_us
                    .min(us(pai_msgs::RoomPresence::BODY_HOLDS_AT_MOST));
            let since = self.or_called(self.unseen_since);
            if since.is_some_and(|since| at_us.saturating_sub(since) < held_us) {
                return;
            }
            // The next face is someone who comes.
            self.stay_over = at_us;
        }
        if was == Some(someone) {
            return;
        }
        let unseen = self.unseen_since.take();
        let since = self.or_called(unseen);
        self.nobody_was = self.left_us.take();
        self.here = Some(WorldHere {
            someone,
            since_us: since.unwrap_or(at_us),
            nobody_since_us: self.or_called(self.nobody_was),
            unwatched: false,
            heard_us: None,
            felt_us: None,
            looked_us: None,
            unseen_since_us: None,
            last_sign_us: None,
            last_heard_us: None,
            seen_empty: false,
        });
        match was {
            Some(false) => self.arrived(at_us),
            // Gone while nobody looked: when, nobody knows, and it isn't news of now.
            Some(true) if std::mem::take(&mut self.unlooked) => {}
            Some(true) => {
                let called = self.calls.back().map(|(_, at)| *at);
                let since = (last_sign_us.max(self.shown_at).max(called)).unwrap_or(at_us);
                self.left_us = Some(since);
                self.event_since(WorldEventKind::Left, at_us, None, since, None);
            }
            None => {}
        }
    }

    /// The stay that is held began with something that wasn't so: it is as it was before, `here`, and nobody has left.
    pub(crate) fn nobody_came(&mut self, here: WorldHere) {
        self.left_us = self.here.take().and(self.nobody_was.take());
        self.unseen_since = None;
        // Whoever comes next is told of, however soon.
        self.arrived_at = None;
        self.here = Some(here);
    }

    /// The faces in view, nearest first, each with how its lips fit the sound.
    pub(crate) fn mouths(&self) -> Vec<Mouth> {
        let faces = self.faces.iter().flat_map(|(_, faces)| faces);
        faces
            .map(|face| Mouth {
                id: face.id.clone(),
                lips: face.lips,
            })
            .collect()
    }

    /// Who had this passing `id` at `at_us`, by what the eyes say of it now: a person by the name they
    /// knew then, else the one a print says it was, and never by its place or the time alone.
    pub(crate) fn whose(&self, id: &str, at_us: u64) -> String {
        let Some(kept) = self.kept(id) else {
            return id.to_owned();
        };
        let told = kept.person_at(at_us).unwrap_or_else(|| {
            let same = |other: &&FaceKept| {
                !kept.guessed && !other.guessed && other.track == kept.track && other.id != id
            };
            let known = self
                .tracks
                .iter()
                .filter(same)
                .find_map(FaceKept::one_person);
            match kept.guessed {
                true => id,
                false => known.unwrap_or(&kept.track),
            }
        });
        told.to_owned()
    }

    /// Whose faces the eyes know now ([`FaceKept::is_called`]). One out of view keeps the name it had.
    pub(crate) fn named(&mut self, known: &[crate::known::KnownFace]) {
        let Some(now_us) = self.faces.as_ref().map(|(at, _)| *at) else {
            return;
        };
        for kept in self.tracks.iter_mut().filter(|kept| kept.seen == now_us) {
            let name = known.iter().find(|one| one.face == kept.id);
            if kept.is_called(name.map(|one| one.person.as_str()), now_us) {
                // A number is one person's alone.
                self.face_n = (self.face_n + 1).max(now_us);
                kept.n = self.face_n;
            }
        }
    }

    /// Whoever was in view as an earlier start last said it, at `left_us`: under the ids the eyes have for them still, their number, and since when. Another
    /// start of the eyes makes the ids nobody's ([`Self::eyes_boot`]); who it is then their prints say.
    pub(crate) fn faces_go_on(
        &mut self,
        people: Vec<WorldPerson>,
        nothing_forgotten: bool,
        left_us: u64,
    ) {
        for one in people {
            let (Some(face), Some(id)) = (one.face, one.ids.last()) else {
                continue;
            };
            // The name of a visit says to the microsecond when it began, and by which id.
            let name = one.visit.as_ref().and_then(|visit| {
                let (since, by) = visit.id.strip_prefix("visit-")?.split_once('-')?;
                Some((since.parse().ok()?, by.to_owned()))
            });
            let (since, visit) = name.unwrap_or_else(|| {
                let for_us = u64::from(one.here_s) * 1_000_000;
                (left_us.saturating_sub(for_us), one.track.clone())
            });
            self.face_n = self.face_n.max(face.n);
            let person = one.person.filter(|_| nothing_forgotten);
            self.tracks.push_back(FaceKept {
                id: id.clone(),
                n: face.n,
                guessed: one.track != *id,
                track: one.track,
                since,
                visit,
                seen: left_us,
                came: since,
                back: left_us,
                toward: one.toward_us,
                off: None,
                names: person.map(|id| (since, Some(id))).into_iter().collect(),
                away: one.away_s.map(|s| u64::from(s) * 1_000_000),
                was: face.was,
                places: VecDeque::new(),
                unlike: Vec::new(),
                body: None,
            });
        }
    }

    /// The start of the eyes' publisher a look came from, and whether it is another than before: that one counts
    /// its ids from one again, so the old ids are nobody's.
    pub(crate) fn eyes_boot(&mut self, boot: &str) -> bool {
        let another = !self.eyes_boot.is_empty() && self.eyes_boot != boot;
        if self.eyes_boot != boot {
            self.eyes_boot = boot.into();
            // Who sat there still does: only the ids are over.
            for kept in &mut self.tracks {
                kept.id.clear();
            }
        }
        another
    }

    /// The faces in view: each kept by its track, a face the eyes say
    /// follows another kept as that one, with when it came into view.
    pub(crate) fn faces(&mut self, faces: &Faces, at_us: u64, body: &crate::same_body::SameBody) {
        let mut seen = Vec::with_capacity(faces.faces.len());
        let near = |face: &&pai_msgs::Face| face.ymax - face.ymin >= pai_msgs::SOMEONE_TALL;
        if faces.faces.iter().any(|face| near(&face)) {
            // Not known how it is turned: then every place counts as looked at.
            let place = |turned| {
                let near = faces.faces.iter().filter(near);
                near.map(|face| Place {
                    across: face.middle_across(),
                    turned,
                })
                .collect()
            };
            self.places = self.turned(at_us).map(place).unwrap_or_default();
        }
        let before = self.faces.as_ref().map(|(at, _)| *at);
        let lost = self.lost(faces, at_us);
        for face in &faces.faces {
            let Some(id) = to_code(&face.id) else {
                continue;
            };
            if self.kept(&id).is_none() {
                // By the time it came, so that none is given again after `pai-world` begins anew.
                let new_n = at_us.max(self.face_n + 1);
                let followed = || self.kept(&to_code(face.follows.as_deref()?)?);
                // Told as the one it follows by its place, or as the one lost: the same stay, and never
                // whose face it is.
                let (n, track, since, away, guessed) = followed()
                    .map(|kept| (kept.n, kept.track.clone(), kept.since, kept.away, true))
                    .or_else(|| {
                        let (track, since, away) = lost.clone()?;
                        Some((new_n, track, since, away, true))
                    })
                    .unwrap_or_else(|| (new_n, id.clone(), at_us, None, false));
                self.face_n = self.face_n.max(n);
                let visit = self.visit_of(&id, &track, since);
                // Found anew under another id, they are turned the way they were till a look says otherwise.
                let before = self.tracks.iter().filter(|kept| kept.track == track);
                let toward = before
                    .max_by_key(|kept| kept.seen)
                    .and_then(|kept| kept.toward);
                self.tracks.push_back(FaceKept {
                    id: id.clone(),
                    n,
                    track,
                    since,
                    visit,
                    seen: at_us,
                    came: at_us,
                    back: at_us,
                    toward,
                    off: None,
                    names: Vec::new(),
                    away,
                    guessed,
                    was: Vec::new(),
                    places: VecDeque::new(),
                    unlike: Vec::new(),
                    body: None,
                });
            }
            let Some(kept) = self.tracks.iter_mut().find(|kept| kept.id == id) else {
                continue;
            };
            if Some(kept.seen) != before {
                kept.back = at_us;
            }
            kept.seen = at_us;
            match face.is_toward() {
                Some(true) => {
                    kept.off = None;
                    kept.toward = kept.toward.or(Some(at_us));
                }
                Some(false) => {
                    let off = *kept.off.get_or_insert(at_us);
                    if at_us.saturating_sub(off) >= crate::changes::HELD_US {
                        kept.toward = None;
                    }
                }
                None => {}
            }
            kept.body = body.of(face).or(kept.body);
            let wide = f64::from((face.xmax - face.xmin).clamp(0.0, 1.0));
            kept.places.push_back((at_us, middle_of(face), wide));
            while (kept.places.front()).is_some_and(|(at, ..)| at_us.saturating_sub(*at) > MOVED_US)
            {
                kept.places.pop_front();
            }
            seen.push(FaceSeen {
                id,
                track: kept.track.clone(),
                height: (face.ymax - face.ymin).clamp(0.0, 1.0),
                turned: face.turned_to_lamp(),
                speaking: face.speaking.map(|speaking| speaking.state),
                lips: face.speaking.and_then(|speaking| speaking.lips),
            });
        }
        // One a look missed keeps its track: whether an id is that face again,
        // or a new one follows it, is the eyes' to say. The oldest out of
        // view goes for room, the last one of a person or a number after all others.
        let in_look = |id: &String| {
            faces
                .faces
                .iter()
                .any(|f| to_code(&f.id).as_ref() == Some(id))
        };
        while self.tracks.len() > TRACKS_KEPT
            && let Some(gone) = (0..self.tracks.len())
                .filter(|&at| !in_look(&self.tracks[at].id))
                .min_by_key(|&at| (self.last_of(at), self.tracks[at].seen))
        {
            self.tracks.remove(gone);
        }
        seen.sort_by(|a, b| b.height.total_cmp(&a.height));
        if let Some(face) = faces
            .faces
            .iter()
            .max_by(|a, b| (a.ymax - a.ymin).total_cmp(&(b.ymax - b.ymin)))
        {
            self.face_at = Some((at_us, middle_of(face)));
        }
        self.faces = Some((at_us, seen));
        self.on_one_body();
        self.two_are_two();
    }

    /// A face on the body somebody had been seen on before goes on as theirs, since they came, however long they were without one and
    /// whoever else is new in the look. What the eyes know of the two comes before it, and it is a guess like one by the place.
    fn on_one_body(&mut self) {
        let seen = self.faces.iter().flat_map(|(_, seen)| seen);
        let mut in_look: Vec<(String, String)> = seen
            .map(|face| (face.id.clone(), face.track.clone()))
            .collect();
        for at in 0..in_look.len() {
            let (id, track) = &in_look[at];
            let Some(now) = self.kept(id).filter(|now| now.guessed || *track == *id) else {
                continue;
            };
            let theirs = (self.tracks.iter())
                .filter(|before| before.track != *track && now.on_the_body_of(before))
                .filter(|before| !in_look.iter().any(|(_, track)| *track == before.track))
                .filter(|before| {
                    let both = now.person().zip(before.person());
                    both.is_none_or(|(now, before)| now == before)
                })
                .max_by_key(|before| before.seen)
                .map(|before| (before.track.clone(), before.since, before.away));
            if let Some((theirs, since, away)) = theirs {
                self.tell_as(id, &theirs, since, away);
                for kept in self.tracks.iter_mut().filter(|kept| kept.id == *id) {
                    kept.guessed = true;
                }
                // One head can be found as two faces: only one of them is theirs.
                in_look[at].1 = theirs;
            }
        }
    }

    /// Whose body `body` is, as they are told: theirs whose face was last seen on it, of two at
    /// once theirs who has been there longer.
    fn whose_body(&self, body: Option<u64>) -> Option<&str> {
        let on_it = (self.tracks.iter()).filter(|kept| body.is_some() && kept.body == body);
        on_it
            .max_by_key(|kept| (kept.seen, std::cmp::Reverse(kept.since)))
            .map(|kept| kept.track.as_str())
    }

    /// Whether the one told as `track` is in view for certain, under another passing id than `but`. One taken for them by
    /// their place or by the time alone is somebody, and no proof that they are there.
    fn surely_here(&self, track: &str, but: &str) -> bool {
        let seen = self.faces.iter().flat_map(|(_, seen)| seen);
        let mut theirs = seen.filter(|one| one.track == track && one.id != but);
        theirs.any(|one| self.kept(&one.id).is_some_and(|kept| !kept.guessed))
    }

    /// Whose face has gone out of view, as of the look at `now_us` or just before it: each person once, where they were seen
    /// last under any of their numbers. Nobody while the camera is shut, nor whom it saw before that, nor whose `body` is still there.
    fn gone(&self, body: Option<u64>, now_us: u64) -> Vec<pai_msgs::WorldGone> {
        let looked = self.faces.as_ref().map(|(at, _)| *at);
        let Some(looked) = looked
            .filter(|at| now_us.saturating_sub(*at) <= crate::SEEN_US && *at > self.camera_shut_us)
        else {
            return Vec::new();
        };
        let person = |kept: &FaceKept| {
            let known = kept.person().filter(|id| pai_msgs::known::is_person_id(id));
            known.map(str::to_owned)
        };
        let here: Vec<&FaceKept> = self
            .tracks
            .iter()
            .filter(|kept| kept.seen == looked)
            .collect();
        let sits = self.whose_body(body);
        let is_here = |kept: &FaceKept| {
            let theirs = person(kept);
            sits == Some(kept.track.as_str())
                || self.surely_here(&kept.track, &kept.id)
                || here.iter().any(|one| {
                    one.n == kept.n
                        || one.was.contains(&kept.n)
                        || theirs.is_some() && person(one) == theirs
                })
        };
        let mut gone: Vec<&FaceKept> = (self.tracks.iter())
            .filter(|kept| kept.seen < looked && kept.seen > self.camera_shut_us && !is_here(kept))
            .collect();
        gone.sort_by_key(|kept| std::cmp::Reverse(kept.seen));
        let mut told: Vec<pai_msgs::WorldGone> = Vec::new();
        for kept in gone {
            let (Some((_, from, _)), Some((last_us, at, wide))) =
                (kept.places.front(), kept.places.back())
            else {
                continue;
            };
            let person = person(kept);
            // Seen again since, under another number: that is where they were last.
            let since = told.iter_mut().find(|one| {
                one.n == kept.n
                    || one.was.contains(&kept.n)
                    || person.is_some() && one.person == person
            });
            if let Some(since) = since {
                since.person = since.person.take().or(person);
                continue;
            }
            let share = |of: f64| (of * 100.0).round() / 100.0;
            told.push(pai_msgs::WorldGone {
                n: kept.n,
                was: kept.was.clone(),
                person,
                last_us: *last_us,
                at: *at,
                wide: share(*wide),
                moved: share(at.x - from.x),
            });
        }
        // They went before this start, and haven't been seen since under any number or as themselves.
        let again = |one: &pai_msgs::WorldGone| {
            self.tracks.iter().any(|kept| {
                kept.n == one.n
                    || kept.was.contains(&one.n)
                    || one.person.is_some() && person(kept) == one.person
            })
        };
        let before = self.gone_before.iter();
        told.extend(
            before
                .filter(|one| one.last_us > self.camera_shut_us && !again(one))
                .cloned(),
        );
        told.truncate(WorldView::PEOPLE_MOST);
        told
    }

    /// Whether `face` shows someone, or did in a look before: who was told stays, however unsure the
    /// detector gets of them.
    pub(crate) fn is_someone(&self, face: &pai_msgs::Face) -> bool {
        let had = |id: Option<&str>| {
            id.and_then(to_code)
                .is_some_and(|id| self.kept(&id).is_some())
        };
        face.shows_someone() || had(Some(&face.id)) || had(face.follows.as_deref())
    }

    /// Whose stay the one new face in this look goes on with, since when, and how long they had been
    /// away before it: theirs who was lost last, in this stay and less than [`STAY_US`] ago. Nobody's when two are new, or two were
    /// lost in the same look: it may be either's.
    fn lost(&self, faces: &Faces, at_us: u64) -> Option<(String, u64, Option<u64>)> {
        let kept = |id: Option<&str>| self.kept(&to_code(id?)?);
        let known =
            |face: &pai_msgs::Face| kept(Some(&face.id)).or_else(|| kept(face.follows.as_deref()));
        let new = faces.faces.iter().filter(|face| known(face).is_none());
        // With nobody at the lamp too: one across the room, whose face comes and goes. A stay that is over ends it below.
        if new.count() != 1 || self.here.is_none() {
            return None;
        }
        let in_look: Vec<&str> = faces
            .faces
            .iter()
            .filter_map(|face| Some(known(face)?.track.as_str()))
            .collect();
        let gone = || {
            let kept = self.tracks.iter();
            kept.filter(|kept| !in_look.contains(&kept.track.as_str()))
        };
        let last = gone().map(|kept| kept.seen).max()?;
        let mut theirs = gone().filter(|kept| kept.seen == last);
        let one = theirs.next()?;
        let alone = theirs.all(|other| other.track == one.track);
        let lately = last > self.stay_over && at_us.saturating_sub(last) < STAY_US;
        (alone && lately).then(|| (one.track.clone(), one.since, one.away))
    }

    /// The eyes know whose `face` is. One taken for a lost face that was somebody else's is told
    /// as itself from now on, since it came.
    pub(crate) fn knows(&mut self, face: &str, person: &str) {
        let Some(track) = self.kept(face).map(|kept| kept.track.clone()) else {
            return;
        };
        let anothers = self.tracks.iter().any(|kept| {
            kept.track == track && kept.id != face && kept.person().is_some_and(|had| had != person)
        });
        // The lost one's own ids keep the track.
        if anothers && track != face {
            self.as_itself(face);
        }
        self.known_again(face, person);
    }

    /// What goes with the id at `at`: somebody the eyes know, when it is the newest one kept of
    /// them, and else a number, when it is the newest under it that isn't only guessed. Without it
    /// they would be somebody new, whether a name or a print knows them again.
    fn last_of(&self, at: usize) -> (bool, bool) {
        let kept = &self.tracks[at];
        let later = || self.tracks.iter().skip(at + 1);
        (
            kept.person().is_some() && later().all(|other| other.person() != kept.person()),
            later().all(|other| other.track != kept.track || other.guessed),
        )
    }

    /// `face` is `person`'s, whom the eyes knew before under another id: they are the one they were
    /// then, however long ago.
    fn known_again(&mut self, face: &str, person: &str) {
        let theirs = |kept: &&FaceKept| {
            // An id from before the eyes began again is nobody's.
            !kept.id.is_empty() && kept.id != face && kept.person() == Some(person)
        };
        let before = self
            .tracks
            .iter()
            .filter(theirs)
            .max_by_key(|kept| kept.seen);
        if let Some(track) = before.map(|kept| kept.track.clone()) {
            self.goes_on_as(face, &track, false);
        }
    }

    /// The face with this passing id was here before under the id `was`, by the eyes' print of it:
    /// it goes on as that one. Not once the eyes know whose face it is, for a name beats a print,
    /// nor when the number `was` had was only guessed: a guess says nothing of another face.
    pub(crate) fn here_before(&mut self, id: &str, was: &str) {
        let (Some(now), Some(before)) = (self.kept(id), self.kept(was)) else {
            return;
        };
        if now.person().is_some() {
            return;
        }
        // Whom the one was only taken for, the other is taken for too, and no more: where they would be somebody new, and for as long as
        // the time alone is good enough to go on with. In a busy room nearly everybody is a guess at some time, and each who came back
        // after it was new. Beyond that a guess isn't handed on, or a stranger would keep somebody's number.
        let guessed = before.guessed;
        if guessed && (now.track != now.id || !self.same_stay(before.seen, now.came)) {
            return;
        }
        let track = before.track.clone();
        let mut numbers = before.was.clone();
        numbers.push(before.n);
        // Two faces in one look are two people, however alike.
        let both = self.surely_here(&track, id);
        // The eyes let go of every print as the camera shuts: nobody from before then is known again.
        let since = before.seen > self.camera_shut_us;
        if since
            && !both
            && !guessed
            && let Some(now) = self.tracks.iter_mut().find(|kept| kept.id == id)
        {
            numbers.retain(|n| *n != now.n && !now.was.contains(n));
            now.was.extend(numbers);
            let over = now.was.len().saturating_sub(TRACKS_KEPT);
            now.was.drain(..over);
        }
        // Whoever has their number in this look by the time alone is somebody else: the print says whose it is, as a name does
        // ([`Self::knows`]). Left so, the one who is back was new, and a stranger stayed them.
        let taken: Vec<String> = (self.faces.iter())
            .flat_map(|(_, seen)| seen)
            .filter(|one| one.track == track && one.id != id && !guessed && !both)
            .map(|one| one.id.clone())
            .collect();
        for face in taken {
            self.as_itself(&face);
        }
        self.goes_on_as(id, &track, guessed);
    }

    /// The face with this passing id is plainly none of those who had the ids `others`, by the eyes' prints of both. Taken
    /// for one of them by its place or by the time alone, it is told as itself, since it came. What was only guessed
    /// of another id says nothing here. A name beats a print where both have the same one. Alone it says whose this face
    /// is, and never that the unnamed one before it was theirs (Rooms 16).
    pub(crate) fn somebody_else(&mut self, id: &str, others: &[String]) {
        let not = |kept: &&FaceKept| !kept.guessed && others.contains(&kept.id);
        let of_them: Vec<&FaceKept> = self.tracks.iter().filter(not).collect();
        let Some(now) = self.kept(id) else { return };
        let named_alike =
            |other: &FaceKept| now.person().is_some() && other.person() == now.person();
        let of_them: Vec<&FaceKept> = of_them
            .into_iter()
            .filter(|other| !named_alike(other) && !now.on_the_body_of(other))
            .collect();
        let mistaken = now.guessed && of_them.iter().any(|other| other.track == now.track);
        let numbers: Vec<u64> = of_them.iter().map(|other| other.n).collect();
        let changed = now.unlike != numbers;
        let (had_none, came) = (now.unlike.is_empty(), now.came);
        let put_right = mistaken && self.as_itself(id);
        if !changed && !mistaken {
            return;
        }
        let mut n = None;
        for kept in self.tracks.iter_mut().filter(|kept| kept.id == id) {
            kept.unlike.clone_from(&numbers);
            n = Some(kept.n);
        }
        if let Some(n) = n {
            self.happened.unlike(n, &numbers);
            // Told as one of them, that may have been put right already.
            if had_none && !put_right && !numbers.is_empty() {
                let at_us = self.look_us();
                self.happened
                    .put_right((n, came), PutRightWhat::SomebodyElse, at_us);
            }
        }
    }

    /// Whether whoever `came` then, after one was last seen, may go on with their stay.
    fn same_stay(&self, seen_us: u64, came_us: u64) -> bool {
        seen_us > self.stay_over && came_us.saturating_sub(seen_us) < STAY_US
    }

    /// `face` is told as `track` from now on, by a name or a print: a guess that said so already is none
    /// any more, unless whom the print names was a guess (`guessed`). Their stay goes on if they were away for less than [`STAY_US`]. Not while that one is
    /// in view: two faces in one look are two people.
    fn goes_on_as(&mut self, face: &str, track: &str, guessed: bool) {
        for kept in &mut self.tracks {
            kept.guessed &= guessed || kept.id != face || kept.track != track;
        }
        let Some(now) = self.tracks.iter().find(|kept| kept.id == face) else {
            return;
        };
        let seen = self.faces.as_ref().map(|(_, seen)| seen);
        let in_look = seen.is_some_and(|seen| seen.iter().any(|face| face.track == track));
        let before = self
            .tracks
            .iter()
            .filter(|kept| kept.track == track && kept.id != face)
            .max_by_key(|kept| kept.seen);
        let Some(before) = before.filter(|_| now.track != track && !in_look) else {
            return;
        };
        let same_stay = self.same_stay(before.seen, now.came);
        let gone = before.seen;
        let told = (now.n, now.came);
        // A guess puts nothing right.
        let sure = !guessed;
        let (since, away) = match same_stay {
            true => (before.since, before.away),
            false => (now.came, Some(now.came.saturating_sub(gone))),
        };
        self.tell_as(face, track, since, away);
        for kept in self.tracks.iter_mut().filter(|kept| kept.id == face) {
            kept.guessed = guessed;
        }
        if sure {
            let at_us = self.look_us();
            self.happened
                .put_right(told, PutRightWhat::SameAsBefore, at_us);
        }
        if same_stay && !guessed {
            self.the_other_one(gone);
        }
    }

    /// Two were lost in the look at `gone`, and the eyes know now which of the new faces is the one:
    /// the other new face goes on with the other one's stay, as [`Self::lost`] could not say while
    /// it might have been either's, and like there only if they came within [`STAY_US`] of it.
    /// Nobody's when more than one is new, or was lost in that look. It is a guess too, which their
    /// own print or name undoes.
    fn the_other_one(&mut self, gone: u64) {
        let Some((_, seen)) = &self.faces else {
            return;
        };
        let in_look = |track: &str| seen.iter().any(|face| face.track == track);
        let mut lost = (self.tracks.iter())
            .filter(|kept| kept.seen == gone && !in_look(&kept.track))
            .map(|kept| (kept.track.clone(), kept.since, kept.away));
        let mut new = (self.tracks.iter())
            .filter(|kept| seen.iter().any(|face| face.id == kept.id))
            .filter(|kept| kept.track == kept.id && kept.person().is_none())
            .filter(|kept| kept.came > gone && kept.came - gone < STAY_US)
            .map(|kept| kept.id.clone());
        let ((Some((track, since, away)), None), (Some(face), None)) =
            ((lost.next(), lost.next()), (new.next(), new.next()))
        else {
            return;
        };
        self.tell_as(&face, &track, since, away);
        for kept in self.tracks.iter_mut().filter(|kept| kept.id == face) {
            kept.guessed = true;
        }
    }

    /// `face`, taken for a lost one, is told as itself from now on, since it came. Whether that puts right what was told.
    fn as_itself(&mut self, face: &str) -> bool {
        // A guess taken back puts nothing right where they had a number of their own: nothing was told as the other's.
        let own = |kept: &FaceKept| {
            let mut others = self.tracks.iter().filter(|other| other.id != kept.id);
            !others.any(|other| other.n == kept.n)
        };
        let Some((n, came, as_another)) = (self.kept(face)).map(|kept| {
            let told_as_theirs = !kept.guessed || !own(kept);
            (kept.n, kept.came, kept.track != kept.id && told_as_theirs)
        }) else {
            return false;
        };
        if as_another {
            let at_us = self.look_us();
            self.happened
                .put_right((n, came), PutRightWhat::NotTheOneBefore, at_us);
        }
        // The number, and how long the lost one was away, are not theirs.
        if self
            .tracks
            .iter()
            .any(|kept| kept.n == n && kept.id != face)
        {
            self.face_n += 1;
            for kept in self.tracks.iter_mut().filter(|kept| kept.id == face) {
                kept.n = self.face_n;
            }
        }
        for kept in self.tracks.iter_mut().filter(|kept| kept.id == face) {
            kept.was.clear();
        }
        self.tell_as(face, face, came, None);
        as_another
    }

    /// The passing id that the visit of `face` began with, told as `track` and there since `since`: that of the visit it goes on
    /// with, else its own. By `track` a visit had another name as soon as the eyes knew in a later look who had come back.
    fn visit_of(&self, face: &str, track: &str, since: u64) -> String {
        let goes_on =
            |kept: &&FaceKept| kept.id != face && kept.track == track && kept.since == since;
        let before = self
            .tracks
            .iter()
            .filter(goes_on)
            .max_by_key(|kept| kept.seen);
        before.map_or_else(|| face.to_owned(), |kept| kept.visit.clone())
    }

    /// When the eyes last looked.
    fn look_us(&self) -> u64 {
        self.faces.as_ref().map_or(0, |(at, _)| *at)
    }

    /// `face` is told as `track` from now on, there since `since`, and `away` before that.
    fn tell_as(&mut self, face: &str, track: &str, since: u64, away: Option<u64>) {
        let visit = self.visit_of(face, track, since);
        for kept in self.tracks.iter_mut().filter(|kept| kept.id == face) {
            (kept.track, kept.since, kept.guessed) = (track.to_owned(), since, false);
            kept.visit.clone_from(&visit);
            kept.away = away;
        }
        if let Some((_, seen)) = &mut self.faces {
            for face in seen {
                if let Some(kept) = self.tracks.iter().find(|kept| kept.id == face.id) {
                    face.track.clone_from(&kept.track);
                }
            }
        }
    }

    /// Two faces in one look are two people: when the lost one's own face is there again, the one
    /// taken for it is told as itself.
    fn two_are_two(&mut self) {
        let in_look = |kept: &&FaceKept| {
            let seen = self.faces.as_ref().map(|(_, seen)| seen);
            seen.is_some_and(|seen| seen.iter().any(|face| face.id == kept.id))
        };
        // Its own id, else whoever follows it by its place, else the first to come.
        let nearer = |kept: &FaceKept| {
            let mut others = self.tracks.iter().filter(|other| other.id != kept.id);
            let by_place = others.any(|other| other.n == kept.n);
            (kept.track != kept.id, !by_place, kept.came)
        };
        let taken: Vec<String> = self
            .tracks
            .iter()
            .filter(in_look)
            .filter(|kept| kept.track != kept.id)
            .filter(|kept| {
                self.tracks.iter().filter(in_look).any(|other| {
                    other.track == kept.track && other.id != kept.id && nearer(other) < nearer(kept)
                })
            })
            .map(|kept| kept.id.clone())
            .collect();
        for face in taken {
            self.as_itself(&face);
        }
    }

    /// The number of whoever had this passing `id` at `at_us`; none once somebody else has it.
    fn number_at(&self, id: &str, at_us: u64) -> Option<u64> {
        let kept = self.kept(id)?;
        (kept.came <= at_us || kept.person_at(at_us) == kept.person()).then_some(kept.n)
    }

    /// What is kept of a passing id.
    fn kept(&self, id: &str) -> Option<&FaceKept> {
        self.tracks.iter().find(|kept| kept.id == id)
    }
}

/// How far the sensor's carbon dioxide may be off, either way (Sensirion's page of the SEN63C). Two readings in a row differ by 15 at nine in ten.
const CO2_OFF_PPM: u16 = 100;

/// How the air feels, where it `felt` so a reading before. Worse it is by the reading; better only once the reading is under the mark by more than it may be off:
/// about 2,000 ppm it had been very stuffy and stuffy in turn 32 times an hour, and each time was an event, a thought and a question (the test lamp, 30 Dec,
/// #13196). What `air/state` says of a reading stays as it is.
fn still_feels(felt: AirFeel, air: &AirState) -> AirFeel {
    let much = |feel: AirFeel| match feel {
        AirFeel::Unknown => None,
        AirFeel::Fresh => Some(0),
        AirFeel::Fine => Some(1),
        AirFeel::Stuffy => Some(2),
        AirFeel::VeryStuffy => Some(3),
    };
    let most = AirFeel::of_co2(air.co2_ppm.map(|ppm| ppm.saturating_add(CO2_OFF_PPM)));
    let (Some(is), Some(was), Some(may)) = (much(air.feel), much(felt), much(most)) else {
        return air.feel;
    };
    if was.min(may) <= is {
        air.feel
    } else if was <= may {
        felt
    } else {
        most
    }
}

impl World {
    /// `body/posture`, from `pai-posture`.
    pub fn posture(&mut self, posture: &BodyPosture, at_us: u64) {
        let down = |stand| stand == pai_msgs::Stand::Folded;
        if let Some((_, was)) = self.grown.posture
            && down(was.stand) != down(posture.stand)
        {
            self.grown.motors_were = self
                .grown
                .motors
                .iter()
                .filter(|(at, _)| at_us.saturating_sub(*at) <= MOTORS_US)
                .flat_map(|(_, said)| &said.motors)
                .map(|motor| (motor.name.clone(), motor.temperature_c))
                .collect();
        }
        self.grown.posture = Some((at_us, *posture));
        let turns = &mut self.grown.turns;
        turns.push_back((at_us, posture.aim.yaw_rad));
        // As far back as a picture counts for anybody, with the one before that.
        while (turns.get(1)).is_some_and(|(at, _)| crate::here::HELD_US + at < at_us) {
            turns.pop_front();
        }
    }

    /// `body/motors`, from the body: how its motors are.
    pub fn motors(&mut self, motors: BodyMotors, at_us: u64) {
        if motors.check().is_ok() {
            self.grown.motors = Some((at_us, motors));
        }
    }

    /// `body/hand`, from the body: whether a hand pushes it. A change seen
    /// against a fresh reading is a `hand_on` or `hand_off` event; after a
    /// silence the first reading starts again, and only a push is told. It makes a stay longer and begins
    /// none: by its motors' load the body can't tell a hand from what it bumped into.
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
        self.somebody_felt(at_us);
        let contact = (touch.session_id.clone(), touch.contact_id);
        let same = |(_, its, was): &(u64, (String, u64), WorldTouch)| {
            *its == contact && was.source == Some(touch.source) && was.patted
        };
        let new = WorldTouch {
            kind: touch.gesture,
            ms_ago: 0,
            source: Some(touch.source),
            patted: self.grown.touch.as_ref().is_some_and(same),
        };
        self.grown.touch = Some((at_us, contact, new));
        self.grown.shown(at_us);
        self.grown.event(WorldEventKind::Touch, at_us, None);
    }

    /// A hand that pats the head (`controls/pet`): the newest touch is a pat from now on, and as new as
    /// its last stroke.
    pub fn patted(&mut self, pet: &pai_msgs::HeadPet, at_us: u64) {
        if !pet.enabled || pet.ended {
            return;
        }
        // The pads' own state counts no hand that pats, and one that rests is still there.
        let resting = pet
            .resting
            .then_some((pai_msgs::TouchSource::Head, Some(pet.contact_id)));
        if self.laid_pat.lie(resting.as_slice(), at_us) || resting.is_none() {
            self.somebody_felt(at_us);
        }
        if pet.resting {
            return;
        }
        let pat = WorldTouch {
            kind: pai_msgs::TouchGesture::Stroke,
            ms_ago: 0,
            source: Some(pai_msgs::TouchSource::Head),
            patted: true,
        };
        let contact = (pet.session_id.clone(), pet.contact_id);
        self.grown.pat_of = Some(contact.clone());
        self.grown.touch = Some((at_us, contact, pat));
        self.grown.shown(at_us);
    }

    /// A contact told on `controls/touch` is over: what it was, from when till when. That a hand is there, `touch` and
    /// `signals` say as it comes, and `world/events` too.
    pub fn touch_ended(&mut self, ended: &pai_msgs::TouchEnded, at_us: u64) {
        if !ended.enabled {
            return;
        }
        let its =
            |(session, id): &(String, u64)| (session, *id) == (&ended.session_id, ended.contact_id);
        let touched = pai_msgs::HappenedTouch {
            source: ended.source,
            gesture: ended.gesture,
            patted: ended.source == pai_msgs::TouchSource::Head
                && self.grown.pat_of.as_ref().is_some_and(its),
            lost: ended.lost,
        };
        let till = ended.ended_us.min(at_us);
        self.grown.happened.touched(touched, ended.began_us, till);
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
            self.grown.music_stopped_at = None;
            self.grown.no_music_since = None;
        }
        let playing = &mut self.grown.music;
        if lamps_own(own_voice, lamp_quiet) {
            if let Some(music) = playing {
                music.missed = None;
            }
            return;
        }
        if score > MUSIC_ABOVE {
            self.grown.no_music_since = None;
            // After so long under the lamp's words nobody knows whether it is the same music.
            playing.take_if(|music| at_us.saturating_sub(music.last) > MUSIC_UNSURE_US);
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
            if music.is_told() {
                self.grown.music_stopped_at = None;
            }
        } else if let Some(music) = playing {
            let missed = *music.missed.get_or_insert(at_us);
            if at_us.saturating_sub(missed) >= MUSIC_GAP_US {
                // Here alone it is known to have stopped, however long the lamp's own words went before.
                if music.is_told() {
                    self.grown.music_stopped_at = Some(music.last);
                }
                *playing = None;
                self.grown.no_music_since = Some(missed);
            }
        } else {
            self.grown.no_music_since.get_or_insert(at_us);
        }
    }

    /// Whether music plays in the room, as far as the ears can tell now: none of it is known only once as much of a pause has gone by as
    /// music may have, and of one just begun nobody knows yet whether it is music.
    fn music_plays(&self, now_us: u64) -> Option<bool> {
        let heard_us =
            (self.grown.scored_at).filter(|at| now_us.saturating_sub(*at) <= SOUND_US)?;
        match &self.grown.music {
            Some(music) => (music.is_told()
                && now_us.saturating_sub(music.last) <= MUSIC_UNSURE_US)
                .then_some(true),
            None => (self.grown.no_music_since)
                .filter(|since| heard_us.saturating_sub(*since) >= MUSIC_GAP_US)
                .map(|_| false),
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

    /// How light the eyes' picture is (`eyes/light`). When it turned is known only while they look
    /// on: had the camera been shut between, nobody saw it.
    pub fn eyes_light(&mut self, light: &EyesLight, at_us: u64) {
        let Some(dark) = light.dark else { return };
        let looked_on = |said: u64| at_us.saturating_sub(said) <= us(EyesLight::LASTS);
        let was = self.grown.light_seen.filter(|was| looked_on(was.said_us));
        let seen = match was.map(|was| was.seen) {
            Some(was) if was.dark == dark => was,
            Some(was) => SeenLight {
                dark,
                since_us: Some(at_us),
                before_us: was.since_us,
            },
            None => SeenLight {
                dark,
                since_us: None,
                before_us: None,
            },
        };
        self.grown.light_seen = Some(LightSeen {
            seen,
            said_us: at_us,
        });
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
        if self.grown.under_way.gesturing(began, at_us) {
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

    /// `air/state`. Not knowing isn't a way the air feels: nothing turns to it, nor from it. So since when is told by the last
    /// reading that knew: no older than `AIR_US`, or than `AIR_HELD_US` when only unknown readings, none `AIR_US` apart,
    /// came since (pai-air's hold over a breath). How it feels goes by [`still_feels`],
    /// and not by the reading alone.
    pub fn air(&mut self, air: &AirState, at_us: u64) {
        let gap = (self.grown.air).is_none_or(|(at, _)| at_us.saturating_sub(at) > AIR_US);
        if gap {
            self.grown.air_unbroken_since = Some(at_us);
        }
        let stuffy = |feel: AirFeel| matches!(feel, AirFeel::Stuffy | AirFeel::VeryStuffy);
        let unbroken = self.grown.air_unbroken_since;
        let holds = |at: u64| {
            let old = at_us.saturating_sub(at);
            old <= AIR_US || (old <= AIR_HELD_US && unbroken.is_some_and(|since| since <= at))
        };
        let knew = (self.grown.air_felt).filter(|(at, ..)| holds(*at));
        if let Some(dust) = air.dust {
            let dusty = dust == pai_msgs::AirDust::Dusty;
            let since = match self.grown.dust_said.filter(|(at, ..)| holds(*at)) {
                _ if !dusty => None,
                Some((_, true, since)) => since,
                Some(_) => Some(at_us),
                None => None,
            };
            self.grown.dust_said = Some((at_us, dusty, since));
        }
        let mut air = *air;
        if let Some((_, felt, _)) = knew {
            air.feel = still_feels(felt, &air);
        }
        self.grown.air = Some((at_us, air));
        if air.feel == AirFeel::Unknown {
            return;
        }
        let since = match knew {
            Some((_, feel, since)) if feel == air.feel => since,
            Some(_) => Some(at_us),
            None => None,
        };
        // Worse is no new beginning, nor is better while it is stuffy still.
        self.grown.stuffy_since = match knew {
            _ if !stuffy(air.feel) => None,
            Some((_, feel, _)) if stuffy(feel) => self.grown.stuffy_since,
            Some(_) => Some(at_us),
            None => None,
        };
        self.grown.air_felt = Some((at_us, air.feel, since));
    }

    /// What the lamp feels, as `expression/state` has it. One out of its bounds
    /// is not taken.
    pub fn mood(&mut self, mood: pai_msgs::Mood, at_us: u64) {
        if mood.check().is_ok() {
            self.grown.mood = Some((at_us, mood));
        }
    }

    /// `robot/health`, as a short code: `ok`, or the level and the worst
    /// part. And each part that isn't well, with its own words. Its `since_us`
    /// is when the first report of it came, and stays while it isn't well.
    pub fn health(&mut self, health: &Health, at_us: u64) {
        let level = health.level.as_str();
        let code = match health.items.first() {
            Some(worst) if health.level != Level::Ok => {
                to_code(&format!("{level}:{}", worst.name)).unwrap_or_else(|| level.into())
            }
            _ => level.into(),
        };
        self.grown.health = Some((at_us, code));
        self.grown.knows_its_name = (health.items.iter())
            .any(|item| item.name == "name" && matches!(item.level, Level::Ok | Level::Warn));
        let before = std::mem::take(&mut self.grown.unwell);
        let one = |name: &str, level: Level, says: &str, heard_us: u64| {
            let part = to_code(name)?;
            let since_us = before
                .iter()
                .find(|one| one.part == part)
                .map_or(heard_us, |one| one.since_us);
            let says = says.replace(char::is_control, " ");
            Some(SelfUnwell {
                part,
                level,
                says: pai_msgs::cut_whole_chars(&says, WorldSelf::SAYS_MOST).to_owned(),
                since_us,
            })
        };
        let items = health.items.iter().filter(|item| item.level != Level::Ok);
        self.grown.unwell = items
            .filter_map(|item| {
                let heard_us = at_us.saturating_sub(item.age_ms.saturating_mul(1_000));
                one(&item.name, item.level, &item.message, heard_us)
            })
            .chain(
                (health.missing.iter())
                    .filter_map(|name| one(name, Level::Stale, NEVER_REPORTED, at_us)),
            )
            .take(WorldSelf::LIST_MOST)
            .collect();
        let was_down = self.grown.down.take();
        let was = |part: &str| (was_down.iter().flatten()).find(|(its, _)| its == part);
        let down = (health.items.iter())
            .filter(|item| matches!(item.level, Level::Error | Level::Stale))
            .filter_map(|item| {
                let part = to_code(&item.name)?;
                let since =
                    was(&part).map_or(was_down.is_some().then_some(at_us), |(_, since)| *since);
                Some((part, since))
            });
        // One that has said nothing yet has not failed: it may only be starting. One that had failed before nobody has told as well again.
        let unheard = (health.missing.iter())
            .filter_map(|name| was(&to_code(name)?))
            .cloned();
        let down: Vec<_> = down.chain(unheard).collect();
        self.grown.condition = match (down.is_empty(), health.missing.is_empty()) {
            (false, _) => Some(pai_msgs::SelfCondition::Failed),
            (true, true) => Some(pai_msgs::SelfCondition::Well),
            (true, false) => None,
        };
        self.grown.down = Some(down);
        // The same health marker as the app and skills. The worst part may be another one.
        self.grown.air_not_fitted_at = health
            .items
            .iter()
            .find(|item| {
                item.name == "air"
                    && item.level == Level::Ok
                    && item
                        .message
                        .starts_with(pai_msgs::Verdict::NotFitted.words())
            })
            .and_then(|item| at_us.checked_sub(item.age_ms.saturating_mul(1_000)));
    }

    /// `gate/hold`.
    pub fn gate_hold(&mut self, hold: &GateHold, at_us: u64) {
        if hold.check().is_ok() {
            self.signals.hold(hold, at_us);
        }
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

    /// `setup/zone`: kept, and said again only when a person gives another.
    pub fn zone(&mut self, said: pai_msgs::SetupZone) {
        self.grown.zone = said.zone;
    }

    pub(crate) fn update_phase(&mut self, phase: Option<(u64, pai_msgs::FirstUpdatePhase)>) {
        self.grown.update = phase;
    }

    pub(crate) fn hearing_stopped(&mut self) {
        self.grown.heard_through = None;
    }

    /// A heartbeat alone can repeat the microphone's final stamp forever. One that goes back, as a stop word or an
    /// earlier line is still being read, takes nothing away from what was heard.
    pub(crate) fn heard_through(&mut self, until: u64, now: u64) {
        if until > now || self.grown.gate_since.is_none_or(|since| until <= since) {
            return;
        }
        let before = self.grown.heard_through;
        let moving = before.is_some_and(|(last, moving)| moving || until > last);
        let newest = before.map_or(until, |(last, _)| last.max(until));
        self.grown.heard_through = Some((newest, moving));
    }

    /// `setup/meeting`: kept, and said again when a fact of it comes true.
    pub fn meeting(&mut self, said: pai_msgs::SetupMeeting) {
        self.grown.meeting = Some(said);
    }

    /// `tasks/progress`, from `pai-tasks`: kept, and said again when anything in it changes.
    pub fn work(&mut self, said: pai_msgs::TasksProgress) {
        self.grown.happened.task_faces = said
            .tasks
            .iter()
            .filter_map(|work| {
                let line = work.cause.as_ref()?;
                if work.person.is_some()
                    || work.goal.is_none()
                    || work.line_us <= self.grown.happened.forgot_us
                {
                    return None;
                }
                let face = self
                    .grown
                    .happened
                    .task_faces
                    .get(line)
                    .copied()
                    .or_else(|| self.whose_line(line).0)?;
                Some((line.clone(), face))
            })
            .collect();
        let happened = &self.grown.happened;
        let voices = said.tasks.iter().filter_map(|work| {
            let line = happened.line_of(work)?;
            let known = happened.task_voices.get(line).copied();
            Some((line.clone(), known.or_else(|| happened.voice_of(line))?))
        });
        self.grown.happened.task_voices = voices.collect();
        self.grown.work_from = Some(pai_msgs::TasksFrom {
            store_id: said.store_id,
            since_us: said.since_us,
            boot: None,
        });
        self.grown.work = Some(said.tasks);
    }

    /// Which run of `pai-tasks` said it.
    pub(crate) fn work_by(&mut self, boot: &str) {
        if let Some(from) = &mut self.grown.work_from {
            from.boot = Some(boot.to_owned());
        }
    }

    /// `pai-tasks` is gone: how its work stands nobody knows until it says so again.
    pub fn tasks_gone(&mut self) {
        self.grown.work = None;
        self.grown.work_from = None;
    }

    /// `account/state`, from `pai-cloud`. It says how long, in whole seconds: since when is one time
    /// through a spell.
    pub fn account(&mut self, said: pai_msgs::AccountState, at_us: u64) {
        let before = self.grown.signed_out.map(|(_, since)| since);
        let since = || at_us.saturating_sub(said.for_s.saturating_mul(1_000_000));
        self.grown.signed_out = said
            .signed_out
            .then(|| (at_us, before.unwrap_or_else(since)));
    }

    /// `tasks/sign_in`, from `pai-tasks`: kept, and said again when anything in it changes.
    pub fn sign_in(&mut self, said: pai_msgs::TaskSignIn) {
        self.grown.sign_in = Some(said).filter(|said| said.id.is_some());
    }

    /// Who had a sign-in under way is gone.
    pub fn sign_in_gone(&mut self) {
        self.grown.sign_in = None;
    }

    /// `schedule/next`, from `pai-schedule`: every second.
    pub fn next(&mut self, said: pai_msgs::ScheduleNext, at_us: u64) {
        self.grown.timers = Some((at_us, said));
    }

    /// `consent/state`, from the voice: a seen-activity yes no longer said
    /// drops what the person is doing at once.
    pub fn consent(&mut self, consents: &ConsentState, at_us: u64) {
        let allowed = consents.allowed(consent::SEEN_ACTIVITY);
        // A no already kept at startup may be weeks old.
        self.grown.desk_off = consents.seen_activity.no.then(|| {
            self.desk_off(at_us).unwrap_or_else(|| pai_msgs::EyesShut {
                why: pai_msgs::EyesShutBy::Desk,
                since_us: self.seen_activity(at_us).then_some(at_us),
            })
        });
        self.grown.seen_activity = Some((at_us, allowed));
        if !allowed {
            self.drop_doing();
        }
    }

    /// `humans/doing`: taken only while the seen-activity yes holds, as [`Self::doing_now`].
    pub fn last_seen_doing(&mut self, doing: &pai_msgs::HumanDoing, at_us: u64) {
        if self.seen_activity(at_us) {
            self.signals.doing(doing, at_us);
        }
    }

    /// `humans/doing_more`: the same.
    pub fn seen_doing_more(&mut self, doing: &pai_msgs::HumanDoingMore, at_us: u64) {
        if self.seen_activity(at_us) {
            self.signals.doing_more(doing, at_us);
        }
    }

    /// `humans/posture`: the same.
    pub fn how_they_sit(&mut self, posture: &pai_msgs::HumanPosture, at_us: u64) {
        if self.seen_activity(at_us) {
            self.signals.posture(posture, at_us);
        }
    }

    /// When today began, by the lamp's own zone.
    pub fn today(&mut self, began_us: u64) {
        self.signals.today(began_us);
    }

    /// Whether the seen-activity yes holds at `now_us`: said, yes, and said
    /// within [`CONSENT_US`].
    fn seen_activity(&self, now_us: u64) -> bool {
        self.grown
            .seen_activity
            .is_some_and(|(at, allowed)| allowed && now_us.saturating_sub(at) <= CONSENT_US)
    }

    fn desk_off(&self, now_us: u64) -> Option<pai_msgs::EyesShut> {
        let (at, _) = self.grown.seen_activity?;
        self.grown
            .desk_off
            .filter(|_| now_us.saturating_sub(at) <= CONSENT_US)
    }

    fn drop_doing(&mut self) {
        self.signals.doing_gone();
        self.grown.happened.doing_gone();
        self.grown.facts.doing_gone();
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

    /// `world/doing` as of `now_us`, which a recording shows and no program goes by: the kind of the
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

    /// `attention/focus`, from `pai-attention`.
    pub fn focus(&mut self, focus: &FocusSeen, at_us: u64) {
        self.grown.focus = Some((at_us, focus.clone()));
    }

    /// `light/show`: the light at rest, and whose it is by the claim that
    /// asked for it.
    pub fn light_show(&mut self, show: &LightShow, at_us: u64, now_us: u64, now_unix_ms: u64) {
        let lit = self.grown.person_lit;
        if let Some(asked_ms) = show.person_at_ms
            && lit.is_none_or(|(at_ms, _)| at_ms != asked_ms)
        {
            let age_us = now_unix_ms.saturating_sub(asked_ms) * 1_000;
            self.grown.person_lit = Some((asked_ms, now_us.saturating_sub(age_us)));
        }
        let sign = (show.request.as_ref())
            .is_some_and(|request| LightOwner::is_a_sign(&request.claim.source));
        // The light a sign is shown over, as `pai-light` tells it: also one asked for while it is up (#13320).
        let under = show.under.as_ref().filter(|_| sign);
        if sign
            && under.is_none()
            && let Some((at, Some(under))) = &mut self.grown.light
            && under.whose != LightOwner::Person
            && lit == self.grown.person_lit
        {
            // Someone else's light is under it, and the person has set none since.
            *at = at_us;
            return;
        }
        let light = if let Some(request) = under.or(show.request.as_ref().filter(|_| !sign)) {
            let source = request.claim.source.as_str();
            // What it feels breathes in a light it chose. That is no other light, nor one it asked to move.
            let chosen = show.chosen.as_ref().filter(|_| !sign);
            let moves = request.pattern.filter(|_| chosen.is_none());
            let mut asked = WorldLight {
                light: chosen.unwrap_or(&request.light).clone(),
                pattern: moves.map(|pattern| pattern.kind),
                whose: LightOwner::of(source),
                skill: source.strip_prefix("skill:").and_then(to_code),
                asked_by: (request.id.as_ref()).and_then(|id| self.grown.happened.asked_by(id)),
                ask: request.id.clone(),
                since_us: Some(at_us),
                drawn: false,
            };
            // The same light of the same asker, asked for again, also under a
            // new id: since it began.
            if let Some((_, Some(was))) = &self.grown.light {
                // Shown for longer than what the lamp did is kept.
                if asked.ask == was.ask {
                    asked.asked_by = was.asked_by.clone().or(asked.asked_by);
                }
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
        } else if let (Some(light), Some(_), Some((_, since_us))) =
            (&show.person, show.person_at_ms, self.grown.person_lit)
        {
            Some(WorldLight {
                light: light.clone(),
                pattern: None,
                whose: LightOwner::Person,
                skill: None,
                ask: None,
                asked_by: None,
                since_us: Some(since_us),
                drawn: false,
            })
        } else {
            None
        };
        self.grown.breathes = (show.chosen.as_ref())
            .and(show.request.as_ref())
            .map(|request| request.light.clone());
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

    /// `light/sign`: what the ring shows over the light. The same one with other looks goes on; another, or none, ends it.
    pub fn light_sign(&mut self, sign: pai_msgs::LightSign, at_us: u64) {
        let same = |(_, was): &(u64, pai_msgs::LightSign)| {
            (was.what, was.since_us) == (sign.what, sign.since_us)
        };
        if !self.grown.sign.as_ref().is_some_and(same) {
            self.sign_over(at_us);
        }
        self.grown.sign = Some((at_us, sign));
    }

    /// The sign shown until `at_us` is over. The next one began as the ring took it, and nobody saw this one after that.
    fn sign_over(&mut self, at_us: u64) {
        if let Some((_, sign)) = self.grown.sign.take() {
            self.grown.happened.signed(sign, at_us);
        }
    }

    /// The hearing is gone, or began again: nobody will say what becomes of a line it was at. One whose
    /// words are there waits for the mind alone.
    pub fn hearing_gone(&mut self) {
        let pending = &self.pending;
        (self.open_lines).hearing_gone(|line| pending.iter().any(|whole| whole == line));
        self.signals.hearing_gone();
    }

    /// Which start of the hearing says the turns.
    pub fn hearing_boot(&mut self, boot: &str) {
        if self.hearing_boot != boot {
            boot.clone_into(&mut self.hearing_boot);
        }
    }

    /// The start of the hearing that still owes the words of a line that has ended. Another start
    /// never says them, and says nothing at all before somebody speaks.
    pub fn owed_by_hearing(&self) -> Option<&str> {
        let whole = |line: &str| self.pending.iter().any(|pending| pending == line);
        let owes = self.open_lines.owes_words(whole) || self.signals.owes_words();
        owes.then_some(self.hearing_boot.as_str())
    }

    /// The mind is gone, or began again: it judges each line once, so nobody will say whom one that
    /// has ended was for. One still being said the new one judges.
    pub fn mind_gone(&mut self) {
        self.open_lines.mind_gone();
    }

    /// `hearing/turn`: a pause begun is news. The hearing says a line's end again once its words are
    /// read, and somebody may be in their next one by then: that one is the room's turn.
    pub fn hearing_turn(&mut self, turn: &HearingTurn, at_us: u64) {
        let open = self.of_a_talk(at_us);
        let by = self.by_a_call_alone(at_us).map(str::to_owned);
        self.open_lines.told(turn, open, by.as_deref(), at_us);
        if self.open_lines.another_is_said(&turn.line, at_us) {
            return;
        }
        self.signals.turn(turn, at_us);
        let was = self.grown.turn.map(|(_, was)| was.state);
        self.grown.turn = Some((
            at_us,
            WorldTurn {
                state: turn.state,
                since_us: turn.since_us,
                of_a_talk: false,
                talk_without_it: false,
            },
        ));
        if turn.state == TurnState::Pausing && was != Some(TurnState::Pausing) {
            self.grown.event(WorldEventKind::Paused, at_us, None);
        }
    }

    /// `hearing/line`, once it is over: news when someone was turned to the
    /// lamp as it was said, as the line itself says (`faced`, contract 0.141).
    pub fn hearing_line(&mut self, line: &LineSeen, at_us: u64) {
        (self.grown.said).told(&line.line, line.worded, line.r#final, at_us);
        // Its second reading, or the voice telling it again: nobody spoke then.
        if self.grown.happened.was_heard(&line.line) {
            return;
        }
        if line.r#final && line.faced && pai_msgs::is_id(&line.line) {
            self.grown
                .event(WorldEventKind::FacedLine, at_us, Some(line.line.clone()));
        }
    }

    /// The line being said, and who the eyes see saying it so far.
    pub(crate) fn who_speaks(&mut self, now_us: u64) {
        if let Some((line, start_us, paused_us)) = self.signals.being_said() {
            let whose = |id: &str, at_us: u64| self.grown.whose(id, at_us);
            self.mouths
                .saying(&line, start_us, paused_us.unwrap_or(now_us), whose);
        }
    }

    /// `line` with who said it and whether somebody was turned to the lamp, by what the eyes saw. The
    /// hearing can't know; the old voice looks for itself, and its own word stands.
    pub(crate) fn seen_said(&mut self, line: &mut pai_msgs::HearingLine, at_us: u64) {
        // A computer may open a line; whoever says it says it aloud.
        if line.opened == Some(OpenedBy::Typed) {
            return;
        }
        let spoke_us = line.sound.map(|sound| u64::from(sound.for_ms) * 1_000);
        let end_us = spoke_us.map_or(at_us, |spoke| line.start_us.saturating_add(spoke));
        if let Some(face) = line.face.clone() {
            let seen_us = self.grown.kept(&face).map_or(end_us, |kept| kept.seen);
            let (who, at_us) = (line.who, end_us.min(seen_us));
            self.mouths
                .said(&line.line, SaidBy::Face { face, who, at_us });
        } else if line.r#final {
            let whose = |id: &str, at_us: u64| self.grown.whose(id, at_us);
            self.mouths.over(&line.line, line.start_us, end_us, whose);
        }
        line.seen_by = self.mouths.said_by(&line.line).and_then(SaidBy::told);
        line.not_by = self.not_by(&line.line);
        if let Some(SaidBy::Face { face, who, .. }) = self.mouths.said_by(&line.line) {
            (line.face, line.who) = (Some(face.clone()), *who);
        }
        line.faced |= line.r#final && self.mouths.faced(line.start_us, end_us);
    }

    /// The moment for the programs that act, its open line with who the eyes see saying it.
    fn signals_at(&self, now_us: u64, begun_us: u64) -> WorldSignals {
        let mut signals = self.signals.at(now_us, begun_us);
        signals.now = self.now_said.at(now_us);
        signals.now.room = self.looked_last();
        signals.now.eyes_run = Some(self.grown.eyes_boot.clone()).filter(|run| !run.is_empty());
        // With the slide or mute lifted, a continuing desk preference still holds.
        signals.eyes_shut = signals.eyes_shut.or_else(|| self.desk_off(now_us));
        signals.listening = self.grown.ears.at(now_us);
        signals.stirred_us = self.grown.seen_to_stir;
        signals.steps = self.steps.at(now_us);
        signals.gone = self.grown.gone(self.same_body.now(), now_us);
        let last = self.grown.stirred_at.max(self.grown.said.last_us());
        signals.rang = signals
            .rang
            .filter(|rang| rang.at_us >= begun_us && last.is_none_or(|at| at < rang.at_us));
        if let Some(line) = signals.line.as_mut()
            && let Some(by) = self.mouths.said_by(&line.line)
        {
            line.seen_by = by.told();
            line.not_by = self.not_by(&line.line);
            if let SaidBy::Face { face, who, .. } = by {
                (line.face, line.who) = (Some(face.clone()), *who);
            }
        }
        signals
    }

    /// The camera is open, or shut: the ids of the faces it saw are nobody's once it opens again.
    pub fn camera(&mut self, senses: &pai_msgs::GateSenses, at_us: u64) {
        if !self.signals.gate_open(at_us) || !senses.may_see() || senses.check().is_err() {
            (self.grown.gate_since, self.grown.ready_since) = (None, None);
            self.hearing_stopped();
        }
        if senses.may_see() && senses.check().is_ok() {
            self.grown.gate_since.get_or_insert(at_us);
        }
        self.signals.camera(senses, at_us);
        if !senses.may_see() {
            self.mouths.forget(at_us);
            self.grown.camera_shut_us = at_us;
        }
    }

    /// The same line for `happened`, with its words, once it is over.
    pub fn line_over(&mut self, line: &pai_msgs::HearingLine, at_us: u64) {
        self.signals.line(line);
        self.heard(line, at_us);
        if line.r#final {
            let (face_n, person) = self.whose_line(&line.line);
            let unseen = matches!(self.mouths.said_by(&line.line), Some(SaidBy::Unseen(_)));
            let list = &mut self.grown.happened;
            list.heard(line, unseen, face_n, person, at_us);
        }
        for known in &line.voices {
            let list = &mut self.grown.happened;
            let work = self.grown.work.as_deref().unwrap_or_default();
            let has_work = (work.iter()).any(|work| list.line_of(work) == Some(&known.of));
            list.voice_is(known, has_work);
        }
    }

    /// The numbers of the faces that were in view while `line` was said and didn't say it, where it is known that nobody there
    /// did: every number each of them has had.
    fn not_by(&self, line: &str) -> Vec<u64> {
        let Some(SaidBy::Unseen(there)) = self.mouths.said_by(line) else {
            return Vec::new();
        };
        let mut numbers: Vec<u64> = (there.iter())
            .filter_map(|id| self.grown.kept(id))
            .flat_map(|one| {
                let sure = |kept: &&FaceKept| kept.id == one.id || !kept.guessed && !one.guessed;
                let theirs = self
                    .grown
                    .tracks
                    .iter()
                    .filter(|kept| kept.track == one.track);
                theirs.filter(sure).map(|kept| kept.n)
            })
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    }

    /// The number and the person of the face that said `line`, each when it is known.
    fn whose_line(&self, line: &str) -> (Option<u64>, Option<String>) {
        let Some(SaidBy::Face { face, at_us, .. }) = self.mouths.said_by(line) else {
            return (None, None);
        };
        let number = self.grown.number_at(face, *at_us);
        (number, self.person_at(face, *at_us))
    }

    /// Who said a line that is over, or that nobody in view did, is known once its last second is read,
    /// after its words are told: its entry in `happened` says it from then on, also where another had been named, or
    /// one of whom that can't be told any more.
    pub(crate) fn told_late(&mut self, at_us: u64) {
        let whose = |id: &str, at_us: u64| self.grown.whose(id, at_us);
        let mut late = None;
        for line in self.mouths.told_late(whose) {
            let (n, person) = self.whose_line(&line);
            let not_by = self.not_by(&line);
            if let Some(by) = self.mouths.said_by(&line) {
                self.grown
                    .happened
                    .said_by(&line, by, (n, person), not_by, at_us);
            }
            // Said to the lamp, and only now it is known that nobody in view said it: a call by its name is over before one second
            // of lips is read.
            let to_it = self.to_it.iter().find(|(to_it, _)| *to_it == line);
            if let Some((_, judged_us)) = to_it
                && self.said_unseen(&line)
            {
                late = late.max(Some((*judged_us, line.clone())));
            }
        }
        if let Some((judged_us, line)) = late {
            self.somebody_heard(&line, judged_us, at_us);
        }
    }

    /// Memory's id for whoever had the passing id `face` at `at_us`, while the eyes know them. By what
    /// the eyes say alone: one taken for another keeps its `track`, and is nobody until the eyes know
    /// their own face.
    fn person_at(&self, face: &str, at_us: u64) -> Option<String> {
        let whose = self.grown.whose(face, at_us);
        let mut known = self.known_faces.iter();
        known.any(|known| known.person == whose).then_some(whose)
    }

    /// Whether the person of `face` was asked about it, if it is the one from a photo.
    fn photo_of(&self, face: &str) -> Option<PhotoAsk> {
        let (one, ask) = self.photo_face.as_ref()?;
        // The same person under another passing id, but by no guess: they are told of the photo and its name.
        let sure = |id: &str| self.grown.kept(id).filter(|kept| !kept.guessed);
        let same = || Some(sure(one)?.track == sure(face)?.track);
        (one == face || same() == Some(true)).then_some(*ask)
    }

    /// `call/verdict`: whether a line was for the lamp, once it is settled.
    pub fn verdict(&mut self, verdict: &pai_msgs::CallVerdict, at_us: u64) {
        for said in [&mut self.heard, &mut self.line_heard, &mut self.grown.said] {
            said.judged(verdict);
        }
        // One said again for the line's second reading: another line may have been judged since. By its better words it can say
        // something else than it did.
        if verdict.again.is_some() {
            if self.grown.happened.corrected(verdict) {
                self.taken_back(verdict, at_us);
            }
            return;
        }
        self.called(verdict, at_us);
        self.not_called(verdict);
        self.judged(verdict, at_us);
        self.grown.happened.judged(verdict);
        self.signals.verdict(verdict);
    }

    /// Memory forgot, as read at `at_us`: what was said before it goes. `told_us` is when memory
    /// told it, by which the view says which forget it knows of ([`WorldHappened::forgot_us`]).
    pub fn forget(&mut self, at_us: u64, told_us: u64) {
        self.forget_told_us = told_us;
        self.grown.happened.forget(at_us);
        for one in &mut self.grown.gone_before {
            one.person = None;
        }
        self.signals.lines_over(at_us);
        self.steps.forget(at_us);
        self.signals.doing_gone();
        self.grown.facts.doing_gone();
        // Never later than what was let go of.
        let told_us = told_us.min(at_us);
        // What others wrote says which forget it knows of by memory's own time too.
        self.signals.forget(told_us);
        self.grown.happened.knows(told_us);
        self.grown.happened.finds_forgotten(told_us);
        self.now_said.forget(at_us);
        self.grown.room.forgets(told_us);
    }

    /// A look of the lamp's own found something.
    pub fn found(&mut self, found: pai_msgs::LookFound) {
        self.grown.happened.found(found);
    }

    /// Where a look of the lamp's own looked, and what thing it found another there; its picture was taken at `wall_ms`.
    pub fn looked(&mut self, look: &pai_msgs::LookAt, wall_ms: u64) {
        self.grown.room.looked(look, wall_ms);
    }

    /// What the lamp knows of the place it stands in, a part of the world with a number of its own.
    pub fn room(&self) -> &pai_msgs::RoomKnown {
        self.grown.room.room()
    }

    /// Where it looks now, and when it last did: this goes with the picture of now, as it changes with each look.
    pub fn looked_last(&self) -> Option<pai_msgs::LookedLast> {
        self.grown.room.last()
    }

    /// It listens to every topic from `at_us` on: a forget from before is one its list knows of, as
    /// nothing said by then is in it, or is the open line. A start is no forget: what other programs
    /// say of themselves stays theirs to let go of.
    pub fn listens_from(&mut self, at_us: u64) {
        self.grown.happened.forget(at_us);
        self.grown.happened.knows(at_us);
        self.signals.lines_over(at_us);
    }

    /// The eyes looked at a picture taken at `at_us`.
    pub fn picture(&mut self, at_us: u64) {
        self.grown.happened.picture(at_us);
    }

    /// How the skills stand, as they last gave their list.
    pub fn skills_stand(
        &mut self,
        stand: Option<&std::collections::BTreeMap<String, pai_msgs::SkillNow>>,
    ) {
        self.now_said.skills(stand);
    }

    /// Whether the list has an entry of `kind` about `of`.
    pub(crate) fn tells(&self, kind: WorldEventKind, of: &str) -> bool {
        self.grown.happened.tells(kind, of)
    }

    /// Whether the list has just this find of a look.
    pub(crate) fn tells_find(&self, found: &pai_msgs::LookFound) -> bool {
        self.grown.happened.tells_find(found)
    }

    /// Whether the line `of` stands in the list with just these words.
    pub(crate) fn tells_line(&self, line: &pai_msgs::HearingLine) -> bool {
        self.grown.happened.tells_line(line)
    }

    /// `happened` alone, as [`World::view`] gives it.
    #[cfg(test)]
    pub fn happened(&mut self) -> WorldHappened {
        self.grown.happened.told()
    }

    /// What an earlier start last said, as the bus kept it, if it's of this start of the lamp: the world goes on from there with all that no program says
    /// a second time. `mark` is memory's of its newest forget: only where it is the one that start knew was nothing forgotten in between. Whether that is so.
    pub fn takes_up(&mut self, left: WorldView, mark: Option<&str>, now_us: u64) -> bool {
        let left_us = left.state.at_ms * 1_000;
        let sound = |list: &WorldHappened| list.n <= now_us && list.check().is_ok();
        let Some(list) = left.happened.filter(sound).filter(|_| left_us <= now_us) else {
            return false;
        };
        let nothing_forgotten = mark.is_some() && list.forgot_mark.as_deref() == mark;
        self.grown
            .happened
            .take_up(list, !nothing_forgotten, left_us, now_us);
        let ago = |ms: Option<u64>| ms.map(|ms| left_us.saturating_sub(ms * 1_000));
        if let Some(heard) = &left.heard {
            let to_it_us = ago(heard.said_to_it_ms_ago);
            (self.grown.said).since_before(ago(heard.spoke_ms_ago), to_it_us);
            self.grown.called_at = ago(heard.called_ms_ago);
            self.grown.laughed_at = ago(heard.laughed_ms_ago);
        }
        if let Some(seen) = &left.seen {
            let at = ago(seen.face_ms_ago).zip(seen.face_at);
            self.grown.face_at = at;
            self.grown.hand_raised_at = ago(seen.raised_hand_ms_ago);
        }
        self.words_end_at = ago(left.state.lamp_last_spoke_ms_ago);
        self.words_kind = left.state.lamp_last_spoke_kind;
        self.grown.looks_since = left
            .watching_s
            .map(|s| left_us.saturating_sub(s * 1_000_000));
        if let Some(air) = &left.air
            && let Some(dust) = air.dust
        {
            let dusty = dust == pai_msgs::AirDust::Dusty;
            self.grown.dust_said = Some((left_us, dusty, air.dusty_since_us));
        }
        if let Some(air) = left.air.filter(|air| air.feel != AirFeel::Unknown) {
            self.grown.air_felt = Some((left_us, air.feel, air.since_us));
            self.grown.stuffy_since = air.stuffy_since_us;
        }
        if let Some(lamp) = left.lamp {
            self.grown.last = lamp.last.into();
            self.grown.passed = lamp.passed.into();
            let failed = lamp.condition == Some(pai_msgs::SelfCondition::Failed);
            let down = (lamp.unwell.iter())
                .filter(|one| failed && one.level != Level::Warn && one.says != NEVER_REPORTED)
                .map(|one| (one.part.clone(), lamp.failed_since_us));
            self.grown.down = lamp.health.is_some().then(|| down.collect());
            self.grown.unwell = lamp.unwell;
            let motors = lamp.motors.into_iter().flat_map(|said| said.motors);
            self.grown.motors_were = motors
                .filter_map(|motor| Some((motor.name, motor.was_c?)))
                .collect();
        }
        self.stay_goes_on(left.here);
        if let Some(mut signals) = left.signals {
            self.grown.gone_before = std::mem::take(&mut signals.gone);
            for one in &mut self.grown.gone_before {
                one.person = one.person.take().filter(|_| nothing_forgotten);
            }
            self.grown.seen_to_stir = signals.stirred_us;
            self.grown.stirred_at = signals.stirred_us;
            self.grown.eyes_boot = signals.now.eyes_run.clone().unwrap_or_default();
            self.signals.take_up(signals);
        }
        self.grown
            .faces_go_on(left.people, nothing_forgotten, left_us);
        nothing_forgotten
    }

    /// Whoever was here an hour hasn't just come, and since when nobody was here is known still. How they were heard or felt is told anew.
    fn stay_goes_on(&mut self, here: Option<WorldHere>) {
        let Some(here) = here else { return };
        self.unseen_since = here.unseen_since_us;
        self.grown.unseen_since = here.unseen_since_us.filter(|_| here.someone);
        self.grown.left_us = here.last_sign_us.filter(|_| !here.someone);
        self.seen_empty = here.seen_empty;
        // Whoever was there by sight had come to the lamp, and needn't come once more: they sit where they sat. Not so where the stay rested on its own look,
        // or on a voice or a hand with nobody in view: who is seen next has yet to come.
        let unseen = here.unseen_since_us.is_some() && here.heard_us.or(here.felt_us).is_some();
        self.came_to_it = here.someone && here.looked_us.is_none() && !unseen;
        if let Some(heard_us) = here.heard_us.or(here.last_heard_us) {
            self.unseen_here = Some(crate::here::Unseen::heard(None, heard_us));
        }
        self.grown.here = Some(WorldHere {
            heard_us: None,
            felt_us: None,
            looked_us: None,
            unseen_since_us: None,
            last_sign_us: None,
            last_heard_us: None,
            seen_empty: false,
            ..here
        });
    }

    /// What the room was, as an earlier start last said it. Where a forget may have come since, without its things.
    pub fn takes_up_room(&mut self, room: pai_msgs::RoomKnown, nothing_forgotten: bool) {
        self.grown.room.take_up(room, nothing_forgotten);
    }

    /// Memory's mark of its newest forget, as it says it each second. Another one is a forget, also where its event was missed. Was that told since the mark
    /// was last said, it is the same forget: what was said behind it, till the mark came, stays.
    pub fn forgot_mark(&mut self, mark: &str, at_us: u64, told_us: u64) {
        let since_us = std::mem::replace(&mut self.marked_us, told_us);
        if self.grown.happened.marked(mark) && self.forget_told_us <= since_us {
            self.forget(at_us, told_us);
        }
    }

    /// The numbers of `happened` and of the steps go on from `n`.
    pub fn happened_after(&mut self, n: u64) {
        self.grown.happened.after(n);
        self.steps.after(n);
    }

    /// `body/gesture`: what the body plays now.
    pub fn gesture(&mut self, gesture: &BodyGesture, at_us: u64) {
        self.grown.under_way.gesture(gesture, at_us);
    }

    /// `act/turns`: an act of the library's begins, or will once what has the body ends: `pai-act` says
    /// `follows` of that one and no more when it does begin.
    ///
    /// Of any other: in which line a person asked for it.
    pub fn act_turn(&mut self, turn: &pai_msgs::ActTurn) {
        if let Some(by) = &turn.asked_by {
            self.grown.happened.asked(&turn.id, by);
            // Its light may show already.
            if let Some((_, Some(light))) = &mut self.grown.light
                && light.ask.as_ref() == Some(&turn.id)
            {
                light.asked_by = Some(by.clone());
            }
        }
        if turn.kind != pai_msgs::ActionKind::Act
            || !matches!(turn.turn.as_str(), "given" | "follows")
            || self.grown.acts.contains(&turn.id)
        {
            return;
        }
        // Told on another topic than its pieces' ends, so one of those may have come first.
        self.grown.no_piece_of(&turn.id);
        // One act plays at a time, so an older one than those told has no piece left to end.
        self.grown.acts.push_back(turn.id.clone());
        while self.grown.acts.len() > WorldSelf::LAST_MOST {
            self.grown.acts.pop_front();
        }
    }

    /// `act/progress`: how each of the lamp's own acts goes, and what it came to.
    pub fn act_goes(&mut self, act: &pai_msgs::ActProgress) {
        self.grown.under_way.act_goes(act);
        if let Some(end) = act.end() {
            self.outcome(&end);
        }
    }

    /// `pai-act` began again.
    pub fn acts_gone(&mut self) {
        self.grown.under_way.acts_gone();
    }

    /// The body is gone, in the middle of a move or not.
    pub fn body_gone(&mut self, at_us: u64) {
        self.grown.under_way.body_gone(at_us);
    }

    /// `mind/decision`: what the talk made of a line.
    pub fn decision(&mut self, decision: &crate::contract::MindDecision, at_us: u64) {
        self.grown.happened.decision(decision, at_us);
    }

    /// What an act came to, a skill's run or work among them.
    fn outcome(&mut self, outcome: &RobotOutcome) {
        self.grown.under_way.moved(outcome);
        self.grown.outcome(outcome);
    }

    /// The events since the last take, oldest first.
    pub fn take_events(&mut self) -> Vec<WorldEvent> {
        std::mem::take(&mut self.grown.events)
    }

    /// The moment with Brain v3's parts, as of `now_us`. What changed in it
    /// since the last one waits in [`World::take_events`].
    /// Since when somebody has a part in the talk, which is `open` or not ([`WorldHeard::talks_us`]).
    fn talks_us(&mut self, open: bool, now_us: u64) -> Option<u64> {
        let called =
            (self.called_at).is_some_and(|at| now_us.saturating_sub(at) <= crate::CALL_CARRIES_US);
        let answers = self.signals.at(now_us, now_us).talk.is_some();
        let said_us = self.grown.said.last_to_it_us();
        let (since, had) = self
            .grown
            .talk_open
            .filter(|_| open)
            .unwrap_or((now_us, None));
        let theirs = called || answers || said_us.is_some_and(|at| at >= since);
        let talks_us = had.or(theirs.then_some(now_us)).filter(|_| open);
        self.grown.talk_open = open.then_some((since, talks_us));
        talks_us
    }

    pub fn view(&mut self, now_us: u64, quiet_hours: bool) -> WorldView {
        let begun_at = *self.begun_at.get_or_insert(now_us);
        let state = self.snapshot(now_us, quiet_hours);
        let fresh = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        // The program that draws is gone: its sign ended when it was last said.
        if let Some(said_us) = (self.grown.sign.as_ref())
            .map(|(at, _)| *at)
            .filter(|at| !fresh(*at, LIGHT_US))
        {
            self.sign_over(said_us);
        }
        let talks_us = self.talks_us(state.conversation_open, now_us);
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
                waits_for_hand: posture.waits_for_hand,
            });
        let hand = grown
            .hand
            .filter(|(at, _, _)| fresh(*at, HAND_US))
            .map(|(_, pushed, since_us)| pai_msgs::SelfHand { pushed, since_us });
        let motors = grown
            .motors
            .as_ref()
            .filter(|(at, _)| fresh(*at, MOTORS_US))
            .map(|(_, said)| pai_msgs::SelfMotors {
                motors: said
                    .motors
                    .iter()
                    .map(|motor| pai_msgs::SelfMotor {
                        name: motor.name.clone(),
                        temperature_c: motor.temperature_c,
                        was_c: grown
                            .motors_were
                            .iter()
                            .find(|(name, _)| *name == motor.name)
                            .map(|(_, was)| *was),
                    })
                    .collect(),
                folds_at_c: said.folds_at_c,
            });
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
                        asked_by: None,
                        since_us: None,
                        drawn: false,
                    })
                })
            })
            .map(|light| WorldLight {
                drawn: grown.drawn.as_ref().is_some_and(|(at, drawn)| {
                    let shown = grown.breathes.as_ref().unwrap_or(&light.light);
                    fresh(*at, LIGHT_US) && drawn == shown
                }),
                ..light
            });
        let touch = grown.touch.as_ref().map(|(at, _, touch)| WorldTouch {
            ms_ago: now_us.saturating_sub(*at) / 1_000,
            ..*touch
        });
        let air = grown
            .air
            .filter(|(at, air)| {
                fresh(*at, AIR_US)
                    && (air.pm2_5.is_some()
                        || air.co2_ppm.is_some()
                        || air.temperature.is_some()
                        || air.humidity.is_some())
            })
            .map(|(_, air)| WorldAir {
                feel: air.feel,
                co2_ppm: air.co2_ppm,
                pm2_5_ug_m3: air.pm2_5,
                dust: air.dust,
                pm2_5_times_dust_mark: air.pm2_5_times_dust_mark,
                inside_warm_lamp_base_celsius: air.temperature,
                inside_warm_lamp_base_humidity_percent: air.humidity,
                since_us: (grown.air_felt.filter(|(_, feel, _)| *feel == air.feel))
                    .and_then(|(.., since)| since),
                stuffy_since_us: grown.stuffy_since.filter(|_| air.feel != AirFeel::Unknown),
                dusty_since_us: (grown.dust_said)
                    .filter(|_| air.dust == Some(pai_msgs::AirDust::Dusty))
                    .and_then(|(.., since)| since),
            });
        let turn = grown
            .turn
            .filter(|(at, turn)| {
                turn.state != TurnState::Ended && fresh(*at, crate::contract::TURN_US)
            })
            .map(|(_, turn)| WorldTurn {
                of_a_talk: self.open_lines.said_in_a_talk(now_us),
                talk_without_it: self.of_a_talk(now_us),
                ..turn
            });
        let here = grown.here.filter(|_| {
            self.presence
                .is_some_and(|(at, _)| fresh(at, crate::PRESENCE_US))
        });
        let unseen = self.unseen_here;
        let last_sign_us = (self.unseen_since)
            .filter(|_| !unseen.is_some_and(|unseen| unseen.here(now_us)))
            .map(|since| unseen.map_or(since, |unseen| since.max(unseen.last_us())));
        let still = unseen.filter(|unseen| unseen.here(now_us));
        let here = here.map(|here| WorldHere {
            // As long as they are there themselves, whoever else is.
            heard_us: (still.filter(|_| here.someone))
                .and_then(|still| still.heard_us())
                .filter(|heard| *heard >= here.since_us),
            felt_us: (still.filter(|_| here.someone))
                .and_then(|still| still.felt_us())
                .filter(|felt| *felt >= here.since_us),
            looked_us: self.by_look_us.filter(|_| here.someone),
            unseen_since_us: self.unseen_since,
            last_sign_us,
            // From when they are no longer taken to be there: the stay goes on for a minute more, and in that minute "people
            // have talked, not to you" was told without what they had said to it (Builder 3 on #13038).
            last_heard_us: (unseen.filter(|_| last_sign_us.is_some() || !here.someone))
                .and_then(|unseen| unseen.heard_us()),
            seen_empty: self.seen_empty,
            ..here
        });
        let people = self.people(&state, now_us);
        let waiting = self.waiting();
        let grown = &self.grown;
        let mood = grown
            .mood
            .as_ref()
            .filter(|(at, _)| fresh(*at, pai_msgs::MOOD_LASTS_US));
        // `felt` too: it stays on the lamp, and a skill is given it only with
        // the face-expressions yes (`Mood::for_skills`).
        let mood = mood.map(|(_, mood)| pai_msgs::Mood {
            felt: mood.felt_at(now_us).cloned(),
            ..mood.clone()
        });
        let health = grown
            .health
            .as_ref()
            .filter(|(at, _)| fresh(*at, HEALTH_US))
            .map(|(_, code)| code.clone());
        let unwell = match health {
            Some(_) => grown.unwell.clone(),
            None => Vec::new(),
        };
        let down = grown.down.as_ref().filter(|_| health.is_some());
        let condition = grown.condition.filter(|_| down.is_some());
        let failed_since_us = down.and_then(|down| down.iter().filter_map(|(_, at)| *at).max());
        let burns = (light.as_ref())
            .is_some_and(|light| light.light.on && light.whose != LightOwner::Skill);
        let light_for = (here.filter(|_| burns)).map(|here| match here.someone {
            true => pai_msgs::LightFor::Somebody,
            false => pai_msgs::LightFor::Nobody,
        });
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
                    line: focus.line.clone(),
                })
            });
        let ago = |at: u64| now_us.saturating_sub(at) / 1_000;
        let sound_known = grown.scored_at.is_some_and(|at| fresh(at, SOUND_US));
        let music = (grown.music.as_ref())
            .filter(|music| sound_known && music.is_told() && fresh(music.last, MUSIC_UNSURE_US));
        let heard = WorldHeard {
            laughed_ms_ago: grown
                .laughed_at
                .filter(|at| fresh(*at, WorldHeard::LAUGH_KEPT_MS * 1_000))
                .map(ago),
            spoke_ms_ago: grown.said.last_us().map(ago),
            called_ms_ago: grown.called_at.map(ago),
            said_to_it_ms_ago: grown.said.last_to_it_us().map(ago),
            talks_us,
            music_playing_s: music.map(|music| now_us.saturating_sub(music.since) / 1_000_000),
            music_stopped_ms_ago: grown.music_stopped_at.filter(|_| sound_known).map(ago),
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
            light: grown
                .light_seen
                .filter(|light| fresh(light.said_us, us(EyesLight::LASTS)))
                .map(|light| light.seen),
        };
        let seen = (seen != WorldSeen::default()).then_some(seen);
        // Somebody's line being told shows it as well: the stamp waits for its words. One that began before the gate
        // opened says nothing of this opening (Arena).
        let signals = self.signals_at(now_us, begun_at);
        let said_now = turn.zip(grown.gate_since);
        let hears = signals.camera
            && (said_now.is_some_and(|(turn, since)| turn.since_us >= since)
                || grown.heard_through.is_some_and(|(at, moving)| {
                    moving && fresh(at, us(pai_msgs::HearingHeard::LASTS))
                }));
        let speaks = (self.voice).is_some_and(|(at, _)| fresh(at, crate::VOICE_STATE_US));
        let knows_its_name = health.is_some() && grown.knows_its_name;
        let ready = hears && knows_its_name && speaks && self.signals.talk_is_there(now_us);
        let ready_us = grown.ready_since.or(ready.then_some(now_us));
        let meeting = grown.meeting.filter(pai_msgs::SetupMeeting::open);
        let mut view = WorldView {
            state,
            people,
            here,
            turn,
            lamp: Some(WorldSelf {
                doing: grown.under_way.doing(),
                last: grown.last.iter().cloned().collect(),
                passed: grown.passed.iter().cloned().collect(),
                mood,
                health,
                unwell,
                condition,
                failed_since_us,
                posture,
                waiting,
                hand,
                motors,
                light,
                light_for,
                sign: (grown.sign.as_ref())
                    .map(|(_, sign)| sign.clone())
                    .filter(|sign| sign.what.is_some()),
                timers: (grown.timers.as_ref())
                    .filter(|(at, _)| fresh(*at, TIMERS_US))
                    .map(|(_, said)| said.clone()),
                tasks: grown.work.clone(),
                tasks_from: grown.work_from.clone(),
                ready: Some(ready),
                ready_us,
                meeting,
                first_start: meeting.map(|met| {
                    use pai_msgs::{EyesShutBy, FirstHearing};
                    let hearing = match signals.eyes_shut.map(|shut| shut.why) {
                        Some(EyesShutBy::Slide) => FirstHearing::Slide,
                        Some(EyesShutBy::Mute) => FirstHearing::Muted,
                        _ if hears => FirstHearing::Listening,
                        _ => FirstHearing::Starting,
                    };
                    let update = grown
                        .update
                        .filter(|(until, _)| met.updating && now_us < *until)
                        .map(|(_, phase)| phase);
                    pai_msgs::FirstStart { hearing, update }
                }),
                sign_in: grown.sign_in.clone(),
                // Nobody saying it any more is no word that it is signed out.
                signed_out_since_us: (grown.signed_out)
                    .filter(|(at, _)| fresh(*at, ACCOUNT_US))
                    .map(|(_, since)| since),
            }),
            touch,
            air,
            air_unavailable: if air.is_some() {
                None
            } else if grown
                .air_not_fitted_at
                .is_some_and(|at| fresh(at, HEALTH_US))
            {
                Some(pai_msgs::AirUnavailable::SensorNotFitted)
            } else {
                Some(pai_msgs::AirUnavailable::NoReadingNow)
            },
            hold,
            focus,
            heard,
            seen,
            news: None,
            // Not from when this program began, nor while the eyes say nothing: nobody watches then.
            watching_s: (self.grown.looks_since)
                .filter(|_| (self.seen_here).is_some_and(|(at, _)| fresh(at, crate::PRESENCE_US)))
                .map(|since| now_us.saturating_sub(since) / 1_000_000),
            zone: self.grown.zone.clone(),
            signals: Some(signals),
            // Said by the program, once each part is out (contract 0.600).
            parts: None,
            happened: None,
            unknown: Vec::new(),
        };
        let called = self
            .called_at
            .is_some_and(|at| fresh(at, crate::CALL_CARRIES_US));
        let person_in = called || view.turn.is_some();
        let moved_us = self.signals.moved_us(now_us);
        let sits = self
            .grown
            .whose_body(self.same_body.now())
            .map(str::to_owned);
        for (kind, about, since, told, found) in
            (self.grown.changes).take(&view, person_in, moved_us, sits.as_deref(), now_us)
        {
            let face = (about.as_deref()).and_then(|track| self.grown.face_of(track, &view.people));
            let face = face.map(|(n, away_s)| HappenedFace {
                n,
                away_s: away_s.filter(|_| kind == WorldEventKind::Known),
            });
            if told != Told::EventsAlone {
                // What a face is found with is no movement of theirs.
                if !found {
                    self.grown.stirs(kind, since.min(now_us));
                }
                self.grown.keep(kind, now_us, about.clone(), since, face);
            }
            if told != Told::LampAlone {
                self.grown.tell(kind, now_us, about, since);
            }
        }
        for person in &mut view.people {
            let again = self.grown.changes.again_us(&person.track);
            person.again_us = again.filter(|_| person.turned.is_some());
            self.grown.happened.seen_turned(person, now_us);
        }
        // Last: a change seen in this look is news in it, and has happened.
        self.grown.ready_since = ready_us;
        view.news = self.grown.news(now_us);
        let music = self.music_plays(now_us);
        for (turned, since_us) in self.grown.facts.turned(&view, music) {
            self.grown
                .happened
                .turned(turned, since_us.min(now_us), now_us);
        }
        view.happened = Some(self.grown.happened.told());
        let picture = view.happened.as_ref().and_then(|list| list.picture);
        if let Some(signals) = &mut view.signals {
            // Of eyes that are shut there is none to be had.
            signals.now.picture =
                picture
                    .filter(|_| signals.camera)
                    .map(|one| pai_msgs::PictureAt {
                        at_us: one.at_us,
                        call: pai_msgs::camera_glimpse::SERVICE.to_owned(),
                    });
        }
        view.unknown = self.unknown(&view, now_us);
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
                // By their own face: a number from before the eyes began again may be given anew.
                let kept = self.grown.kept(&face.id);
                let since = kept.map_or(now_us, |kept| kept.since);
                let person = self.person_at(&face.id, now_us);
                let away = kept.and_then(|kept| kept.away);
                let ids: Vec<String> = self
                    .grown
                    .tracks
                    .iter()
                    .filter(|kept| kept.track == face.track && !kept.id.is_empty())
                    .map(|kept| kept.id.clone())
                    .collect();
                let own = self.grown.kept(&face.id).map(|own| WorldFace {
                    n: own.n,
                    was: own.was.clone(),
                    ids: (self.grown.tracks.iter())
                        .filter(|kept| kept.n == own.n && !kept.id.is_empty())
                        .map(|kept| kept.id.clone())
                        .collect(),
                });
                WorldPerson {
                    face: own,
                    track: face.track.clone(),
                    // Theirs by the face the eyes matched, wherever they are in the picture.
                    away_s: away
                        .filter(|_| person.is_some())
                        .map(|away| u32::try_from(away / 1_000_000).unwrap_or(u32::MAX)),
                    person,
                    ids,
                    known: nearest && known,
                    familiar: if nearest { familiar } else { None },
                    near: face.height >= NEAR_SHARE,
                    facing: face.turned == Some(true),
                    turned: face.turned.map(|to| match to {
                        true => pai_msgs::SeenTurned::To,
                        false => pai_msgs::SeenTurned::Away,
                    }),
                    // Known from what came before: `Changes`.
                    again_us: None,
                    toward_us: kept.and_then(|kept| Some(kept.toward?.max(since))),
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
                    photo: self.photo_of(&face.id),
                    visit: kept.map(|kept| pai_msgs::WorldVisit {
                        id: format!("visit-{since}-{}", kept.visit),
                        spoken: self.grown.happened.said_since(since),
                    }),
                }
            })
            .collect()
    }

    /// What the lamp is waiting on: an answer, while the voice thinks.
    fn waiting(&self) -> Vec<Waiting> {
        (self.grown.under_way.voice_since(Voice::Thinking))
            .map(|since_us| Waiting {
                kind: "answer".into(),
                since_us,
            })
            .into_iter()
            .collect()
    }
}

/// Two views say the same moment: everything but when, which, how long ago
/// the touch, a laugh or a word was, how long each person has been there, and
/// when the mind said the same again.
/// `news` is told with the event it is made of.
pub fn same_view(a: &WorldView, b: &WorldView) -> bool {
    let is = |touch: WorldTouch| (touch.kind, touch.source, touch.patted);
    same(&a.state, &b.state)
        && a.here == b.here
        && a.turn == b.turn
        && lamp_same(a.lamp.as_ref(), b.lamp.as_ref())
        && a.hold == b.hold
        && a.unknown == b.unknown
        && people_same(&a.people, &b.people)
        && a.air == b.air
        && a.air_unavailable == b.air_unavailable
        && a.focus == b.focus
        && a.touch.map(is) == b.touch.map(is)
        && heard_same(a.heard.as_ref(), b.heard.as_ref())
        && seen_same(a.seen.as_ref(), b.seen.as_ref())
        && signals_same(a.signals.as_ref(), b.signals.as_ref())
        && happened_same(a.happened.as_ref(), b.happened.as_ref())
        && a.parts == b.parts
}

/// The same lamp: everything but how far up it is at the moment, which moves with each gesture. That it stands, folds or lies is a
/// change. In the night of 30 Dec that share alone was 28 of 100 words of the world, and each is read whole by every program.
fn lamp_same(a: Option<&WorldSelf>, b: Option<&WorldSelf>) -> bool {
    let without = |lamp: Option<&WorldSelf>| {
        let mut lamp = lamp.cloned();
        if let Some(posture) = lamp.as_mut().and_then(|lamp| lamp.posture.as_mut()) {
            posture.share = 0;
        }
        lamp
    };
    a == b || without(a) == without(b)
}

/// The same signals: whoever says the same again, as most do each second, is no change, nor is a step told before.
fn signals_same(a: Option<&WorldSignals>, b: Option<&WorldSignals>) -> bool {
    let without = |signals: Option<&WorldSignals>| {
        let mut signals = signals.cloned();
        if let Some(signals) = &mut signals {
            signals.now = signals.now.without_when_said();
            // The answer as it is being written: whoever begins on something reads how far it is, and nobody waits for the next piece of it. That it has
            // words now is a change. On the simulated lamp its pieces alone were 595 of 3,518 words of the world.
            if let Some(talk) = signals.talk.as_mut().filter(|talk| !talk.said.is_empty()) {
                "words".clone_into(&mut talk.said);
            }
            // The voice says each second that it is still at it.
            if let Some(voice) = &mut signals.voice {
                voice.at_us = 0;
            }
            // The eyes looked again, and again at nobody: 19 of 100 words in the night of 30 Dec. The first such look comes at once.
            // Somebody with their back to the lamp has a body and no face, and the head is aimed at them by it at each look. So it is at a thing the
            // thinking attends to: the body lets go of one that no aim came for in 1.5 s.
            let at_a_thing = (signals.mind.as_ref()).is_some_and(|mind| {
                (mind.attends.as_ref()).is_some_and(|attends| attends.at.is_some())
            });
            if let Some(look) = &mut signals.faces
                && look.it.faces.faces.is_empty()
                && signals.body.is_none()
                && !at_a_thing
            {
                (look.at_us, look.it.age_ms) = (0, None);
            }
        }
        if let Some(mind) = signals.as_mut().and_then(|signals| signals.mind.as_mut()) {
            mind.at_us = 0;
        }
        if let Some(signals) = signals.as_mut() {
            signals.steps = WorldSteps::default();
        }
        signals
    };
    let steps = |a: &WorldSignals, b: &WorldSignals| {
        let word_us = b.stop_heard.as_ref().map(|heard| heard.it.word_us);
        crate::steps::same(&a.steps, &b.steps, word_us)
    };
    let steps_same = a.zip(b).is_none_or(|(a, b)| steps(a, b));
    a == b || steps_same && without(a) == without(b)
}

/// `view` as it is sent, whole or without the oldest of what happened: a message over the bus's
/// most is refused, and every reader would be left with the view before it.
pub fn wire(mut view: WorldView) -> serde_json::Result<Vec<u8>> {
    loop {
        let bytes = serde_json::to_vec(&view)?;
        let entries = view.happened.as_mut().map(|list| &mut list.entries);
        match entries.filter(|entries| !entries.is_empty()) {
            Some(entries) if bytes.len() > pai_bus::MOST_BYTES => drop(entries.remove(0)),
            _ => return Ok(bytes),
        }
    }
}

/// A second reading or a cut can change the words without changing the entry's number.
/// A forget matters even when it took no entries. The camera clock alone is no news.
pub fn happened_same(a: Option<&WorldHappened>, b: Option<&WorldHappened>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.entries == b.entries && a.unheard == b.unheard && a.forgot_us == b.forgot_us
        }
        (None, None) => true,
        _ => false,
    }
}

/// The same was heard: everything but how long ago, or for how long, and in
/// what order the music's styles come.
fn heard_same(a: Option<&WorldHeard>, b: Option<&WorldHeard>) -> bool {
    let kinds = |heard: Option<&WorldHeard>| {
        let heard = heard.cloned().unwrap_or_default();
        [
            heard.laughed_ms_ago.is_some(),
            heard.spoke_ms_ago.is_some(),
            heard.called_ms_ago.is_some(),
            heard.said_to_it_ms_ago.is_some(),
            heard.talks_us.is_some(),
            heard.music_playing_s.is_some(),
            heard.music_stopped_ms_ago.is_some(),
        ]
    };
    kinds(a) == kinds(b)
}

/// The same was seen: everything but how long ago.
fn seen_same(a: Option<&WorldSeen>, b: Option<&WorldSeen>) -> bool {
    let kinds = |seen: Option<&WorldSeen>| {
        seen.map_or((false, false, false, None), |seen| {
            (
                seen.raised_hand_ms_ago.is_some(),
                seen.face_ms_ago.is_some(),
                seen.face_at.is_some(),
                seen.light,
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

/// When a view is said: at once when the moment changes, once a second when
/// it doesn't, and with each event. Each one said is numbered from 1.
#[derive(Debug, Default)]
pub struct ViewCadence {
    last: Option<(WorldView, u64)>,
    seq: u64,
}

impl ViewCadence {
    /// `view`, numbered, if it is to be said at `now_us`; else nothing. With
    /// `news` (an event is about to be said) it is said now, so a reader the
    /// event wakes finds it in the state.
    pub fn take(&mut self, mut view: WorldView, now_us: u64, news: bool) -> Option<WorldView> {
        let due = news
            || self.last.as_ref().is_none_or(|(last, at)| {
                let since = now_us.saturating_sub(*at);
                since >= crate::HEARTBEAT_US || !same_view(last, &view)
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

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
