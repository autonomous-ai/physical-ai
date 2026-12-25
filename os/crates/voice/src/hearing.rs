//! `hearing/turn` and `hearing/line`, said by the voice (Brain v3,
//! `docs/brain-v3.md`: "`hearing/turn` (new) from `pai-voice`"), made from
//! what the voice already tells: its activity, state and words heard, with the
//! name heard and a touch. It was `pai-world`'s bridge until the
//! voice said them itself (the PM's "features" arrow); `pai-world` now only
//! reads `hearing/turn`. [`start`] runs it on a thread of the voice's own.
//!
//! - **The turn** comes from `voice/activity`, whether the person is
//!   speaking in the voice's listening turn (`PAI_EXPRESSION_OUT=on` on
//!   every lamp): a line opens at the first speech, pauses when speech
//!   stops, resumes when it starts again, and ends when the voice leaves
//!   listening, the person's words are heard whole, or the voice stops
//!   saying its activity. While a line is open the turn is said every
//!   100 ms, and once more as it ends. The ended turn says whether the line
//!   had words (`words`, yes or no, never which) once they are heard whole:
//!   when that comes after the line's end, the ended turn is said again,
//!   the same but for that, unless a newer line has begun.
//! - **The line** is said twice: as it opens (not final, with what is known
//!   of the call then: the name heard, or a touch) and, final, as soon as its
//!   words are whole (contract 0.114): it waits for no verdict, as whether it
//!   was for the lamp is `pai-call`'s to say, from these words. Every line
//!   gets its final one, one whose words never come too, with none
//!   ([`words`]). It says who opened it (`opened`), a fact: a hand on the
//!   lamp, a paired computer ([`opened_by_a_computer`]), someone who typed
//!   it, else a person who began to speak.
//! - **Who says it** (`who`, the contract's row): the person the eyes saw
//!   saying the line, never just the one face in view. The faces read
//!   speaking through the open line (`humans/faces/tracked`, by the voice's
//!   own rule, [`crate::speaking_faces::SpeakingFaces::speakers`]) must be
//!   one face, numbered as the world view numbers its people (nearest
//!   first, [`slot_of`]), and told with the eyes' own id of it (`face`),
//!   as the number is somebody else's once people move. A line placed, or whose placement changes or is
//!   taken back, while it is open is said again, not final, so memory
//!   recalls ahead of the turn (`memory/ahead`); the final line keeps the
//!   last placement.
//!
//! - **Whether someone was turned to the lamp as it was said** (`faced`, on the
//!   final line): a fact of the same looks, whoever it was
//!   ([`pai_msgs::FacedLooks`]), so that no reader judges the line without it.
//!
//! - **Every line heard while awake is said**, to the lamp or not: the final
//!   one carries what was said (`words`) and how it
//!   sounded (`sound`: how long, and how far over the room's quiet by
//!   `ears/level`), for `pai-thought`. What is answered is not decided here.
//!   The lamp's own words heard back are taken out before they come here
//!   (`second_provider`'s `persons_words`).
//! - **A mute and the privacy slide stop it** ([`Hearing::shut`]): the open
//!   line ends there, nothing heard before it is told after it, and nothing
//!   is said until the microphones are open again.
//!
//! No names, and words only on the final line, never in the journal. A
//! line's id is new across restarts: this process's start tag and a count.
use pai_msgs::{
    Called, CalledWhy, Faces, HeardBy, HeardSound, HearingLine, HearingTurn, MicrophonePrivacy,
    OpenedBy, PersonActivity, PersonSlot, RoomSound, TurnState, Voice, VoiceState, WorldView,
};
use std::collections::VecDeque;

/// The turn is said this often while a line is open (the contract's 100 ms).
pub const TURN_EVERY_US: u64 = 100_000;
/// The voice says its activity every 100 ms while it listens: none for this
/// long, and the line is over (a voice that stopped leaves no line open).
pub const ACTIVITY_GONE_US: u64 = 1_000_000;
/// The name heard this soon before a line, or during it, called it.
pub const NAME_CALLS_US: u64 = 5_000_000;
/// A touch this soon before a line opened it (the voice listens at a tap).
pub const TOUCH_CALLS_US: u64 = 10_000_000;
/// At most this many lines wait for their words.
pub const WAITING_MOST: usize = 8;

/// The line that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Open {
    line: String,
    /// The voice's session and request it was heard in.
    session: String,
    request: u64,
    state: TurnState,
    since_us: u64,
    start_us: u64,
    activity_at: u64,
    said_at: Option<u64>,
    /// What the line was last said to be called by.
    called: Called,
    /// Who the line was last said to be placed on ([`Hearing::seen`]).
    who: Option<Speaker>,
    /// What it was last said to have in it so far ([`Hearing::so_far`]).
    so_far: Option<String>,
    /// With those words, since when they have said nothing more
    /// ([`HearingLine::until_us`]); none once they speak again.
    until_us: Option<u64>,
    /// When the person was last heard speaking in it.
    spoken_at: u64,
    /// The loudest of it over the room's quiet.
    over_room_db: Option<u8>,
}

/// A line over, waiting for its words.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Waiting {
    line: String,
    request: u64,
    start_us: u64,
    ended_at: u64,
    /// When its ended turn says it ended.
    since_us: u64,
    who: Option<Speaker>,
    sound: Option<HeardSound>,
}

/// Who the eyes saw saying a line: their place among the people in view, and the face itself, by
/// the eyes' own id made a code. The place moves as people do; the id stays with the face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speaker {
    pub at: PersonSlot,
    pub face: String,
}

/// `text` as `hearing/line` takes it: its first [`HearingLine::WORDS_MOST`]
/// bytes, cut between two characters.
fn within_most(text: &str) -> &str {
    let text = text.trim();
    let mut most = text.len().min(HearingLine::WORDS_MOST);
    while !text.is_char_boundary(most) {
        most -= 1;
    }
    &text[..most]
}

