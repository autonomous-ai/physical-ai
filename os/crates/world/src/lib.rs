//! pai-world (#9154, the core loop #9152, `docs/world.md`): the senses,
//! merged into one snapshot of the moment, `world/state`, and each change in
//! it, `world/events`. It decides nothing and moves nothing. Neither has a name or a picture. What
//! was said by a person or the lamp is in `world/state`'s `happened` alone ([`happened`], contract
//! 0.149), which stays on the lamp: the newest entries, until a forget or newer ones take them out. No word reaches the journal, a
//! diagnostic or a file kept.
mod changes;
pub mod contract;
mod happened;
mod here;
pub mod known;
mod listening;
mod open_line;
pub mod read;
pub mod replay;
mod said;
mod same_body;
mod signals;
mod speaker;
mod talk;
mod turned;
pub mod under_way;
mod view;

pub use changes::{GONE_US, HELD_US, SLOW_US};
pub use view::{
    AIR_US, ARRIVED_US, CONSENT_US, DOING_US, DoingCadence, HEALTH_US, NEAR_SHARE, ViewCadence,
    same_view, wire,
};

/// The bus name pai-world publishes `world/state` and its diagnostics
/// under. The bus takes `[a-z][a-z0-9_]{0,31}` and refuses a `-`:
/// `pai-world` stopped it at its start (#9161).
pub const PUBLISHER: &str = pai_msgs::WorldState::SOURCE;
/// The bus name it reads every sense's topic under.
pub const SUBSCRIBER: &str = "world";
/// Every name pai-world publishes under. A new one is added here, and a
/// test holds each to the bus's own rule (`tests/program.rs`).
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
/// Every name pai-world subscribes under, held to the same rule.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

use std::collections::VecDeque;

use pai_msgs::{
    AgentState, CallKind, CallVerdict, CalledWhy, Faces, FacesAged, GateSenses, HearingLine,
    HumanFamiliar, LineBy, LineSource, OverWhat, OwnVoiceEvidence, PhotoAsk, ReadAgain,
    RoomPresence, SaidLine, SlideState, SoundClasses, SpeakerPlayed, SpokeKind, TalkingTo,
    TaskStatus, Voice, VoiceMute, VoiceState, WorldState,
};

/// The voice's follow-on window after the lamp's words
/// (`crates/voice/src/follows_on.rs`, `WITHIN_US`).
pub const WINDOW_US: u64 = 20_000_000;
/// A line begun this soon after a call let out is the call's
/// (`second_provider/worker.rs`, `CALL_CARRIES_FOR`).
pub const CALL_CARRIES_US: u64 = 15_000_000;
/// A person's line heard this recently is talking now.
pub const TALKING_US: u64 = 2_000_000;
/// Voices are counted over this long.
pub const VOICES_US: u64 = 60_000_000;
/// The newest verdict says to whom the talking is for this long.
pub const VERDICT_US: u64 = 30_000_000;
/// Faces, a recognition or a sound score older than this mean nothing.
pub const SEEN_US: u64 = 5_000_000;
/// The gate's word on the slide older than this is not known.
pub const SLIDE_US: u64 = pai_msgs::GateSenses::LASTS.as_micros() as u64;
/// At most this many lines wait to be judged.
const PENDING_MOST: usize = 16;
/// A speech score this high in a fresh window is someone talking.
pub const SPEECH_SCORE: f32 = 0.6;
/// The lamp's own sound is still in the room this long after its words:
/// `pai-ears`' own half second, in which nothing is sudden.
pub const OWN_VOICE_TAIL_US: u64 = 500_000;
/// The voice says its state on each change and once a second
/// (`VoiceState::declaration`): a state not said again in three periods is
/// not known, and a voice last said to be speaking is not speaking still.
pub const VOICE_STATE_US: u64 = 3_000_000;
/// Presence is said once a second and each value lasts this long
/// (`RoomPresence::LASTS`): a reader takes no fresh value as not known.
pub const PRESENCE_US: u64 = 3_000_000;
/// The voice's mute lasts this long (`VoiceMute::declaration`): older, it is
/// not known, and not read as muted.
pub const MUTE_US: u64 = 3_000_000;

/// Playback and words come on different topics in either order. An ask with
/// sound alone (a breath, for instance) never gets a line. Keep no text here.
#[derive(Debug)]
struct Playback {
    ask: String,
    words: bool,
    played_at: Option<u64>,
}

