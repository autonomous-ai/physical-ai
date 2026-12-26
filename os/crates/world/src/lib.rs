//! pai-world (#9154, the core loop #9152, `docs/world.md`): the senses,
//! merged into one snapshot of the moment, `world/state`, and each change in
//! it, `world/events`. It decides nothing and moves nothing. Neither has a name or a picture. What
//! was said by a person or the lamp is in `world/state`'s `happened` alone ([`happened`], contract
//! 0.149), which stays on the lamp: the newest entries, until a forget or newer ones take them out. No word reaches the journal, a
//! diagnostic or a file kept.
mod changes;
pub mod contract;
mod happened;
pub mod known;
pub mod outcome;
pub mod read;
pub mod replay;
mod signals;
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
pub const PUBLISHERS: [&str; 2] = [PUBLISHER, OUTCOMES];
/// The bus name the bridge's `robot/outcome` is published under
/// ([`outcome`]): pai-world reads that topic from every actor, and passes
/// over what it published itself, which it took in as it made it.
pub const OUTCOMES: &str = "world_outcomes";
/// Every name pai-world subscribes under, held to the same rule.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

use pai_msgs::{
    AgentState, Faces, FacesAged, HumanFamiliar, LineBy, LineSource, MicrophonePrivacy,
    OwnVoiceEvidence, PhotoAsk, Room, RoomPresence, RoomState, SaidLine, ScheduleDue, SlideState,
    SoundClasses, Speech, SpokeKind, TalkingTo, TaskStatus, TurnVerdict, Voice, VoiceMute,
    VoicePlayout, VoiceState, VoiceTurn, WorldState,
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
/// The slide's reading is published many times a second: older than this,
/// it is not known.
pub const SLIDE_US: u64 = 1_000_000;
/// A held line with no answer this long after it was heard was held back,
/// when the voice says no verdicts of its own (`voice/turn`).
pub const ANSWER_WAIT_US: u64 = 10_000_000;
/// A reminder due this recently makes the lamp's next words a reminder.
pub const DUE_US: u64 = 60_000_000;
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
    /// When presence was said, and since when nobody has been at the lamp.
    presence: Option<(u64, Option<u64>)>,
    /// `room/presence` held 20 s, as it read before the eyes could see the
    /// room empty: a call is carried through a turn away
    /// (`pai_msgs::HeldPresence`).
    presence_held: pai_msgs::HeldPresence,
    room: Option<Room>,
    another_voice_at: Option<u64>,
    /// The voice's state, and when it said it.
    voice: Option<(u64, Voice)>,
    /// When the voice was last gone, or began again: the window it kept
    /// went with it.
    voice_gone_at: Option<u64>,
    words_end_at: Option<u64>,
    words_kind: Option<SpokeKind>,
    called_at: Option<u64>,
    heard_at: Option<u64>,
    line_heard_at: Option<u64>,
    pending: Vec<(u64, u64)>,
    verdict: Option<(u64, TurnVerdict)>,
    turns_said: bool,
    speech_score_at: Option<u64>,
    slide: Option<(u64, SlideState)>,
    /// The voice's mute, and when it said it.
    mute: Option<(u64, bool)>,
    tasks_running: u16,
    due_at: Option<u64>,
    /// Brain v3's added parts of the moment ([`view`]).
    grown: view::Grown,
    signals: signals::Signals,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    /// Which start of the eyes' publisher the next look came from.
    pub fn eyes_boot(&mut self, boot: &str) {
        self.grown.eyes_boot(boot);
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
        self.grown.faces(faces, at_us);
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

    /// Nobody at the lamp for a while clears who was talking to whom.
    pub fn presence(&mut self, presence: &RoomPresence, at_us: u64) {
        let presence = self.presence_held.read(*presence, at_us);
        let nobody_since = (!presence.someone)
            .then(|| at_us.saturating_sub(u64::from(presence.nobody_s) * 1_000_000));
        // The eyes say nothing while they don't look: who came and went meanwhile isn't known.
        if (self.presence).is_some_and(|(at, _)| at_us.saturating_sub(at) > PRESENCE_US) {
            self.grown.not_looked();
        }
        self.presence = Some((at_us, nobody_since));
        self.grown.presence(presence.someone, nobody_since, at_us);
    }

    pub fn room(&mut self, room: &RoomState, at_us: u64) {
        self.room = Some(room.state);
        if room.another_voice == Some(true) {
            self.another_voice_at = Some(at_us);
        }
    }

    /// `room/state`'s source is gone (the bus's `SourceGone`). It says the
    /// room only when it changes: with nobody to say it, the room is not
    /// known (#9161).
    pub fn room_gone(&mut self) {
        self.room = None;
    }

    /// pai-name heard its name: the call a line may be let out on, and
    /// the start of its 15 s carry. Each is news, also in a conversation.
    pub fn name_heard(&mut self, at_us: u64) {
        self.called_at = Some(at_us);
        self.grown.called(at_us);
    }

    pub fn voice_state(&mut self, state: &VoiceState, at_us: u64) {
        self.grown.outcomes.voice_state(state, at_us);
        let was = self.voice.replace((at_us, state.state));
        if was.is_some_and(|(_, voice)| voice == Voice::Speaking) && state.state != Voice::Speaking
        {
            self.words_end(at_us, None);
        }
    }

    /// The voice is gone (the bus's `SourceGone` on `voice/state`) or began
    /// again (a new publisher's first state), at `at_us`. What it said of
    /// itself is not known, and the window it kept went with it: a voice
    /// begun again keeps none (#9161).
    pub fn voice_gone(&mut self, at_us: u64) {
        self.grown.outcomes.voice_gone(at_us);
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

    /// A person's line, heard as it comes and when it is finished. Only its
    /// time and its request number are kept: never its words.
    pub fn heard(&mut self, speech: &Speech, at_us: u64) {
        self.heard_at = Some(at_us);
        if speech.finished && speech.text.chars().any(char::is_alphanumeric) {
            self.line_heard_at = Some(at_us);
            if let Some(request) = speech.request {
                self.pending.retain(|(_, pending)| *pending != request);
                self.pending.push((at_us, request));
                if self.pending.len() > 16 {
                    self.pending.remove(0);
                }
            }
        }
    }

    /// The lamp answered `request`: said to the lamp, when the voice says
    /// no verdicts of its own.
    pub fn said(&mut self, speech: &Speech, at_us: u64) {
        self.grown.outcomes.said(speech, at_us);
        if let Some(request) = speech.request {
            let before = self.pending.len();
            self.pending.retain(|(_, pending)| *pending != request);
            if self.pending.len() < before && !self.turns_said {
                self.verdict = Some((at_us, TurnVerdict::Answered));
            }
        }
    }

    /// The voice's verdict on a turn (`voice/turn`): the truth, when said.
    pub fn turn(&mut self, turn: &VoiceTurn, at_us: u64) {
        self.turns_said = true;
        self.pending.retain(|(_, pending)| *pending != turn.request);
        self.verdict = Some((at_us, turn.verdict));
    }

    /// A line the lamp says (`voice/line`): a reply when it has played to
    /// its end or been cut, any other line as it begins.
    pub fn line(&mut self, line: &SaidLine, at_us: u64) {
        self.grown.outcomes.line(line, at_us);
        self.grown.happened.said(line, at_us);
        // It only says that the care line followed the answer before it.
        if line.own == Some(pai_msgs::OwnLine::Care) {
            return;
        }
        let kind = if line.by == LineBy::Lamp
            && line.source == LineSource::Reply
            && line.request.is_some()
        {
            SpokeKind::Answer
        } else if line.request.is_none() && self.within(self.due_at, DUE_US, at_us) {
            SpokeKind::Reminder
        } else {
            SpokeKind::Other
        };
        self.words_kind = Some(kind);
        if line.source == LineSource::Reply {
            self.words_end(at_us, Some(kind));
        }
    }

    /// The lamp's sound playing: its words last at least this long.
    pub fn playout(&mut self, _playout: &VoicePlayout, at_us: u64) {
        self.words_end(at_us, None);
    }

    pub fn mute(&mut self, mute: &VoiceMute, at_us: u64) {
        self.mute = Some((at_us, mute.muted));
    }

    /// The slide as the voice reads it, from a reading already checked as
    /// the voice checks it ([`read::feed`]). A closed or unknown slide is
    /// never taken as open, and an older reading never replaces a newer one.
    pub fn privacy(&mut self, privacy: &MicrophonePrivacy, at_us: u64) {
        if self.slide.is_some_and(|(newest, _)| at_us < newest) {
            return;
        }
        let state = match privacy.physical_muted {
            Some(true) => SlideState::Closed,
            Some(false) => SlideState::Open,
            None if privacy.no_slide && privacy.permitted => SlideState::Open,
            None => SlideState::Unknown,
        };
        self.slide = Some((at_us, state));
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

    /// A reminder or timer waiting to be said.
    pub fn due(&mut self, due: &ScheduleDue, at_us: u64) {
        if due.pending > 0 {
            self.due_at = Some(at_us);
        }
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
            if scores.speech >= SPEECH_SCORE && *own_voice != OwnVoiceEvidence::Present {
                self.speech_score_at = Some(at_us);
            }
            // Laughter and music too ([`view`]).
            let length = window.end_us.saturating_sub(window.start_us);
            let quiet = self.lamp_quiet_through(length, at_us);
            self.laughter(scores.laughter, *own_voice, quiet, at_us);
            self.music(scores.music, styles, *own_voice, quiet, at_us);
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
        self.held_back_unanswered(now_us);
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
        let someone_talking = self.heard_at.is_some_and(|at| fresh(at, TALKING_US))
            || self.speech_score_at.is_some_and(|at| fresh(at, TALKING_US));
        let another_voice = self.another_voice_at.is_some_and(|at| fresh(at, VOICES_US));
        let voices_recent = if another_voice {
            2
        } else if self.line_heard_at.is_some_and(|at| fresh(at, VOICES_US)) {
            1
        } else {
            0
        };
        let nobody_long = match self.presence {
            Some((at, Some(since))) if fresh(at, PRESENCE_US) => {
                now_us.saturating_sub(since) > CALL_CARRIES_US
            }
            _ => false,
        };
        let talking_to = match self.verdict {
            Some((at, verdict)) if fresh(at, VERDICT_US) && !nobody_long => match verdict {
                TurnVerdict::Answered => TalkingTo::Lamp,
                TurnVerdict::HeldBack if people_in_view >= 2 || another_voice => {
                    TalkingTo::EachOther
                }
                TurnVerdict::HeldBack => TalkingTo::Unknown,
            },
            _ => TalkingTo::Unknown,
        };
        let voice = self.voice.map(|(_, voice)| voice);
        let speaking = voice == Some(Voice::Speaking);
        // The window runs from the lamp's newest words, unless the voice
        // that kept it has gone since.
        let window_from = self
            .words_end_at
            .filter(|end| self.voice_gone_at.is_none_or(|gone| *end > gone));
        let window_left_us = if speaking {
            WINDOW_US
        } else {
            window_from.map_or(0, |end| {
                WINDOW_US.saturating_sub(now_us.saturating_sub(end))
            })
        };
        let call_carries = self.called_at.is_some_and(|at| fresh(at, CALL_CARRIES_US));
        let in_turn = matches!(
            voice,
            Some(Voice::Listening | Voice::Thinking | Voice::Speaking)
        );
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
        let window_left_ms = u32::try_from(window_left_us / 1_000).unwrap_or(u32::MAX);
        WorldState {
            people_in_view,
            known_in_view,
            facing_lamp,
            someone_talking,
            talking_to,
            voices_recent,
            lamp_last_spoke_ms_ago,
            lamp_last_spoke_kind,
            conversation_open: in_turn || window_left_ms > 0 || call_carries,
            window_left_ms,
            tasks_running: self.tasks_running,
            privacy,
            muted: matches!(self.mute, Some((at, true)) if fresh(at, MUTE_US)),
            quiet_hours,
            room: self.room.unwrap_or(Room::Unknown),
            at_ms: now_us / 1_000,
            seq: 1,
        }
    }

    /// Whether `at` is set and within `span` before `now_us`.
    fn within(&self, at: Option<u64>, span: u64, now_us: u64) -> bool {
        at.is_some_and(|at| now_us.saturating_sub(at) <= span)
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

    /// With no verdicts from the voice, a finished line still unanswered
    /// after [`ANSWER_WAIT_US`] was held back.
    fn held_back_unanswered(&mut self, now_us: u64) {
        if self.turns_said {
            return;
        }
        if let Some(&(at, _)) = self
            .pending
            .iter()
            .rev()
            .find(|(at, _)| now_us.saturating_sub(*at) > ANSWER_WAIT_US)
        {
            self.pending
                .retain(|(pending_at, _)| now_us.saturating_sub(*pending_at) <= ANSWER_WAIT_US);
            if self.verdict.is_none_or(|(verdict_at, _)| verdict_at < at) {
                self.verdict = Some((at, TurnVerdict::HeldBack));
            }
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