/// Whether what was heard has a word in it, not marks alone.
fn any_words(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// The bridge's state.
#[derive(Clone, Debug, Default)]
pub struct Hearing {
    tag: String,
    serial: u64,
    open: Option<Open>,
    waiting: VecDeque<Waiting>,
    name_at: Option<u64>,
    touch_at: Option<u64>,
    /// The microphones are shut, by a mute or the privacy slide.
    shut: bool,
    /// The requests a mute or the slide came over: their words, if they come
    /// still, are not told.
    barred: VecDeque<u64>,
    turns: Vec<HearingTurn>,
    lines: Vec<HearingLine>,
    /// Which line each request's final one is, or that it has none, not yet
    /// told ([`line_of`]).
    finals: Vec<(u64, Option<String>)>,
    /// The microphones shut since this was last asked ([`Self::take_shut`]).
    shut_since: bool,
    /// The requests the engine began, newest last ([`Self::begun`]).
    begun: VecDeque<u64>,
    /// When someone was turned to the lamp ([`Self::faces`]).
    looks: pai_msgs::FacedLooks,
    /// `voice/state` as last told ([`Self::voice_state`]).
    voice: Option<Voice>,
}

impl Hearing {
    /// The bridge, its ids carrying `tag` (the publisher's start tag: up to
    /// 16 of its letters and digits).
    pub fn new(tag: &str) -> Self {
        let tag: String = tag
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(16)
            .collect::<String>()
            .to_ascii_lowercase();
        Self {
            tag: if tag.is_empty() { "voice".into() } else { tag },
            ..Self::default()
        }
    }

    /// The turns and lines to say, oldest first.
    pub fn take(&mut self) -> (Vec<HearingTurn>, Vec<HearingLine>) {
        (
            std::mem::take(&mut self.turns),
            std::mem::take(&mut self.lines),
        )
    }

    /// Each request whose final line is among those [`Self::take`] gives, and
    /// that line; or none, for a request with no line to say.
    fn take_finals(&mut self) -> Vec<(u64, Option<String>)> {
        std::mem::take(&mut self.finals)
    }

    /// Whether the microphones shut since this was last asked, if only for a
    /// moment.
    fn take_shut(&mut self) -> bool {
        std::mem::take(&mut self.shut_since)
    }

    /// The person's activity in the voice's listening turn (`voice/activity`).
    pub fn activity(&mut self, activity: &PersonActivity, at_us: u64) {
        if self.shut || self.barred.contains(&activity.request) {
            return;
        }
        let same = self.open.as_ref().is_some_and(|open| {
            open.session == activity.session_id && open.request == activity.request
        });
        if !same && self.open.is_some() {
            self.end(at_us);
        }
        if activity.speaking {
            match &mut self.open {
                None => self.begin(activity, at_us),
                Some(open) => {
                    open.activity_at = at_us;
                    open.spoken_at = at_us;
                    if open.state == TurnState::Pausing {
                        open.until_us = None;
                        open.state = TurnState::Resumed;
                        open.since_us = at_us;
                        open.said_at = None;
                    }
                }
            }
        } else if let Some(open) = &mut self.open {
            open.activity_at = at_us;
            if matches!(open.state, TurnState::Speaking | TurnState::Resumed) {
                open.state = TurnState::Pausing;
                open.since_us = at_us;
                open.said_at = None;
            }
        }
    }

    /// The voice's state (`voice/state`): thinking or speaking, the line is
    /// over. Resting is not its end: a line with no call sign is said
    /// resting while it is heard (`coordinator/quiet_line.rs`), once a
    /// second, and each would cut it in two.
    /// Said again it ends nothing: the lamp thinks of its answer to one line
    /// as the next begins.
    pub fn voice_state(&mut self, state: &VoiceState, at_us: u64) {
        if self.voice.replace(state.state) != Some(state.state)
            && matches!(state.state, Voice::Thinking | Voice::Speaking)
            && self.open.is_some()
        {
            self.end(at_us);
        }
    }

    /// A line's words, whole, by its own number, or none if none will come:
    /// they end it if it is still open, its ended turn says whether there
    /// were any, and the line is said, final. Words whose line was never
    /// open, or is already said, are a line of their own: none is lost.
    pub fn words(&mut self, request: u64, text: &str, at_us: u64) {
        if self.shut || self.barred.contains(&request) {
            self.finals.push((request, None));
            return;
        }
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.request == request)
        {
            self.end_with(at_us, Some(any_words(text)));
        } else if let Some(at) = self.waiting.iter().position(|w| w.request == request) {
            // A newer line's turn is the one kept: never said over.
            if self.open.is_none() && at + 1 == self.waiting.len() {
                let waiting = &self.waiting[at];
                self.turns.push(HearingTurn {
                    line: waiting.line.clone(),
                    state: TurnState::Ended,
                    since_us: waiting.since_us,
                    request: Some(request),
                    words: Some(any_words(text)),
                });
            }
        } else if text.trim().is_empty() {
            self.finals.push((request, None));
            return;
        } else {
            let line = self.next_id();
            let called = self.called(at_us).unwrap_or_else(not_called);
            self.say_line(&line, called, None, None, at_us, None);
            self.wait(Waiting {
                line,
                request,
                start_us: at_us,
                ended_at: at_us,
                since_us: at_us,
                who: None,
                sound: None,
            });
        }
        if let Some(at) = self.waiting.iter().position(|w| w.request == request) {
            let waiting = self.waiting.remove(at).expect("found");
            self.say_final(waiting, text);
        }
    }

    /// An open line's words so far, by its own number (contract 0.158): what
    /// speech to text has settled of it while it is still being said. The line
    /// is said again with them, not final. Not for a line that is over: its
    /// words whole are on their way ([`Self::words`]). `until_us`: they are all
    /// that was said, and nothing was since then. Such words not said here are
    /// told as asked of nobody.
    pub fn so_far(&mut self, request: u64, text: &str, until_us: Option<u64>) {
        let words = within_most(text);
        let sayable = !self.shut && !self.barred.contains(&request) && !words.is_empty();
        let open = self.open.as_mut().filter(|open| open.request == request);
        let Some(open) = open.filter(|_| sayable) else {
            if let Some(until_us) = until_us {
                crate::pause_judged::nobody_asked(request, until_us);
            }
            return;
        };
        if open.so_far.as_deref() == Some(words) && open.until_us == until_us {
            return;
        }
        open.so_far = Some(words.to_owned());
        open.until_us = until_us;
        self.say_open();
    }

    /// The open line said again as it is now, not final.
    fn say_open(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        let (line, called, start_us) = (open.line.clone(), open.called, open.start_us);
        let (who, words) = (open.who.clone(), open.so_far.clone());
        let until_us = open.until_us;
        self.say_line(&line, called, who, words, start_us, until_us);
    }

    /// How loud the room is (`ears/level`): the open line's, while the
    /// person speaks and the lamp does not.
    pub fn level(&mut self, sound: &RoomSound) {
        let Some(open) = &mut self.open else {
            return;
        };
        if sound.own_voice || !matches!(open.state, TurnState::Speaking | TurnState::Resumed) {
            return;
        }
        if let Some(floor) = sound.floor_db {
            let over = (sound.level_db - floor).round().clamp(0.0, 120.0) as u8;
            open.over_room_db = Some(open.over_room_db.map_or(over, |most| most.max(over)));
        }
    }

    /// Whether the microphones are shut, by a mute or the privacy slide. As
    /// they shut, the open line and those waiting are over with no words,
    /// and what still comes of them is not told.
    pub fn shut(&mut self, shut: bool, at_us: u64) {
        if shut && !self.shut {
            self.shut_since = true;
            // The requests may count from 1 again after it.
            self.begun.clear();
            // Those made and not yet told are told with no words either.
            for line in &mut self.lines {
                line.words = None;
                line.sound = None;
                (line.care, line.harm, line.cut_answer) = (false, false, false);
            }
            self.end(at_us);
            while let Some(mut waiting) = self.waiting.pop_front() {
                self.barred.push_back(waiting.request);
                waiting.sound = None;
                self.say_final(waiting, "");
            }
            while self.barred.len() > 2 * WAITING_MOST {
                self.barred.pop_front();
            }
        }
        self.shut = shut;
    }

    /// The open line's start, while one is open: from when the eyes' looks
    /// say who is saying it.
    pub fn open_since(&self) -> Option<u64> {
        self.open.as_ref().map(|open| open.start_us)
    }

    /// Who the eyes saw saying the open line so far (`None`: nobody, or
    /// more than one face). A change is said at once, the line not final:
    /// another place, or another face in the same place. The same is said once.
    pub fn seen(&mut self, who: Option<Speaker>) {
        let Some(open) = &mut self.open else {
            return;
        };
        if open.who == who {
            return;
        }
        open.who = who;
        self.say_open();
    }

    /// The eyes' look, read at `at_us`: whether someone is turned to the lamp, for the lines'
    /// `faced`.
    pub fn faces(&mut self, faces: &Faces, at_us: u64) {
        self.looks.look(faces, at_us);
    }

    /// Its name heard (`name/heard`). Heard while a line is open (the name
    /// often comes a moment after the first speech opened it), the line is
    /// said again, not final, now called: a reader turns to the caller at
    /// once, not when the line is over.
    pub fn name_heard(&mut self, at_us: u64) {
        self.name_at = Some(at_us);
        self.called_now(CalledWhy::Name);
    }

    /// A hand on the lamp (`controls/touch`): as the name.
    pub fn touch(&mut self, at_us: u64) {
        self.touch_at = Some(at_us);
        self.called_now(CalledWhy::Touch);
    }

    fn called_now(&mut self, why: CalledWhy) {
        let Some(open) = &mut self.open else {
            return;
        };
        if open.called.open {
            return;
        }
        open.called = Called {
            open: true,
            why: Some(why),
        };
        self.say_open();
    }

    /// Time goes on: the open line's turn is said every 100 ms, and a line
    /// whose voice went quiet ends.
    pub fn tick(&mut self, now_us: u64) {
        if self
            .open
            .as_ref()
            .is_some_and(|open| now_us.saturating_sub(open.activity_at) >= ACTIVITY_GONE_US)
        {
            self.end(now_us);
        }
        if let Some(open) = &mut self.open
            && open
                .said_at
                .is_none_or(|at| now_us.saturating_sub(at) >= TURN_EVERY_US)
        {
            open.said_at = Some(now_us);
            self.turns.push(HearingTurn {
                line: open.line.clone(),
                state: open.state,
                since_us: open.since_us,
                request: Some(open.request),
                words: None,
            });
        }
    }

    /// How long until the open line's turn is due to be said again, or the
    /// turn's period with none open.
    fn next_in(&self, now_us: u64) -> std::time::Duration {
        let since = self
            .open
            .as_ref()
            .and_then(|open| open.said_at)
            .map_or(0, |at| now_us.saturating_sub(at));
        std::time::Duration::from_micros(TURN_EVERY_US.saturating_sub(since))
    }

    fn next_id(&mut self) -> String {
        self.serial += 1;
        let tag = if self.tag.is_empty() {
            "world"
        } else {
            &self.tag
        };
        format!("{tag}-line-{}", self.serial)
    }

    fn begin(&mut self, activity: &PersonActivity, at_us: u64) {
        let line = self.next_id();
        let called = self.called(at_us).unwrap_or_else(not_called);
        self.say_line(&line, called, None, None, at_us, None);
        self.open = Some(Open {
            called,
            who: None,
            so_far: None,
            until_us: None,
            line,
            session: activity.session_id.clone(),
            request: activity.request,
            state: TurnState::Speaking,
            since_us: at_us,
            start_us: at_us,
            activity_at: at_us,
            said_at: None,
            spoken_at: at_us,
            over_room_db: None,
        });
    }

    /// The open line ends at `at_us`: its turn is said once more, as ended,
    /// and it waits for its words.
    fn end(&mut self, at_us: u64) {
        self.end_with(at_us, None);
    }

    /// [`Self::end`], saying whether it had words, if that is known.
    fn end_with(&mut self, at_us: u64, words: Option<bool>) {
        let Some(open) = self.open.take() else {
            return;
        };
        let since_us = at_us.max(open.since_us);
        self.turns.push(HearingTurn {
            line: open.line.clone(),
            state: TurnState::Ended,
            since_us,
            request: Some(open.request),
            words,
        });
        let for_ms = open.spoken_at.saturating_sub(open.start_us) / 1_000;
        self.wait(Waiting {
            line: open.line,
            request: open.request,
            start_us: open.start_us,
            ended_at: at_us,
            since_us,
            who: open.who,
            sound: Some(HeardSound {
                for_ms: u32::try_from(for_ms).unwrap_or(u32::MAX),
                over_room_db: open.over_room_db,
                heard_by: None,
                early: false,
                voice: None,
            }),
        });
    }

    /// The engine began `request`. It takes the lines in their order, so an
    /// older one it never began was dropped on the way to it: its words never
    /// come, and it is said, final, with none.
    pub fn begun(&mut self, request: u64) {
        if self.shut {
            return;
        }
        self.begun.push_back(request);
        while self.begun.len() > PLACED_MOST {
            self.begun.pop_front();
        }
        self.say_dropped();
    }

    /// The lines over that the engine never began ([`Self::begun`]).
    fn say_dropped(&mut self) {
        let Some(&newest) = self.begun.back() else {
            return;
        };
        while let Some(at) = self
            .waiting
            .iter()
            .position(|waiting| waiting.request < newest && !self.begun.contains(&waiting.request))
        {
            let dropped = self.waiting.remove(at).expect("found");
            self.say_final(dropped, "");
        }
    }

    fn wait(&mut self, waiting: Waiting) {
        self.waiting.push_back(waiting);
        while self.waiting.len() > WAITING_MOST {
            let dropped = self.waiting.pop_front().expect("over");
            self.say_final(dropped, "");
        }
        self.say_dropped();
    }

    /// The line `waiting`, over, with its `words`. What called it is the name
    /// heard or a touch, facts of its own; whether it was for the lamp is
    /// `pai-call`'s to say.
    fn say_final(&mut self, waiting: Waiting, words: &str) {
        let called = self
            .called_between(waiting.start_us, waiting.ended_at)
            .unwrap_or_else(not_called);
        let words = words.trim();
        let heard_by = take_heard_by(waiting.request);
        let opened = if take_by_a_computer(waiting.request) {
            OpenedBy::Computer
        } else if called.why == Some(CalledWhy::Touch) {
            OpenedBy::Touch
        } else {
            OpenedBy::Person
        };
        let (who, face) = apart(waiting.who);
        let mut sound = waiting.sound;
        if let Some(sound) = sound.as_mut() {
            sound.heard_by = heard_by;
            sound.early = take_early(waiting.request);
            sound.voice = take_voice(waiting.request);
        }
        let care = take_care(waiting.request).unwrap_or_else(|| {
            let harm = crate::care_line::said_harm(words);
            crate::care_line::Heard { harm, turn: harm }
        });
        let cut_answer = take_cut_answer(waiting.request) && words.is_empty();
        self.finals
            .push((waiting.request, Some(waiting.line.clone())));
        self.push(HearingLine {
            line: waiting.line,
            r#final: true,
            called,
            who,
            face,
            faced: self.looks.during(waiting.start_us, waiting.ended_at),
            start_us: waiting.start_us.max(1),
            words: Some(within_most(words).to_owned()).filter(|words| !words.is_empty()),
            until_us: None,
            sound,
            opened: Some(opened),
            care: care.turn && !words.is_empty(),
            harm: care.harm && !words.is_empty(),
            cut_answer,
            words_unknown: words.is_empty() && take_unknown(waiting.request),
            again: None,
        });
    }

    /// What called a line begun at `start_us`, if anything is known to: the
    /// name heard just before it or since, else a touch just before it.
    fn called(&self, start_us: u64) -> Option<Called> {
        self.called_between(start_us, u64::MAX)
    }

    /// As [`Self::called`], for a line that ended at `until_us`: a name or a
    /// touch after its end is the next line's, never this one's.
    fn called_between(&self, start_us: u64, until_us: u64) -> Option<Called> {
        let near = |at: Option<u64>, before: u64| {
            at.is_some_and(|at| at.saturating_add(before) >= start_us && at <= until_us)
        };
        if near(self.name_at, NAME_CALLS_US) {
            Some(Called {
                open: true,
                why: Some(CalledWhy::Name),
            })
        } else if near(self.touch_at, TOUCH_CALLS_US) {
            Some(Called {
                open: true,
                why: Some(CalledWhy::Touch),
            })
        } else {
            None
        }
    }

    /// A line typed on the lamp itself, begun at `at_us` (`crate::typed_line`): said once,
    /// final, with its `words`, called for `typed` and with no `who`, since nobody was
    /// heard. Its id, from the same count as a heard line's. None while the microphones are
    /// shut: a muted lamp takes no typed line either.
    pub fn typed(&mut self, at_us: u64, words: &str) -> Option<String> {
        if self.shut {
            return None;
        }
        self.serial += 1;
        let tag = if self.tag.is_empty() {
            "world"
        } else {
            &self.tag
        };
        let line = format!("{tag}-typed-{}", self.serial);
        let called = Called {
            open: true,
            why: Some(CalledWhy::Typed),
        };
        self.push(HearingLine {
            line: line.clone(),
            r#final: true,
            called,
            who: None,
            face: None,
            faced: false,
            start_us: at_us.max(1),
            words: Some(words.to_owned()),
            until_us: None,
            sound: None,
            opened: Some(OpenedBy::Typed),
            care: crate::care_line::said_harm(words),
            harm: crate::care_line::said_harm(words),
            cut_answer: false,
            words_unknown: false,
            again: None,
        });
        Some(line)
    }

    /// A line still being said, with its words so far if it has any.
    fn say_line(
        &mut self,
        line: &str,
        called: Called,
        who: Option<Speaker>,
        words: Option<String>,
        start_us: u64,
        until_us: Option<u64>,
    ) {
        let (who, face) = apart(who);
        self.push(HearingLine {
            line: line.to_owned(),
            r#final: false,
            called,
            who,
            face,
            faced: false,
            start_us: start_us.max(1),
            care: words.as_deref().is_some_and(crate::care_line::said_harm),
            words_unknown: false,
            again: None,
            words,
            sound: None,
            opened: None,
            harm: false,
            cut_answer: false,
            until_us,
        });
    }

    fn push(&mut self, said: HearingLine) {
        if said.check().is_ok() {
            self.lines.push(said);
        }
    }
}