/// What the senses said, kept as times and counts.
#[derive(Debug, Default)]
pub struct World {
    /// When it gave its first view.
    begun_at: Option<u64>,
    faces: Option<(u64, u8, u8)>,
    familiar: Option<(u64, bool)>,
    /// The recognised person's level, while recognised.
    familiar_level: Option<pai_msgs::FamiliarLevel>,
    known_faces: Vec<known::KnownFace>,
    /// The face from a photo in view, by its passing id, and whether its person was asked about it.
    photo_face: Option<(String, PhotoAsk)>,
    /// When the eyes last said whom they see, and since when nobody has been at the lamp: neither seen
    /// nor heard.
    presence: Option<(u64, Option<u64>)>,
    /// The same by the eyes' word alone.
    seen_here: Option<(u64, Option<u64>)>,
    /// With nobody in view, since when, by the eyes' own word before anything is held.
    unseen_since: Option<u64>,
    /// Whether the eyes have seen the place empty since.
    seen_empty: bool,
    /// Somebody the eyes see has come to the lamp since nobody was there: near it, or they said something to it or
    /// laid a hand on it. A face across the room alone hasn't (contract 0.539).
    came_to_it: bool,
    /// Whose that is: the passing ids and the tracks of those who came to it, for as long as `came_to_it` stands.
    with_it: Vec<String>,
    /// Since when the eyes have seen others alone, and none of those: somebody across the room holds nobody at the lamp.
    others_since: Option<u64>,
    /// The one body in view, while it is seen without a break.
    same_body: same_body::SameBody,
    /// Somebody who said something to the lamp and wasn't seen saying it, or had a hand on it with
    /// nobody in view.
    unseen_here: Option<here::Unseen>,
    /// When the newest picture was taken by which its own look had somebody near it.
    looked_near_us: Option<u64>,
    /// The same, for as long as a stay rests on that alone.
    by_look_us: Option<u64>,
    /// The line that is the newest sign of them, and what was known of them before it.
    heard_by: Option<(String, Option<here::Unseen>, Option<pai_msgs::WorldHere>)>,
    /// What lies on its pads, and a pat's hand while it rests.
    laid: here::Laid,
    laid_pat: here::Laid,
    /// `room/presence` held 20 s, as it read before the eyes could see the
    /// room empty: a call is carried through a turn away
    /// (`pai_msgs::HeldPresence`).
    presence_held: pai_msgs::HeldPresence,
    talk: talk::Talk,
    /// The voice's state, and when it said it.
    voice: Option<(u64, Voice)>,
    /// When the voice was last gone, or began again: the window it kept
    /// went with it.
    voice_gone_at: Option<u64>,
    playback: VecDeque<Playback>,
    words_end_at: Option<u64>,
    words_kind: Option<SpokeKind>,
    called_at: Option<u64>,
    /// The line that called it by its name last.
    called_line: Option<String>,
    /// No talk was open as it was called there, and nobody has judged that line yet: what is one since then is so by that call.
    called_alone: bool,
    heard: said::Said,
    line_heard: said::Said,
    /// The lines said aloud that nobody has judged yet.
    pending: VecDeque<String>,
    /// The newest lines settled as said to the lamp, and when: who said one may be known only after that.
    to_it: VecDeque<(String, u64)>,
    /// The line somebody is saying, and those whose judgment the talk waits for.
    open_lines: open_line::OpenLines,
    /// The mouths the eyes saw, and who said each of the newest lines by them.
    mouths: speaker::Mouths,
    /// Which start of the hearing said the newest turn.
    hearing_boot: String,
    /// Whether the newest judged one was for the lamp, and when that was said.
    verdict: Option<(u64, bool)>,
    speech_score_at: Option<u64>,
    slide: Option<(u64, SlideState)>,
    /// The voice's mute, and when it said it.
    mute: Option<(u64, bool)>,
    tasks_running: u16,
    /// Brain v3's added parts of the moment ([`view`]).
    grown: view::Grown,
    signals: signals::Signals,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    /// Which start of the eyes' publisher the next look came from.
    pub fn eyes_boot(&mut self, boot: &str, at_us: u64) {
        if self.grown.eyes_boot(boot) {
            self.mouths.forget(at_us);
        }
    }

    /// A look of the eyes. A face in it that shows nobody, by the eyes' own bar, is left out here,
    /// once for all: of who is in view and of what the programs that act are told of the look
    /// (contract 0.247).
    pub fn look(&mut self, mut look: FacesAged, at_us: u64) {
        (look.faces.faces).retain(|face| self.grown.is_someone(face));
        self.faces(&look.faces, at_us);
        for (id, was) in &look.again {
            self.grown.here_before(id, was);
        }
        for face in &look.faces.faces {
            let others = look.unlike.get(&face.id).map_or(&[][..], Vec::as_slice);
            let was = look.again.get(&face.id).map(String::as_str);
            self.grown.somebody_else(&face.id, others, was);
        }
        self.signals.faces(look, at_us);
    }

    /// The faces in view: how many, and how many turned to the lamp.
    fn faces(&mut self, faces: &Faces, at_us: u64) {
        let count = |n: usize| u8::try_from(n).unwrap_or(u8::MAX);
        let facing = faces
            .faces
            .iter()
            .filter(|face| face.turned_to_lamp() == Some(true))
            .count();
        self.faces = Some((at_us, count(faces.faces.len()), count(facing)));
        // The eyes' own bar for a face near the lamp.
        let near = |face: &pai_msgs::Face| face.ymax - face.ymin >= pai_msgs::SOMEONE_TALL;
        if faces.faces.iter().any(near) {
            // They are here by themselves, whatever becomes of a line that had said so before.
            if let Some((.., here)) = &mut self.heard_by {
                *here = None;
            }
            if !self.came_to_it {
                self.nobody_with_it();
                self.came_to_it = true;
                self.who_is_here(at_us);
            }
        }
        (self.same_body).looked(at_us, self.signals.moved_us(at_us));
        self.grown.faces(faces, at_us, &self.same_body);
        self.who_is_with_it(at_us);
        self.grown.named(&self.known_faces);
        self.mouths.look(faces, self.grown.mouths(), at_us);
        self.who_speaks(at_us);
        self.told_late(at_us);
        // Nobody in view: whoever the eyes recognised has gone, and a face
        // that comes next is someone to recognise again (#9161).
        if faces.faces.is_empty() {
            self.familiar = None;
        }
    }

