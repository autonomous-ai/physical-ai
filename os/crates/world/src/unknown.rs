//! `world/state`'s `unknown` (contract 0.607): the names of its public fields and groups whose 0, false or absence
//! only stands in, since what would say otherwise is missing or too old. A value that a source still carries is known,
//! but for `someone_talking`, `voices_recent` and `heard`, which go by whether the ears and the hearing are there.
//! Names alone: no topic and no reason, which
//! `signals.now.silent` has for the lamp's own programs.
use crate::contract::{FocusSeen, GateHold, HOLD_US, HearingTurn};
use crate::{MUTE_US, PRESENCE_US, SEEN_US, VOICE_STATE_US, VOICES_US, World};
use pai_msgs::{
    AirUnavailable, Faces, HearingLine, HumanFamiliar, Room, RoomPresence, SoundClasses,
    SpeakerPlayed, TaskStatus, TouchState, VoiceMute, VoiceState, WorldView,
};

/// The hands on the lamp are said ten times a second: this long without a word, they aren't being said.
const TOUCH_US: u64 = 3_000_000;

impl World {
    /// `topic` said something that was taken, at `at_us`.
    pub(crate) fn said_on(&mut self, topic: &'static str, at_us: u64) {
        self.said_on.insert(topic, at_us);
    }

    pub(crate) fn unknown(&self, view: &WorldView, now_us: u64) -> Vec<String> {
        let silent = |topic: &str| self.now_said.is_silent(topic);
        let live = |topic: &str, lasts: u64| {
            let said = self.said_on.get(topic);
            !silent(topic) && said.is_some_and(|at| now_us.saturating_sub(*at) <= lasts)
        };
        let faces = live(Faces::TOPIC, SEEN_US);
        let familiar = live(HumanFamiliar::TOPIC, SEEN_US);
        let voice = live(VoiceState::TOPIC, VOICE_STATE_US);
        // The ears say that they listen, and the hearing that would tell of a line is there.
        let hearing = !silent(SoundClasses::TOPIC)
            && !silent(HearingLine::TOPIC)
            && !silent(HearingTurn::TOPIC)
            && (self.grown.ears.at(now_us)).is_some_and(|ears| ears.cannot.is_none());
        let state = &view.state;
        let no_words = state.lamp_last_spoke_ms_ago.is_none() && !voice;
        let fields = [
            ("people_in_view", state.people_in_view == 0 && !faces),
            (
                "known_in_view",
                state.known_in_view == 0
                    && ((state.people_in_view == 0 && !faces)
                        || (state.people_in_view > 0 && !familiar)),
            ),
            ("facing_lamp", state.facing_lamp == 0 && !faces),
            // What the ears tell is known while they are there: `someone_talking`, `voices_recent` and `heard` go by
            // that alone, and by nothing they say.
            ("someone_talking", !hearing),
            // Of the last minute a start that hasn't lasted one knows only its own part.
            (
                "voices_recent",
                !hearing || (self.begun_at).is_none_or(|at| now_us.saturating_sub(at) < VOICES_US),
            ),
            ("lamp_last_spoke_ms_ago", no_words),
            ("lamp_last_spoke_kind", no_words),
            (
                "conversation_open",
                !state.conversation_open && (!voice || silent(HearingTurn::TOPIC)),
            ),
            (
                "window_left_ms",
                state.window_left_ms == 0 && (!voice || silent(SpeakerPlayed::TOPIC)),
            ),
            // Said when it changes: the old number stands on once its writer is gone.
            (
                "tasks_running",
                silent(TaskStatus::TOPIC) || !self.said_on.contains_key(TaskStatus::TOPIC),
            ),
            (
                "muted",
                !state.muted && !live(VoiceMute::GATE_TOPIC, MUTE_US),
            ),
            // Also what silence alone comes to.
            ("room", state.room == Room::Quiet && !hearing),
            // Somebody there stays known; nobody there is the eyes' word only while they say it.
            (
                "here",
                !(view.here).is_some_and(|here| here.someone)
                    && !live(RoomPresence::TOPIC, PRESENCE_US),
            ),
            ("people", view.people.is_empty() && !faces),
            ("turn", view.turn.is_none() && !hearing),
            (
                "touch",
                view.touch.is_none() && !live(TouchState::TOPIC, TOUCH_US),
            ),
            ("heard", !hearing),
            ("seen", view.seen.is_none() && !faces),
            // A lamp without the sensor knows that it has none.
            (
                "air",
                view.air.is_none() && view.air_unavailable != Some(AirUnavailable::SensorNotFitted),
            ),
            (
                "hold",
                view.hold.is_empty() && !live(GateHold::TOPIC, HOLD_US),
            ),
            (
                "focus",
                view.focus.is_none() && !live(FocusSeen::TOPIC, FocusSeen::LASTS_US),
            ),
        ];
        (fields.iter())
            .filter(|(_, stands_in)| *stands_in)
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }
}