/// Who said a line, as `hearing/line` has it: `who` and `face`.
pub fn apart(who: Option<Speaker>) -> (Option<PersonSlot>, Option<String>) {
    who.map(|who| (who.at, who.face)).unzip()
}

fn not_called() -> Called {
    Called {
        open: false,
        why: None,
    }
}

/// Where the world view puts the face `id` among `faces`: nearest (tallest)
/// first, as `pai-world` numbers its people (`world/state`'s `people`), so
/// that memory's `people[who]` is the same person. None for a face not in
/// view or past the world view's [`WorldView::PEOPLE_MOST`].
pub fn slot_of(faces: &Faces, id: &str) -> Option<PersonSlot> {
    // As `pai-world` takes them: a face whose id is no code is left out.
    let mut seen: Vec<(&str, f32)> = faces
        .faces
        .iter()
        .filter(|face| code_of(&face.id).is_some())
        .map(|face| (face.id.as_str(), (face.ymax - face.ymin).clamp(0.0, 1.0)))
        .collect();
    seen.sort_by(|a, b| b.1.total_cmp(&a.1));
    seen.iter()
        .take(WorldView::PEOPLE_MOST)
        .position(|(face, _)| *face == id)
        .and_then(|at| PersonSlot::try_from(at).ok())
}