    /// Whether the eyes recognise the person at the lamp: a level, never who.
    pub fn familiar(&mut self, familiar: &HumanFamiliar, at_us: u64) {
        self.familiar = Some((at_us, familiar.level.is_some()));
        self.familiar_level = familiar.level;
    }

    /// Whose faces the eyes know in view, by memory's id ([`known`]).
    pub fn known_faces(&mut self, known: Vec<known::KnownFace>) {
        self.grown.named(&known);
        for one in &known {
            self.grown.knows(&one.face, &one.person);
        }
        self.known_faces = known;
    }

    /// The face in view that somebody added from a photo, while its person has not said whether it
    /// may be kept: its passing id and whether they were asked, as the eyes say ([`known`]).
    pub fn photo_face(&mut self, face: Option<(String, PhotoAsk)>) {
        self.photo_face = face;
    }

    /// Whom the eyes see (`room/presence`). Nobody at the lamp for a while clears who was talking to
    /// whom.
    pub fn presence(&mut self, presence: &RoomPresence, at_us: u64) {
        let nobody_s = u64::from(presence.nobody_s) * 1_000_000;
        self.unseen_since = (!presence.someone).then(|| {
            let since = at_us.saturating_sub(nobody_s);
            // The eyes count in whole seconds: the first count stands, unless they saw somebody since.
            let was = self
                .unseen_since
                .filter(|was| since.saturating_sub(*was) < 1_000_000);
            was.unwrap_or(since)
        });
        if presence.someone {
            // A hand that lies on it is taken for theirs.
            if (self.unseen_here)
                .is_some_and(|unseen| unseen.here(at_us) && unseen.felt_us().is_some())
            {
                self.one_of_them_came();
            }
            let theirs = self.came_to_it && self.others_since.is_none();
            self.unseen_here = (self.unseen_here).and_then(|unseen| unseen.seen(theirs));
        }
        self.seen_empty = presence.seen_empty;
        let presence = self.presence_held.read(*presence, at_us);
        let nobody_since = (!presence.someone)
            .then(|| at_us.saturating_sub(u64::from(presence.nobody_s) * 1_000_000));
        // The eyes say nothing while they don't look: who came and went meanwhile isn't known.
        let still_us = (self.seen_here).map_or(0, |(at, _)| at_us.saturating_sub(at));
        if still_us > PRESENCE_US {
            self.grown.not_looked(still_us);
        }
        self.grown.looks(at_us);
        self.seen_here = Some((at_us, nobody_since));
        self.who_is_here(at_us);
        // A near face the eyes themselves took for nobody: whoever is seen next has yet to come to it.
        if self.unseen_since.is_some() && !self.grown.someone_here() {
            self.nobody_with_it();
        }
    }

    /// Somebody in the room whom the eyes didn't see said `line` to the lamp.
    fn somebody_heard(&mut self, line: &str, heard_us: u64, at_us: u64) {
        self.sign_by(line);
        self.unseen_here = Some(here::Unseen::heard(self.unseen_here, heard_us));
        self.who_is_here(at_us);
    }

    /// `line` is a sign of somebody who isn't seen: what was known before it is kept, once for its two steps, as who said it can be
    /// known later than that it was for the lamp.
    fn sign_by(&mut self, line: &str) {
        if (self.heard_by.as_ref()).is_none_or(|(by, ..)| by != line) {
            self.heard_by = Some((line.to_owned(), self.unseen_here, self.grown.here));
        }
    }

    /// By its better words a line that was told as said to the lamp wasn't: what stood on it alone falls. What came of it
    /// meanwhile, as that somebody arrived, was told and stays told.
    fn taken_back(&mut self, verdict: &CallVerdict, at_us: u64) {
        if verdict.to_the_lamp() != Some(false) {
            return;
        }
        let judged = self
            .to_it
            .iter()
            .position(|(line, _)| *line == verdict.line);
        let judged_us = judged
            .and_then(|at| self.to_it.remove(at))
            .map(|(_, at)| at);
        self.grown.not_called(&verdict.line);
        // The first since then that was for the lamp and still is.
        let later = (self.to_it.iter())
            .map(|(_, at)| *at)
            .filter(|at| Some(*at) > judged_us);
        let later_us = judged_us.and(later.min());
        // Nobody has been heard or felt since: whoever was there before it is.
        let sign = self.heard_by.take_if(|(line, ..)| *line == verdict.line);
        if let Some((_, unseen, here)) = sign {
            self.unseen_here = unseen;
            // Nobody was at the lamp before it: who is in view across the room hasn't come to it by that line.
            let nobody_before = here.filter(|here| !here.someone);
            if nobody_before.is_some() {
                self.nobody_with_it();
            }
            self.who_is_here(at_us);
            let nobody = (self.presence).is_some_and(|(_, nobody_since)| nobody_since.is_some());
            if let Some(here) = nobody_before.filter(|_| nobody) {
                self.grown.nobody_came(here);
            }
        }
        if self.called_line.as_ref() == Some(&verdict.line) {
            self.called_at = None;
        }
        self.open_lines.drew_in(&verdict.line);
        if self.signals.judged_last(&verdict.line) {
            self.verdict = Some((at_us, false));
            self.signals.verdict(verdict);
        }
        if said::nobodys(verdict) {
            self.talk.nobodys(self.to_it.iter().map(|(_, at)| *at));
        } else {
            let over = verdict.over.contains(&OverWhat::Words);
            self.talk.for_somebody_else(at_us, over);
        }
        if let Some(later_us) = later_us.filter(|_| !said::nobodys(verdict)) {
            self.talk.for_the_lamp(later_us);
        }
    }

    /// Its pads feel a hand. With somebody in view it is taken for theirs, and they are the eyes' to
    /// follow.
    pub fn somebody_felt(&mut self, at_us: u64) {
        self.heard_by = None;
        if self.unseen_since.is_some() {
            self.unseen_here = Some(here::Unseen::felt(self.unseen_here, at_us));
        } else {
            self.one_of_them_came();
        }
        self.who_is_here(at_us);
    }

    /// Somebody in view has come to the lamp, and which of them isn't known: whoever is seen now may be it.
    fn one_of_them_came(&mut self) {
        if !self.came_to_it {
            self.nobody_with_it();
        }
        self.came_to_it = true;
        self.others_since = None;
        let seen = self.grown.in_view(false);
        self.are_with_it(seen);
    }

    fn are_with_it(&mut self, seen: Vec<String>) {
        for one in seen {
            if !self.with_it.contains(&one) {
                self.with_it.push(one);
            }
        }
    }

    fn nobody_with_it(&mut self) {
        self.came_to_it = false;
        self.with_it.clear();
        self.others_since = None;
    }

    /// The eyes have looked: whoever is near is with it from now on, and is told from others in view by their track, by the body
    /// their face was last seen on, or by where it was. A look with no face in it says nothing of others.
    fn who_is_with_it(&mut self, at_us: u64) {
        if !self.came_to_it {
            return;
        }
        let near = self.grown.in_view(true);
        self.are_with_it(near);
        let went_on = self.grown.where_they_were(&self.with_it, at_us);
        self.are_with_it(went_on);
        // No more of them than faces are kept at all.
        self.with_it.retain(|one| self.grown.keeps(one));
        let seen = self.grown.in_view(false);
        let theirs = seen.iter().any(|one| self.with_it.contains(one))
            || (self.same_body.now())
                .is_some_and(|body| self.grown.on_body(&self.with_it, body, at_us));
        if theirs {
            self.others_since = None;
        } else if !seen.is_empty() && !self.with_it.is_empty() {
            self.others_since.get_or_insert(at_us);
        }
    }

    /// Whether somebody in view is with the lamp, a look away included: whom the eyes have seen beside others alone for as long as
    /// any sign holds isn't in view any more.
    fn theirs_in_view(&self, at_us: u64) -> bool {
        let gone = |since: u64| at_us.saturating_sub(since) >= here::HELD_US;
        self.came_to_it && !self.others_since.is_some_and(gone)
    }

    /// The lamp's own look shows somebody near of whom the eyes may have no face there (contract 0.580): an arm at the keyboard, a back. It is a
    /// sign of them as a hand is, and holds for as long. Whoever the eyes see near is theirs to follow. One across the room is somebody
    /// else, who doesn't come to the lamp by it nor holds them there: in a full office somebody always is in view. That a look shows
    /// nobody says nothing: it may look elsewhere by now.
    pub fn looked_near(&mut self, near: &pai_msgs::NearBy, at_us: u64) {
        // Said each second, as of the same picture for as long as there is no newer one.
        let newer = self.looked_near_us.is_none_or(|was| near.at_us > was);
        if !near.somebody || !newer || near.at_us > at_us || near.at_us <= self.grown.camera_shut_us
        {
            return;
        }
        self.looked_near_us = Some(near.at_us);
        // Beside others alone they are out of the eyes' sight, and a look is a sign of them from the first moment on.
        let by_the_eyes =
            self.unseen_since.is_none() && self.came_to_it && self.others_since.is_none();
        let asked_us = near.asked_us.unwrap_or(near.at_us);
        if by_the_eyes || !here::holds(asked_us, near.at_us) {
            return;
        }
        let nobody = !self.grown.someone_here();
        self.unseen_here = Some(here::Unseen::looked(self.unseen_here, near.at_us));
        self.grown.looked_at(near.at_us);
        self.who_is_here(at_us);
        let sensed = self.sensed();
        self.by_look_us = (self.by_look_us.is_some() || nobody)
            .then_some(near.at_us)
            .filter(|_| self.grown.someone_here() && !sensed);
    }

    /// Whether anything but its own look has told of whoever is at the lamp: seen near it, heard or felt.
    fn sensed(&self) -> bool {
        let told = |unseen: here::Unseen| unseen.heard_us().or(unseen.felt_us()).is_some();
        self.came_to_it || self.unseen_here.is_some_and(told)
    }

    /// These contacts lie on its pads now, and no other.
    pub fn hands_lie(&mut self, contacts: &[(pai_msgs::TouchSource, Option<u64>)], at_us: u64) {
        if self.laid.lie(contacts, at_us) {
            self.somebody_felt(at_us);
        }
    }

    /// How the lamp's own head is: when it moved last, and where it points since.
    fn head(&self, at_us: u64) -> same_body::Head {
        let moved_us = self.signals.moved_us(at_us);
        let known = self.grown.posture_since(moved_us, at_us);
        let aim = known.filter(|is| !is.moving).map(|is| is.aim);
        same_body::Head { moved_us, aim }
    }