/// The code `pai-world` makes of `id`, by which it keeps and numbers its face
/// (`contract::to_code`: trimmed, lower case, anything but a letter, digit,
/// `_`, `-`, `:` or `.` as `_`, cut to [`pai_msgs::BRAIN_CODE_MOST`], and
/// `_` trimmed from both ends). None when nothing is left.
fn code_of(id: &str) -> Option<String> {
    let made: String = id
        .trim()
        .chars()
        .take(pai_msgs::BRAIN_CODE_MOST)
        .map(|c| c.to_ascii_lowercase())
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || "_-:.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let made = made.trim_matches('_');
    (!made.is_empty()).then(|| made.to_owned())
}

/// The one face read speaking through a line (`speakers`), with its place among
/// `faces`; none when no face or more than one was.
pub fn who_said(speakers: &[String], faces: Option<&Faces>) -> Option<Speaker> {
    let ([one], Some(faces)) = (speakers, faces) else {
        return None;
    };
    Some(Speaker {
        at: slot_of(faces, one)?,
        face: code_of(one)?,
    })
}

/// How many of the newest lines are kept: more than wait for their words.
const PLACED_MOST: usize = 16;

/// How many requests' final lines [`final_of`] keeps: as many. The tests share
/// one table and run side by side, so there it is larger: with 16, others'
/// lines push out the one a test still waits for.
const FINALS_MOST: usize = if cfg!(test) { 4096 } else { PLACED_MOST };

/// When each of the newest lines began, by its id, for [`began`]. Memory only.
static BEGAN: std::sync::Mutex<VecDeque<(String, u64)>> = std::sync::Mutex::new(VecDeque::new());

/// When the line `line` began, as `hearing/line` last said it: a stop ends no
/// answer to a line said after it (`pause_in::ends_answer`).
pub fn began(line: &str) -> Option<u64> {
    let kept = BEGAN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let kept = kept.iter().rev().find(|(said, _)| said == line);
    kept.map(|(_, start_us)| *start_us)
}

/// Keeps when `line` began.
fn keep_began(line: &HearingLine) {
    let mut kept = BEGAN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|(said, _)| *said != line.line);
    kept.push_back((line.line.clone(), line.start_us));
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

/// The most of [`SttUses`] kept, were the thread held up.
const STT_USES_MOST: usize = 64;

/// What was opened and closed for `voice/stt`, and when, until the thread
/// says it. Memory only.
#[derive(Default)]
pub struct SttUses(std::sync::Mutex<VecDeque<(u64, pai_msgs::SttUse)>>);

impl SttUses {
    fn tell(&self, said: pai_msgs::SttUse) {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.push_back((pai_bus::monotonic_us(), said));
        while kept.len() > STT_USES_MOST {
            kept.pop_front();
        }
    }

    fn take(&self) -> VecDeque<(u64, pai_msgs::SttUse)> {
        std::mem::take(
            &mut *self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
}

static STT_USES: SttUses = SttUses(std::sync::Mutex::new(VecDeque::new()));

/// Those kept for `request`, for a test.
#[cfg(test)]
pub fn stt_uses_of(request: u64) -> Vec<pai_msgs::SttUse> {
    STT_USES
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|(_, said)| *said)
        .filter(|said| said.request == request)
        .collect()
}

/// A model open for a line under the speech split: `voice/stt` says so as it
/// is made, and that it closed when it is dropped, however its use ended.
pub struct SttOpen {
    said: pai_msgs::SttUse,
    since: std::time::Instant,
}

impl SttOpen {
    /// `model` opened to hear `request`'s line.
    pub fn line(request: u64, model: HeardBy) -> Self {
        Self::new(request, model, pai_msgs::SttWhy::Line, None)
    }

    /// Nova opened to read `request`'s kept sound, which began at `from_us`.
    pub fn reread(request: u64, from_us: Option<u64>) -> Self {
        Self::new(request, HeardBy::Nova, pai_msgs::SttWhy::Reread, from_us)
    }

    fn new(request: u64, model: HeardBy, why: pai_msgs::SttWhy, from_us: Option<u64>) -> Self {
        let said = pai_msgs::SttUse {
            model,
            open: true,
            why,
            request,
            from_us,
            took_ms: None,
            used: None,
        };
        STT_USES.tell(said);
        Self {
            said: pai_msgs::SttUse {
                open: false,
                used: (why == pai_msgs::SttWhy::Reread).then_some(false),
                ..said
            },
            since: std::time::Instant::now(),
        }
    }

    /// Its re-read's words are the ones answered.
    pub fn used(&mut self) {
        self.said.used = Some(true);
    }
}

impl Drop for SttOpen {
    fn drop(&mut self) {
        let took = self.since.elapsed().as_millis();
        self.said.took_ms = Some(u32::try_from(took).unwrap_or(u32::MAX));
        STT_USES.tell(self.said);
    }
}

/// The model that heard each request's line under the speech split, until its
/// line is said final. Memory only.
static HEARD_BY: std::sync::Mutex<VecDeque<(u64, HeardBy)>> =
    std::sync::Mutex::new(VecDeque::new());

/// Under the speech split, `request`'s line is heard by `model` from its
/// start (`second_provider`'s spoken turn): its final line says so in
/// `sound.heard_by`.
pub fn heard_by(request: u64, model: HeardBy) {
    let mut kept = HEARD_BY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|(of, _)| *of != request);
    kept.push_back((request, model));
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

fn take_heard_by(request: u64) -> Option<HeardBy> {
    let mut kept = HEARD_BY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let at = kept.iter().position(|(of, _)| *of == request)?;
    kept.remove(at).map(|(_, model)| model)
}

/// The requests whose words are those speech to text had on the way, until
/// their line is said final. Memory only.
static EARLY: std::sync::Mutex<VecDeque<u64>> = std::sync::Mutex::new(VecDeque::new());

/// `request`'s final words came back empty, and those told as its own
/// ([`words`]) are the ones speech to text had on the way: its final line says
/// so in `sound.early`.
pub fn early(request: u64) {
    let mut kept = EARLY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|of| *of != request);
    kept.push_back(request);
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

fn take_early(request: u64) -> bool {
    let mut kept = EARLY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(at) = kept.iter().position(|of| *of == request) else {
        return false;
    };
    kept.remove(at);
    true
}

/// The number of the voice of each request's line ([`crate::voices_lately`]), until it is said
/// final. Memory only.
static VOICES: std::sync::Mutex<VecDeque<(u64, u64)>> = std::sync::Mutex::new(VecDeque::new());

/// `request`'s line was said by the voice of that number: its final line says so in `sound.voice`.
pub fn voice(request: u64, number: u64) {
    let mut kept = VOICES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|(of, _)| *of != request);
    kept.push_back((request, number));
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

fn take_voice(request: u64) -> Option<u64> {
    let mut kept = VOICES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let at = kept.iter().position(|(of, _)| *of == request)?;
    kept.remove(at).map(|(_, number)| number)
}

/// The requests whose speech to text failed, until their line is said final.
/// Memory only.
static UNKNOWN: std::sync::Mutex<VecDeque<u64>> = std::sync::Mutex::new(VecDeque::new());

/// Speech to text failed on `request`'s line: its final one, told with no
/// words ([`words`]), says that they are not known.
pub fn words_unknown(request: u64) {
    let mut kept = UNKNOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|of| *of != request);
    kept.push_back(request);
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

/// What each request's words are to the lamp's care, until its line is said
/// final. Memory only.
static CARE: std::sync::Mutex<VecDeque<(u64, crate::care_line::Heard)>> =
    std::sync::Mutex::new(VecDeque::new());

/// What `request`'s words, told next, are to the lamp's care: its final line
/// says so in `care` and `harm`.
pub fn care(request: u64, heard: crate::care_line::Heard) {
    let mut kept = CARE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|(of, _)| *of != request);
    kept.push_back((request, heard));
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

fn take_care(request: u64) -> Option<crate::care_line::Heard> {
    let mut kept = CARE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let at = kept.iter().position(|(of, _)| *of == request)?;
    kept.remove(at).map(|(_, heard)| heard)
}

/// The requests that ended the mind's answer part way, until their line is
/// said final. Memory only.
static CUT_ANSWER: std::sync::Mutex<VecDeque<u64>> = std::sync::Mutex::new(VecDeque::new());

/// `request`, a sound with no words, ended the mind's answer part way, and its
/// turn waits for what the mind says now: its final line says so in
/// `cut_answer`.
pub fn cut_answer(request: u64) {
    let mut kept = CUT_ANSWER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|of| *of != request);
    kept.push_back(request);
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

pub(crate) fn take_unknown(request: u64) -> bool {
    let mut kept = UNKNOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let at = kept.iter().position(|of| *of == request);
    at.and_then(|at| kept.remove(at)).is_some()
}

pub(crate) fn take_cut_answer(request: u64) -> bool {
    let mut kept = CUT_ANSWER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let at = kept.iter().position(|of| *of == request);
    at.and_then(|at| kept.remove(at)).is_some()
}

/// The requests whose turn a paired computer opened, until their line is
/// said final. Memory only.
static BY_A_COMPUTER: std::sync::Mutex<VecDeque<u64>> = std::sync::Mutex::new(VecDeque::new());

/// `request` began in a turn a paired computer opened
/// (`ProviderInput::TurnOpened`): its final line says so in `opened`.
pub fn opened_by_a_computer(request: u64) {
    let mut kept = BY_A_COMPUTER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.push_back(request);
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

fn take_by_a_computer(request: u64) -> bool {
    let mut kept = BY_A_COMPUTER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let at = kept.iter().position(|of| *of == request);
    at.and_then(|at| kept.remove(at)).is_some()
}

/// What the engine told of a request.
enum Heard {
    Begun,
    /// Its words so far ([`Hearing::so_far`]).
    SoFar(String, Option<u64>),
    /// Its words, whole ([`Hearing::words`]).
    Whole(String),
}

/// What was told of each request, by its own number, until the thread takes
/// it, and when. Memory only.
#[derive(Default)]
pub struct Told {
    kept: std::sync::Mutex<VecDeque<(u64, Heard, u64)>>,
    /// Wakes the thread ([`Told::rest`]).
    wake: std::sync::OnceLock<Option<Wake>>,
    /// The final lines said and not settled by `pai-call` yet, for a new one
    /// ([`say_again`]). Memory only, and gone when the microphones shut.
    unsettled: std::sync::Mutex<VecDeque<HearingLine>>,
    /// A new `pai-call` runs, and hasn't heard them.
    again: std::sync::atomic::AtomicBool,
    /// The typed lines the thread hasn't come to ([`typed_line`]).
    typed: std::sync::Mutex<Vec<TypedWaits>>,
}

impl Told {
    fn tell(&self, request: u64, text: &str) {
        self.keep(request, Heard::Whole(text.to_owned()));
    }

    /// The engine began `request` ([`Hearing::begun`]).
    fn begun(&self, request: u64) {
        self.keep(request, Heard::Begun);
    }

    fn so_far(&self, request: u64, text: &str, until_us: Option<u64>) {
        self.keep(request, Heard::SoFar(text.to_owned(), until_us));
    }

    fn keep(&self, request: u64, heard: Heard) {
        let mut kept = self
            .kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Words that go unsaid ask nobody about their pause.
        let unsaid = |of: u64, heard: &Heard| {
            if let Heard::SoFar(_, Some(until_us)) = heard {
                crate::pause_judged::nobody_asked(of, *until_us);
            }
        };
        // The words of an open line so far are in its newer ones, so they
        // never push out another line's.
        kept.retain(|(of, heard, _)| {
            let goes = *of == request && matches!(heard, Heard::SoFar(..));
            if goes {
                unsaid(*of, heard);
            }
            !goes
        });
        kept.push_back((request, heard, pai_bus::monotonic_us()));
        while kept.len() > PLACED_MOST {
            if let Some((of, heard, _)) = kept.pop_front() {
                unsaid(of, &heard);
            }
        }
        drop(kept);
        self.wake();
    }

    fn unsettled(&self) -> std::sync::MutexGuard<'_, VecDeque<HearingLine>> {
        self.unsettled
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// `line`, final, is said: kept until it is settled.
    fn said(&self, line: &HearingLine) {
        let mut unsettled = self.unsettled();
        unsettled.push_back(line.clone());
        while unsettled.len() > PLACED_MOST {
            unsettled.pop_front();
        }
    }

    fn settled(&self, line: &str) {
        self.unsettled().retain(|said| said.line != line);
    }

    fn say_again(&self) {
        self.again.store(true, std::sync::atomic::Ordering::Release);
        self.wake();
    }

    /// The lines to say again now, if a new `pai-call` asked for them.
    fn to_say_again(&self) -> Vec<HearingLine> {
        if self.again.swap(false, std::sync::atomic::Ordering::Acquire) {
            self.unsettled().iter().cloned().collect()
        } else {
            Vec::new()
        }
    }

    fn pipe(&self) -> Option<&Wake> {
        self.wake
            .get_or_init(|| match Wake::new() {
                Ok(wake) => Some(wake),
                Err(error) => {
                    eprintln!("pai-voice: hearing/line has no wake of its own: {error}");
                    None
                }
            })
            .as_ref()
    }

    fn wake(&self) {
        if let Some(wake) = self.pipe() {
            // A full pipe wakes it already.
            let _ = rustix::io::write(&wake.write, &[1]);
        }
    }

    /// Rests until something is told ([`Self::wake`]) or a message comes on
    /// one of `ears`, or for `most`: a change is said as it happens, and
    /// nobody who waits for it waits for the next look. `most` is for what is
    /// due with no message at all. With no wake it is [`LOOK_EVERY`] instead.
    fn rest(&self, ears: &[&pai_bus::Subscriber], most: std::time::Duration) {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        use std::os::fd::AsFd;
        let Some(wake) = self.pipe() else {
            std::thread::sleep(LOOK_EVERY.min(most));
            return;
        };
        if !ears.iter().any(|ear| ear.holds()) {
            let wait = Timespec::try_from(most).unwrap_or(Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            });
            let mut ready: Vec<PollFd<'_>> = ears
                .iter()
                .map(|ear| PollFd::from_borrowed_fd(ear.as_fd(), PollFlags::IN))
                .collect();
            ready.push(PollFd::new(&wake.read, PollFlags::IN));
            let failed = match poll(&mut ready, Some(&wait)) {
                Ok(_) => ready.iter().any(|fd| {
                    let said = fd.revents();
                    !said.is_empty() && !said.contains(PollFlags::IN)
                }),
                Err(error) => error != rustix::io::Errno::INTR,
            };
            // A socket that says only an error would end every wait at once.
            if failed {
                std::thread::sleep(LOOK_EVERY.min(most));
            }
        }
        let mut read = [0u8; 64];
        while matches!(rustix::io::read(&wake.read, &mut read), Ok(1..)) {}
    }

    fn give(&self, hearing: &mut Hearing, microphones: &Microphones, at_us: u64) {
        let kept = std::mem::take(
            &mut *self
                .kept
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        for (request, heard, told_us) in kept {
            hearing.shut(microphones.shut_for(told_us, at_us), at_us);
            match heard {
                Heard::Whole(text) => hearing.words(request, &text, at_us),
                Heard::SoFar(text, until_us) => hearing.so_far(request, &text, until_us),
                Heard::Begun => hearing.begun(request),
            }
        }
    }
}

/// A pipe whose neither end blocks: a byte in it ends the thread's rest.
struct Wake {
    read: std::os::fd::OwnedFd,
    write: std::os::fd::OwnedFd,
}

impl Wake {
    /// `pipe2` is not on macOS.
    fn new() -> std::io::Result<Self> {
        let (read, write) = rustix::pipe::pipe()?;
        for end in [&read, &write] {
            rustix::io::fcntl_setfd(end, rustix::io::FdFlags::CLOEXEC)?;
            rustix::fs::fcntl_setfl(end, rustix::fs::OFlags::NONBLOCK)?;
        }
        Ok(Self { read, write })
    }
}

static TOLD: Told = Told {
    kept: std::sync::Mutex::new(VecDeque::new()),
    wake: std::sync::OnceLock::new(),
    unsettled: std::sync::Mutex::new(VecDeque::new()),
    again: std::sync::atomic::AtomicBool::new(false),
    typed: std::sync::Mutex::new(Vec::new()),
};

/// `request`'s words, whole and only the person's, told by the voice's engine
/// (`Engine::telling_every_line`) as they come back, or none once none will.
pub fn words(request: u64, text: &str) {
    // Requests count from 1 again after a mute: an older line under the same
    // number is not this one's.
    FINALS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .retain(|(of, _)| *of != request);
    TOLD.tell(request, text);
}

/// `request`'s words so far, only the person's, told by the voice's engine
/// (`Engine::telling_words_so_far`) while the line is still being said.
pub fn so_far(request: u64, text: &str, until_us: Option<u64>) {
    TOLD.so_far(request, text, until_us);
}

/// The engine began `request` (`Engine::telling_each_start`).
pub fn begun(request: u64) {
    // Requests count from 1 again after a mute.
    take_early(request);
    take_voice(request);
    take_unknown(request);
    take_care(request);
    take_cut_answer(request);
    OPENED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .retain(|(of, _)| *of != request);
    TOLD.begun(request);
}

/// The line each request's sound is said as from its first `hearing/turn`,
/// newest last. Memory only.
static OPENED: std::sync::Mutex<VecDeque<(u64, String)>> = std::sync::Mutex::new(VecDeque::new());

/// `request` is being said as `line`.
pub(crate) fn opened_as(request: u64, line: &str) {
    let mut kept = OPENED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if kept
        .back()
        .is_some_and(|(of, as_)| *of == request && as_ == line)
    {
        return;
    }
    kept.retain(|(of, _)| *of != request);
    kept.push_back((request, line.to_owned()));
    while kept.len() > FINALS_MOST {
        kept.pop_front();
    }
}

/// The line `request` is being said as, or was: known from its start, where
/// [`line_of`] waits for its words.
pub fn opened_line(request: u64) -> Option<String> {
    let kept = OPENED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let said = kept.iter().find(|(of, _)| *of == request);
    said.map(|(_, line)| line.clone())
}

/// Which line each request's final one is, or that it has none, newest last.
/// Memory only.
static FINALS: std::sync::Mutex<VecDeque<(u64, Option<String>)>> =
    std::sync::Mutex::new(VecDeque::new());
/// Told as [`FINALS`] gains one.
static FINALS_CAME: std::sync::LazyLock<tokio::sync::watch::Sender<()>> =
    std::sync::LazyLock::new(|| tokio::sync::watch::Sender::new(()));

/// `request`'s final line is `line`, or it has none.
pub(crate) fn line_is(request: u64, line: Option<&str>) {
    let mut kept = FINALS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.push_back((request, line.map(str::to_owned)));
    while kept.len() > FINALS_MOST {
        kept.pop_front();
    }
    drop(kept);
    FINALS_CAME.send_replace(());
}

/// `request`'s turn asks the line `of` was, in its place: the id the mind is
/// handed, and what called it, are that line's.
pub fn asked_for(request: u64, of: u64) {
    if let Some(line) = line_of(of) {
        line_is(request, Some(&line));
    }
}

/// Woken as a request's final line is said, or is known to be none.
pub fn finals_came() -> tokio::sync::watch::Receiver<()> {
    FINALS_CAME.subscribe()
}

/// The line `request`'s words were said as, once its final one is said: the
/// id every program knows it by.
pub fn line_of(request: u64) -> Option<String> {
    final_of(request).flatten()
}

/// [`line_of`], and `Some(None)` for a request that has no line: a sound with
/// no words that opened none, or one the microphones shut on.
pub fn final_of(request: u64) -> Option<Option<String>> {
    let kept = FINALS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.iter()
        .rev()
        .find(|(of, _)| *of == request)
        .map(|(_, line)| line.clone())
}

/// [`line_of`] once it is known: `request`'s words may be told and its final
/// line not said yet. None for a request that has no line.
pub async fn line_known(request: u64) -> Option<String> {
    let mut came = finals_came();
    loop {
        if let Some(line) = final_of(request) {
            return line;
        }
        // Never an error: the sender is never dropped.
        let _ = came.changed().await;
    }
}

/// `pai-call` settled `line`.
pub fn line_settled(line: &str) {
    TOLD.settled(line);
}

/// A new `pai-call` runs: the lines nobody has settled are said again, as
/// they were (contract 0.114: while it is gone nobody else judges, and no
/// line is lost). `start_us` tells how old each is.
pub fn say_again() {
    TOLD.say_again();
}

/// Whether the microphones may be heard now, from the voice's own two
/// topics: its mute (`voice/mute`) and its privacy lease (`voice/privacy`,
/// the slide and the gate). A lease once seen and then silent for
/// [`LEASE_GONE_US`] is shut, and so is one not yet seen on a lamp whose
/// privacy route says it (`leased`). A lamp with no route has the mute alone.
#[derive(Default)]
struct Microphones {
    leased: bool,
    muted: bool,
    lease: Option<(bool, u64)>,
    /// When they last opened again. What was said before is not told: a
    /// thread held up reads a short mute only once it is over.
    opened_us: u64,
    /// The newest lease's `microphone_generation`: a new one at each close
    /// and each opening, so it tells of a close whose lease was lost.
    generation: Option<u64>,
    /// How many of `voice/mute` had come too old to be read, so far.
    mutes_expired: u64,
    /// The same for `voice/privacy`.
    leases_expired: u64,
    /// The newest leases came too old to be read, and none since: nobody
    /// knows whether the slide is open, so they are shut.
    lease_unread: bool,
}

/// The lease is renewed every 10 ms: none for this long, and it is shut
/// (as `attachments::closed` takes it).
const LEASE_GONE_US: u64 = 2_000_000;

impl Microphones {
    fn lease(&mut self, lease: &MicrophonePrivacy, at_us: u64) {
        let open = lease.permitted && lease.physical_muted != Some(true);
        let generation = self.generation.replace(lease.microphone_generation);
        let changed = generation.is_some_and(|old| old != lease.microphone_generation);
        if open && (changed || self.lease_shut(at_us)) {
            self.opened_us = self.opened_us.max(at_us);
        }
        self.lease = Some((open, at_us));
    }

    /// What the voice says of them now, read off its two topics.
    fn read(&mut self, mute: &mut pai_bus::Subscriber, lease: &mut pai_bus::Subscriber) {
        while let Ok(Some(message)) = mute.recv(std::time::Duration::ZERO) {
            if !message.expired
                && let Ok(value) = message.parse::<pai_msgs::VoiceMute>()
            {
                // One lost between may have been a mute.
                if (self.muted || message.gap != 0) && !value.muted {
                    self.opened_us = self.opened_us.max(message.header.at_us);
                }
                self.muted = value.muted;
            }
        }
        // The bus only counts those it passed over as too old, and one may
        // have been a mute: what was said until now is not told.
        if mute.expired() != self.mutes_expired {
            self.mutes_expired = mute.expired();
            self.opened_us = self.opened_us.max(pai_bus::monotonic_us());
        }
        let mut read = false;
        while let Ok(Some(message)) = lease.recv(std::time::Duration::ZERO) {
            // The lease lasts 50 ms, so one read late is still the newest
            // word on the slide: its own time says how old.
            if let Ok(value) = message.parse::<MicrophonePrivacy>() {
                self.lease(&value, message.header.at_us);
                read = true;
            }
        }
        // Those passed over as too old may have said the slide is shut. One
        // that is read tells it, by its generation too.
        self.lease_unread = !read && (self.lease_unread || lease.expired() != self.leases_expired);
        self.leases_expired = lease.expired();
    }

    fn shut(&self, now_us: u64) -> bool {
        self.muted || self.lease_unread || self.lease_shut(now_us)
    }

    fn lease_shut(&self, now_us: u64) -> bool {
        self.lease.map_or(self.leased, |(open, at)| {
            !open || now_us.saturating_sub(at) >= LEASE_GONE_US
        })
    }

    /// Whether what was said at `said_us` is not to be told: they are shut
    /// now, or have opened again since.
    fn shut_for(&self, said_us: u64, now_us: u64) -> bool {
        self.shut(now_us) || said_us <= self.opened_us
    }

    /// Reads the two topics and shuts or opens `hearing` by them: shut for a
    /// moment too when they closed and opened again since the last look.
    fn settle(
        &mut self,
        mute: &mut pai_bus::Subscriber,
        lease: &mut pai_bus::Subscriber,
        hearing: &mut Hearing,
    ) -> u64 {
        let opened_us = self.opened_us;
        self.read(mute, lease);
        let now = pai_bus::monotonic_us();
        if self.opened_us != opened_us {
            hearing.shut(true, now);
        }
        hearing.shut(self.shut(now), now);
        now
    }
}

/// The voice's own topics and the two calls it reads, under this name.
pub const SUBSCRIBER: &str = "voice_hearing";
/// How often the thread looks when nothing can wake it.
pub const LOOK_EVERY: std::time::Duration = std::time::Duration::from_millis(20);

/// A typed line waiting for the thread ([`typed_line`]).
struct TypedWaits {
    /// Which ask it is, for the asker to take it back.
    ask: u64,
    start_us: u64,
    words: String,
    /// Where its id goes, or none.
    id: std::sync::mpsc::Sender<Option<String>>,
}

/// The longest a typed line waits for the thread to say it.
pub const TYPED_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

/// Says a line typed on the lamp itself, `words` begun at `start_us`, on `hearing/line`
/// ([`Hearing::typed`]), and gives its id; none while the lamp is muted. One the thread didn't
/// come to in [`TYPED_WAIT`] is taken back and never said, as its asker is told so: an error.
/// Not for the coordinator: it waits.
pub fn typed_line(start_us: u64, words: &str) -> Result<Option<String>, &'static str> {
    typed_line_by(&TOLD, start_us, words)
}

/// [`typed_line`], by the thread that reads `told`.
fn typed_line_by(told: &Told, start_us: u64, words: &str) -> Result<Option<String>, &'static str> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static ASKS: AtomicU64 = AtomicU64::new(0);
    const UNSAID: &str = "unavailable";
    let ask = ASKS.fetch_add(1, Ordering::Relaxed);
    let (id, said) = std::sync::mpsc::channel();
    told.typed.lock().map_err(|_| UNSAID)?.push(TypedWaits {
        ask,
        start_us,
        words: words.to_owned(),
        id,
    });
    told.wake();
    if let Ok(line) = said.recv_timeout(TYPED_WAIT) {
        return Ok(line);
    }
    // The thread says a line and gives its id with the list held: one no
    // longer there was said just now, and its id has come.
    told.typed
        .lock()
        .map_err(|_| UNSAID)?
        .retain(|waits| waits.ask != ask);
    said.try_recv().map_err(|_| UNSAID)
}