    /// A sure body is in view. The eyes tell of one at most: with somebody there by their word, it is
    /// theirs.
    pub fn body_seen(&mut self, body: &pai_msgs::Body, at_us: u64) {
        let head = self.head(at_us);
        self.same_body.seen(body, at_us, head);
        let sees_nobody = (self.seen_here).is_some_and(|(_, unseen_since)| unseen_since.is_some());
        if let Some(unseen) = self.unseen_here.as_mut().filter(|_| sees_nobody) {
            unseen.body(at_us);
        }
    }

    /// Whether anybody is at the lamp, by sight, hearing and touch together. While the eyes don't look
    /// nobody can be said to be away, so nothing is said of it then.
    fn who_is_here(&mut self, at_us: u64) {
        let Some((seen_at, unseen_since)) = self.seen_here else {
            return;
        };
        if at_us.saturating_sub(seen_at) > PRESENCE_US {
            return;
        }
        let unseen = self.unseen_here;
        // Whoever is only seen across the room isn't at the lamp. Before the first look nobody knows how far they are.
        let far = unseen_since.is_none() && !self.theirs_in_view(at_us) && self.faces.is_some();
        let nobody_yet = || {
            let since = self.presence.and_then(|(_, since)| since);
            since.or(self.others_since).unwrap_or(at_us)
        };
        let nobody_since = unseen_since
            .or_else(|| far.then(nobody_yet))
            .filter(|_| !unseen.is_some_and(|unseen| unseen.here(at_us)))
            .map(|since| unseen.map_or(since, |unseen| since.max(unseen.last_us())));
        self.presence = Some((seen_at, nobody_since));
        let was_here = self.grown.someone_here();
        self.grown
            .presence(nobody_since.is_none(), nobody_since, at_us);
        // Whoever is seen next has yet to come to it.
        if was_here && !self.grown.someone_here() {
            self.nobody_with_it();
        }
        if !self.grown.someone_here() || self.sensed() {
            self.by_look_us = None;
        }
    }

    /// A line called it by its name, as `pai-mind` says (`call/verdict`): the call a line may be let
    /// out on, and the start of its 15 s carry. Each is news, also in a conversation, and one that
    /// is said again none.
    fn called(&mut self, verdict: &CallVerdict, at_us: u64) {
        let by_name = verdict.kind == Some(CallKind::Start)
            && verdict.called.open
            && verdict.called.why == Some(CalledWhy::Name);
        if by_name && self.called_line.as_ref() != Some(&verdict.line) {
            self.called_line = Some(verdict.line.clone());
            self.name_heard(&verdict.line, at_us);
        }
    }

    /// The mind takes back the call in a line while it is still being said: its words were for somebody else. It ends there, or the page
    /// would tell of somebody talking with the lamp until they are through, 5 and 11 seconds among people (29 Dec, #13080). Its name
    /// later in that line is a call again. That the line only may be for it, or has a stop in it, says nothing of the call.
    fn not_called(&mut self, verdict: &CallVerdict) {
        let no = !verdict.settled
            && !verdict.called.open
            && verdict.kind.is_none()
            && !verdict.seems_for_it;
        if no
            && self.called_line.as_ref() == Some(&verdict.line)
            && self.open_lines.not_called(&verdict.line)
        {
            (self.called_at, self.called_line, self.called_alone) = (None, None, false);
            self.grown.not_called(&verdict.line);
        }
    }

    fn name_heard(&mut self, line: &str, at_us: u64) {
        self.called_alone = !self.talk_before(at_us);
        self.called_at = Some(at_us);
        self.open_lines.called(line);
        self.grown.called(line, at_us);
    }

    pub fn voice_state(&mut self, state: &VoiceState, at_us: u64) {
        self.grown.under_way.voice_state(state, at_us);
        let now = state.with_somebody();
        let was = self.voice.replace((at_us, now));
        if was.is_some_and(|(_, voice)| voice == Voice::Speaking) && now != Voice::Speaking {
            self.words_end(at_us, None);
        }
    }

    /// The voice is gone (the bus's `SourceGone` on `voice/state`) or began
    /// again (a new publisher's first state), at `at_us`. What it said of
    /// itself is not known, and the window it kept went with it: a voice
    /// begun again keeps none (#9161).
    pub fn voice_gone(&mut self, at_us: u64) {
        self.playback.clear();
        self.grown.under_way.voice_gone();
        self.signals.lines_over(at_us);
        self.signals.voice_gone();
        self.voice_unknown();
        if self.voice_gone_at.is_none_or(|gone| at_us > gone) {
            self.voice_gone_at = Some(at_us);
        }
    }

    /// The voice's state is not known any more. Last said to be speaking,
    /// its words went on until then, and no longer.
    fn voice_unknown(&mut self) {
        if let Some((said_at, Voice::Speaking)) = self.voice.take() {
            self.words_end(said_at, None);
        }
    }

    /// A line as it is said and when it is over (`hearing/line`): its time alone.
    fn heard(&mut self, line: &HearingLine, at_us: u64) {
        let words = line.said_aloud().is_some();
        if line.r#final {
            match line.again {
                // It waits for its judgment from here on, also with no words yet: the second reading
                // may find what the first one missed, as after a call by name.
                None | Some(ReadAgain::Coming) if words || line.again.is_some() => {
                    self.pending.retain(|pending| *pending != line.line);
                    self.pending.push_back(line.line.clone());
                    if self.pending.len() > PENDING_MOST
                        && let Some(oldest) = self.pending.pop_front()
                    {
                        self.line_done(&oldest);
                    }
                }
                // Read a second time and nobody said a word: there is no line to judge.
                Some(_) if !words => {
                    self.pending.retain(|pending| *pending != line.line);
                    self.line_done(&line.line);
                }
                // Nobody said a word in it, and nothing follows.
                None => self.line_done(&line.line),
                // The same line, judged already or still waiting.
                _ => {}
            }
        }
        let over = line.r#final;
        self.heard.told(&line.line, words, over, at_us);
        self.line_heard.told(&line.line, words && over, over, at_us);
    }

    /// Nothing more is to come of `line`: it keeps no talk open any more.
    fn line_done(&mut self, line: &str) {
        self.open_lines.done(line);
    }

    /// How long the lamp still listens for more after its own words. The window runs from the newest
    /// of them, unless the voice that kept it has gone since.
    fn window_left_us(&self, now_us: u64) -> u64 {
        if self
            .voice
            .is_some_and(|(_, voice)| voice == Voice::Speaking)
        {
            return WINDOW_US;
        }
        self.words_end_at
            .filter(|end| self.voice_gone_at.is_none_or(|gone| *end > gone))
            .map_or(0, |end| {
                WINDOW_US.saturating_sub(now_us.saturating_sub(end))
            })
    }

    /// Whether a talk with the lamp is open: its voice is at one, it still listens after its words or
    /// after a call, or somebody says a line of that talk.
    fn talk_open(&self, now_us: u64) -> bool {
        // "Listening" is the old voice's word for the very line being said.
        self.voice
            .is_some_and(|(_, voice)| voice == Voice::Listening)
            || self.of_a_talk(now_us)
            || self.open_lines.keep_the_talk(now_us)
    }

    /// Whether a line begun now is one of a talk with the lamp: by what the lamp does and by a call,
    /// and never by the line before it, or a television's would hand the talk from one to the next.
    fn of_a_talk(&self, now_us: u64) -> bool {
        self.voice
            .is_some_and(|(_, voice)| matches!(voice, Voice::Thinking | Voice::Speaking))
            || self.window_left_us(now_us) >= 1_000
            || (self.called_at).is_some_and(|at| now_us.saturating_sub(at) <= CALL_CARRIES_US)
    }

    /// Whether a talk is open that no call alone has opened. That it listens doesn't say so: it does that at the very call this is asked of,
    /// and may have said it first; the line it listens to is among the open ones. Nor does another call that nobody has judged yet, though the
    /// lamp thinks of an answer to it.
    fn talk_before(&self, now_us: u64) -> bool {
        let called =
            (self.called_at).is_some_and(|at| now_us.saturating_sub(at) <= CALL_CARRIES_US);
        let at_it = (self.voice).is_some_and(|(_, voice)| match voice {
            Voice::Speaking => true,
            Voice::Thinking => !(called && self.called_alone),
            Voice::Listening | Voice::Resting => false,
        });
        let called = called && !self.called_alone;
        at_it
            || self.window_left_us(now_us) >= 1_000
            || called
            || self.open_lines.of_a_talk_by_itself(now_us)
    }

    /// The line whose call alone has a talk open: the lamp has said nothing since, and there was none before.
    fn by_a_call_alone(&self, now_us: u64) -> Option<&str> {
        let speaks = (self.voice).is_some_and(|(_, voice)| voice == Voice::Speaking);
        let alone = self.called_alone && !speaks && self.window_left_us(now_us) < 1_000;
        self.called_line.as_deref().filter(|_| alone)
    }

    /// Whether it is known that nobody in view said `line`.
    fn said_unseen(&self, line: &str) -> bool {
        matches!(
            self.mouths.said_by(line),
            Some(speaker::SaidBy::Unseen(_) | speaker::SaidBy::NotLooked)
        )
    }

    /// Whom a line said aloud was for (`call/verdict`), once that is settled.
    fn judged(&mut self, verdict: &CallVerdict, at_us: u64) {
        if verdict.settled {
            self.line_done(&verdict.line);
            // Its own line's no ends a call: the first words can have its name and the whole ones another's, and people say it to each other
            // too. Also where no word came of it: then the lamp has looked up, and that was all. Another line's no says nothing of it.
            let called = self.called_line.as_ref() == Some(&verdict.line);
            if verdict.to_the_lamp() == Some(false) {
                self.open_lines.drew_in(&verdict.line);
                self.grown.not_called(&verdict.line);
                self.called_at = self.called_at.filter(|_| !called);
            }
            self.called_alone &= !called;
        }
        let line = self.pending.iter().position(|line| *line == verdict.line);
        let Some((line, to_it)) = line.zip(verdict.to_the_lamp()) else {
            return;
        };
        self.pending.remove(line);
        // Whoever was seen saying it is the eyes' to follow, also as they leave. So is somebody in view
        // of whom it can't be told.
        let unseen = self.said_unseen(&verdict.line);
        if to_it {
            if self.to_it.len() == PENDING_MOST {
                self.to_it.pop_front();
            }
            self.to_it.push_back((verdict.line.clone(), at_us));
        }
        if to_it && unseen {
            self.somebody_heard(&verdict.line, at_us, at_us);
        } else if to_it && !self.theirs_in_view(at_us) {
            // Nor were they at the lamp until now, if they were across the room. Who has turned away since is there, and was seen.
            self.sign_by(&verdict.line);
            self.one_of_them_came();
            if self.unseen_since.is_some() {
                self.unseen_here = Some(here::Unseen::sign(self.unseen_here, at_us));
            }
            self.who_is_here(at_us);
        }
        self.verdict = Some((at_us, to_it));
        // Words that nobody said are no talk between people. A beep read as a short word every 2.7 s had an empty room "busy" in 93 of
        // 100 looks (29 Dec, #13080); this takes away only those of which the verdict says so.
        if to_it {
            self.talk.for_the_lamp(at_us);
        } else if !said::nobodys(verdict) {
            let over = verdict.over.contains(&OverWhat::Words);
            self.talk.for_somebody_else(at_us, over);
        }
    }

    /// A line the lamp says (`voice/line`): a reply when it has played to
    /// its end or been cut, any other line as it begins.
    pub fn line(&mut self, line: &SaidLine, at_us: u64) {
        self.grown.happened.said(line, at_us);
        if let Some(ask) = &line.ask
            && (line.private_read || !line.text.trim().is_empty())
        {
            let playback = self.playback_of(ask);
            playback.words = true;
            if let Some(played_at) = playback.played_at {
                self.words_end(played_at, None);
            }
        }
        // It only says that the care line followed the answer before it.
        if line.own == Some(pai_msgs::OwnLine::Care) {
            return;
        }
        let kind = if line.by == LineBy::Lamp
            && line.source == LineSource::Reply
            && (line.request.is_some() || line.answers.is_some())
        {
            SpokeKind::Answer
        } else if line.own == Some(pai_msgs::OwnLine::Reminder) {
            SpokeKind::Reminder
        } else {
            SpokeKind::Other
        };
        self.words_kind = Some(kind);
        if line.source == LineSource::Reply {
            self.words_end(at_us, Some(kind));
        }
    }

    /// Sound extends the conversation only for the ask whose words the voice told.
    /// A reply's line comes at the end. While it speaks, voice/state keeps the window open.
    pub fn played(&mut self, played: &SpeakerPlayed, at_us: u64) {
        if played.to > played.from
            && let Some(ask) = &played.of
        {
            let playback = self.playback_of(ask);
            playback.played_at = playback.played_at.max(Some(at_us));
            if playback.words {
                self.words_end(at_us, None);
            }
        }
    }

    fn playback_of(&mut self, ask: &str) -> &mut Playback {
        let at = self.playback.iter().rposition(|known| known.ask == ask);
        let at = at.unwrap_or_else(|| {
            if self.playback.len() == pai_msgs::WorldHappened::ENTRIES_MOST {
                self.playback.pop_front();
            }
            self.playback.push_back(Playback {
                ask: ask.to_owned(),
                words: false,
                played_at: None,
            });
            self.playback.len() - 1
        });
        &mut self.playback[at]
    }

    pub fn mute(&mut self, mute: &VoiceMute, at_us: u64) {
        self.mute = Some((at_us, mute.muted));
    }

    /// The slide, as the gate tells it with the senses. An older word never replaces a newer one.
    pub fn senses(&mut self, senses: &GateSenses, at_us: u64) {
        if self.slide.is_none_or(|(newest, _)| at_us >= newest) {
            self.slide = Some((at_us, senses.slide()));
        }
    }

    pub fn tasks(&mut self, status: &TaskStatus) {
        let running = status
            .tasks
            .iter()
            .filter(|task| {
                matches!(
                    task.state,
                    AgentState::Working | AgentState::Starting | AgentState::Installing
                )
            })
            .count();
        self.tasks_running = u16::try_from(running).unwrap_or(u16::MAX);
    }

    /// The ears' speech score in a fresh window: someone talking. A window
    /// with the lamp's own voice in it is the lamp, not someone: told as
    /// news, its own words would make it think and speak again.
    pub fn sound(&mut self, sound: &SoundClasses, at_us: u64) {
        if let SoundClasses::Scored {
            scores,
            own_voice,
            window,
            styles,
            ..
        } = sound
        {
            self.grown.ears.heard(at_us);
            if scores.speech >= SPEECH_SCORE && *own_voice != OwnVoiceEvidence::Present {
                self.speech_score_at = Some(at_us);
            }
            // Laughter and music too ([`view`]).
            let length = window.end_us.saturating_sub(window.start_us);
            let quiet = self.lamp_quiet_through(length, at_us);
            self.laughter(scores.laughter, *own_voice, quiet, at_us);
            self.music(scores.music, styles, *own_voice, quiet, at_us);
        }
        if let SoundClasses::Unavailable { reason } = sound {
            self.grown.ears.cannot(*reason, at_us);
        }
    }

    /// The lamp said nothing through a window `length_us` long that ended
    /// by `at_us`, as far as this world knows: the voice's fresh state isn't
    /// speaking, and its newest words ended at least [`OWN_VOICE_TAIL_US`]
    /// before the window began. `pai-ears` marks a window the lamp spoke
    /// into as its own, and any other as not known (`classes.rs`), so this
    /// is what tells a quiet lamp.
    fn lamp_quiet_through(&self, length_us: u64, at_us: u64) -> bool {
        let began = at_us.saturating_sub(length_us + OWN_VOICE_TAIL_US);
        self.voice.is_some_and(|(said, voice)| {
            voice != Voice::Speaking && at_us.saturating_sub(said) <= VOICE_STATE_US
        }) && self.words_end_at.is_none_or(|end| end < began)
    }

    /// The moment, as of `now_us` on the lamp's monotonic clock, with the
    /// lamp's quiet hours told. `seq` and `at_ms` are the caller's.
    pub fn snapshot(&mut self, now_us: u64, quiet_hours: bool) -> WorldState {
        if self
            .voice
            .is_some_and(|(at, _)| now_us.saturating_sub(at) > VOICE_STATE_US)
        {
            self.voice_unknown();
        }
        let fresh = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        let (people_in_view, facing_lamp) = match self.faces {
            Some((at, people, facing)) if fresh(at, SEEN_US) => (people, facing),
            _ => (0, 0),
        };
        // Of the faces in view now: a recognition with nobody in view is of
        // someone gone (#9161).
        let known_in_view = match self.familiar {
            Some((at, true)) if fresh(at, SEEN_US) => 1u8.min(people_in_view),
            _ => 0,
        };
        let someone_talking = (self.heard.last_us()).is_some_and(|at| fresh(at, TALKING_US))
            || self.speech_score_at.is_some_and(|at| fresh(at, TALKING_US));
        let voices_recent =
            u8::from((self.line_heard.last_us()).is_some_and(|at| fresh(at, VOICES_US)));
        let nobody_long = match self.presence {
            Some((at, Some(since))) if fresh(at, PRESENCE_US) => {
                now_us.saturating_sub(since) > CALL_CARRIES_US
            }
            _ => false,
        };
        let talking_to = match self.verdict {
            Some((at, to_it)) if fresh(at, VERDICT_US) && !nobody_long => match to_it {
                true => TalkingTo::Lamp,
                false if people_in_view >= 2 => TalkingTo::EachOther,
                false => TalkingTo::Unknown,
            },
            _ => TalkingTo::Unknown,
        };
        let voice = self.voice.map(|(_, voice)| voice);
        let speaking = voice == Some(Voice::Speaking);
        let (lamp_last_spoke_ms_ago, lamp_last_spoke_kind) = match self.words_end_at {
            Some(end) => (
                Some(if speaking {
                    0
                } else {
                    now_us.saturating_sub(end) / 1_000
                }),
                Some(self.words_kind.unwrap_or(SpokeKind::Other)),
            ),
            None if speaking => (Some(0), Some(self.words_kind.unwrap_or(SpokeKind::Other))),
            None => (None, None),
        };
        let privacy = match self.slide {
            Some((at, state)) if fresh(at, SLIDE_US) => state,
            _ => SlideState::Unknown,
        };
        let window_left_ms = u32::try_from(self.window_left_us(now_us) / 1_000).unwrap_or(u32::MAX);
        WorldState {
            people_in_view,
            known_in_view,
            facing_lamp,
            someone_talking,
            talking_to,
            voices_recent,
            lamp_last_spoke_ms_ago,
            lamp_last_spoke_kind,
            conversation_open: self.talk_open(now_us),
            window_left_ms,
            tasks_running: self.tasks_running,
            privacy,
            muted: matches!(self.mute, Some((at, true)) if fresh(at, MUTE_US)),
            quiet_hours,
            room: self.talk.room(now_us),
            at_ms: now_us / 1_000,
            seq: 1,
        }
    }

    /// The lamp's words reached at least `at_us`; a kind, if one is told.
    fn words_end(&mut self, at_us: u64, kind: Option<SpokeKind>) {
        if self.words_end_at.is_none_or(|end| at_us >= end) {
            self.words_end_at = Some(at_us);
        }
        if let Some(kind) = kind {
            self.words_kind = Some(kind);
        }
    }
}