/// Says `hearing/turn` and `hearing/line` on `bus_root`, on a thread of the
/// voice's own, once per process. A bus that can't be opened leaves them
/// unsaid, with one journal line; the voice goes on.
pub fn start(bus_root: &std::path::Path) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    let root = bus_root.to_owned();
    let leased = pai_env::var(crate::privacy_bus::ENVIRONMENT)
        .is_ok_and(|value| crate::privacy_bus::Route::from_value(Some(&value)).is_some());
    STARTED.call_once(move || {
        let started = std::thread::Builder::new()
            .name("pai-voice-hearing".into())
            .spawn(move || match pai_bus::Bus::new(&root) {
                Ok(bus) => {
                    if let Err(error) = run(
                        &bus,
                        leased,
                        &TOLD,
                        &STT_USES,
                        &std::sync::atomic::AtomicBool::new(false),
                    ) {
                        eprintln!("pai-voice: hearing/turn is not said: {error}");
                    }
                }
                Err(error) => eprintln!("pai-voice: hearing/turn is not said: {error}"),
            });
        if let Err(error) = started {
            eprintln!("pai-voice: hearing/turn is not said: {error}");
        }
    });
}

/// The thread's work on `bus` until `stop`: reads what the voice tells, and
/// says the turn and the line as [`Hearing`] makes them, under the voice's
/// name (`bus_out::SOURCE`). `leased`: this lamp's privacy route says a
/// lease (`voice/privacy`), and nothing is told before it comes. `told`:
/// the lines' words by their own number ([`words`]).
pub fn run(
    bus: &pai_bus::Bus,
    leased: bool,
    told: &Told,
    stt_uses: &SttUses,
    stop: &std::sync::atomic::AtomicBool,
) -> std::io::Result<()> {
    use pai_msgs::{NameHeard, TouchEvent, VoiceMute};
    let source = crate::bus_out::SOURCE;
    let mut turns =
        bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), source)?;
    let mut lines =
        bus.publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), source)?;
    let mut stt = bus.publisher_declared(
        pai_msgs::SttUse::TOPIC,
        &pai_msgs::SttUse::declaration(),
        source,
    )?;
    let mut mute = bus.subscribe_typed(VoiceMute::TOPIC, SUBSCRIBER, VoiceMute::TYPE)?;
    let mut lease = bus.subscribe_typed(
        MicrophonePrivacy::TOPIC,
        SUBSCRIBER,
        MicrophonePrivacy::TYPE,
    )?;
    let topics = [
        (PersonActivity::TOPIC, PersonActivity::TYPE),
        (VoiceState::TOPIC, VoiceState::TYPE),
        (NameHeard::TOPIC, NameHeard::TYPE),
        (TouchEvent::TOPIC, TouchEvent::TYPE),
        (Faces::TOPIC, Faces::TYPE),
        (RoomSound::TOPIC, RoomSound::TYPE),
    ];
    let mut ears = topics
        .iter()
        .map(|(topic, kind)| bus.subscribe_typed(topic, SUBSCRIBER, kind))
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut hearing = Hearing::new(turns.boot());
    // The eyes' looks, read for who is saying the open line, and their
    // newest frame, which numbers its faces.
    let eyes = crate::speaking_faces::SpeakingFaces::default();
    let mut faces_now: Option<Faces> = None;
    let mut faces_at: Option<std::time::Instant> = None;
    let mut microphones = Microphones {
        leased,
        ..Microphones::default()
    };
    eprintln!("pai-voice: hearing/turn and hearing/line said by the voice");
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        // What shuts the microphones is read before what they heard, and
        // again before anything is told.
        let now = microphones.settle(&mut mute, &mut lease, &mut hearing);
        told.give(&mut hearing, &microphones, now);
        for (at, ear) in ears.iter_mut().enumerate() {
            while let Ok(Some(message)) = ear.recv(std::time::Duration::ZERO) {
                if message.expired {
                    continue;
                }
                let now = pai_bus::monotonic_us();
                // Only the voice's own topics say when by the clock the
                // microphones open by. The rest carry no words, and may be
                // stamped from their program's own start (`pai-name` was):
                // read as of before the opening, each name at its bar cost
                // its line the words (hear-m2, #12464, 24 Dec: 12 of 12).
                let shut = match topics[at].0 {
                    NameHeard::TOPIC | TouchEvent::TOPIC | Faces::TOPIC | RoomSound::TOPIC => {
                        microphones.shut(now)
                    }
                    _ => microphones.shut_for(message.header.at_us, now),
                };
                hearing.shut(shut, now);
                match topics[at].0 {
                    Faces::TOPIC => {
                        if let Ok(faces) = message.parse::<Faces>() {
                            let frame = (message.header.boot.as_str(), message.header.seq);
                            eyes.look(std::time::Instant::now(), Some((frame, &faces)));
                            hearing.faces(&faces, now);
                            faces_now = Some(faces);
                            faces_at = Some(std::time::Instant::now());
                        }
                    }
                    RoomSound::TOPIC => {
                        if let Ok(value) = message.parse::<RoomSound>() {
                            hearing.level(&value);
                        }
                    }
                    PersonActivity::TOPIC => {
                        if let Ok(value) = message.parse::<PersonActivity>() {
                            hearing.activity(&value, now);
                        }
                    }
                    VoiceState::TOPIC => {
                        if let Ok(value) = message.parse::<VoiceState>() {
                            hearing.voice_state(&value, now);
                        }
                    }
                    NameHeard::TOPIC => {
                        hearing.name_heard(now);
                        // Whose voice said it is the one that asks.
                        if !shut && let Ok(name) = message.parse::<NameHeard>() {
                            crate::asker_gone::name_began(
                                now.saturating_sub(u64::from(name.ago_ms) * 1_000),
                            );
                        }
                    }
                    // As pai-world took it: one with touch controls off is
                    // not a call.
                    TouchEvent::TOPIC
                        if message
                            .parse::<TouchEvent>()
                            .is_ok_and(|touch| touch.enabled) =>
                    {
                        hearing.touch(now);
                    }
                    _ => {}
                }
            }
        }
        let now = pai_bus::monotonic_us();
        let instant = std::time::Instant::now();
        if faces_at.is_none_or(|at| {
            instant.saturating_duration_since(at) >= crate::speaking_faces::IN_VIEW_BEFORE
        }) {
            // Nothing from the eyes for two of their slowest frames: counted
            // as no face speaking, at most once each of their periods. Sooner
            // is only between two frames: this thread looks far more often,
            // and an empty look after each frame would be half of them all.
            eyes.look(instant, None);
        }
        if let Some(since) = hearing.open_since() {
            let from = instant
                .checked_sub(std::time::Duration::from_micros(now.saturating_sub(since)))
                .unwrap_or(instant);
            hearing.seen(who_said(&eyes.speakers(from, instant), faces_now.as_ref()));
        }
        hearing.tick(now);
        let now = microphones.settle(&mut mute, &mut lease, &mut hearing);
        if let Ok(mut typed) = told.typed.lock() {
            for waits in typed.drain(..) {
                let _ = waits.id.send(hearing.typed(waits.start_us, &waits.words));
            }
        }
        let (said_turns, said_lines) = hearing.take();
        for turn in said_turns {
            // Kept before it is said: its verdict may be back at once.
            if let Some(request) = turn.request {
                opened_as(request, &turn.line);
            }
            let _ = turns.publish_json(now, &turn);
        }
        for (at_us, said) in stt_uses.take() {
            let _ = stt.publish_json(at_us, &said);
        }
        for (request, line) in hearing.take_finals() {
            line_is(request, line.as_deref());
        }
        // Nothing said before the microphones shut is said after it.
        if hearing.take_shut() {
            told.unsettled().clear();
        }
        for line in told.to_say_again() {
            let _ = lines.publish_json(now, &line);
        }
        for line in said_lines {
            keep_began(&line);
            // Kept before it is said: its verdict may be back at once.
            if line.r#final {
                told.said(&line);
            }
            let _ = lines.publish_json(now, &line);
        }
        // Not the lease's own topic: it is said again a hundred times a
        // second, and is read above before anything is told.
        let wakes: Vec<_> = ears.iter().chain(std::iter::once(&mute)).collect();
        told.rest(&wakes, hearing.next_in(pai_bus::monotonic_us()));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