/// A snapshot is said at least this often, changed or not.
pub const HEARTBEAT_US: u64 = 1_000_000;

/// When a snapshot is said: at once when the moment changes, and once a
/// second when it doesn't. Each one said is numbered from 1.
#[derive(Debug, Default)]
pub struct Cadence {
    last: Option<(WorldState, u64)>,
    seq: u64,
}

impl Cadence {
    /// `snapshot`, numbered, if it is to be said at `now_us`; else nothing.
    pub fn take(&mut self, mut snapshot: WorldState, now_us: u64) -> Option<WorldState> {
        let due = self.last.as_ref().is_none_or(|(last, at)| {
            !same(last, &snapshot) || now_us.saturating_sub(*at) >= HEARTBEAT_US
        });
        if !due {
            return None;
        }
        self.seq += 1;
        snapshot.seq = self.seq;
        self.last = Some((snapshot, now_us));
        Some(snapshot)
    }
}

/// Two snapshots say the same moment: everything but when and which.
pub fn same(a: &WorldState, b: &WorldState) -> bool {
    WorldState {
        at_ms: 0,
        seq: 1,
        lamp_last_spoke_ms_ago: a.lamp_last_spoke_ms_ago.map(|_| 0),
        window_left_ms: u32::from(a.window_left_ms > 0),
        ..*a
    } == WorldState {
        at_ms: 0,
        seq: 1,
        lamp_last_spoke_ms_ago: b.lamp_last_spoke_ms_ago.map(|_| 0),
        window_left_ms: u32::from(b.window_left_ms > 0),
        ..*b
    }
}

#[cfg(test)]
mod tests;
