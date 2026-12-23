//! `hearing/turn` and `hearing/line`, said by the voice (Brain v3,
//! `docs/brain-v3.md`: "`hearing/turn` (new) from `pai-voice`"), made from
//! what the voice already tells: its activity, state, words heard and verdict,
//! with the name heard and a touch. It was `pai-world`'s bridge until the
//! voice said them itself (the PM's "features" arrow); `pai-world` now only
//! reads `hearing/turn`. [`start`] runs it on a thread of the voice's own.
//!
//! - **The turn** comes from `voice/activity`, whether the person is
//!   speaking in the voice's listening turn (`PAI_EXPRESSION_OUT=on` on
//!   every lamp): a line opens at the first speech, pauses when speech
//!   stops, resumes when it starts again, and ends when the voice leaves
//!   listening, the person's words are heard whole, or the voice stops
//!   saying its activity. While a line is open the turn is said every
//!   100 ms, and once more as it ends.
//! - **The line** is said twice: as it opens (not final, with what is known
//!   of the call then: the name heard, or a touch) and when it is over
//!   (final, with the voice's verdict on it, `voice/turn`: answered is a line
//!   said to the lamp; held back, or no verdict, is not).
//! - **Who says it** (`who`, the contract's row): the person the eyes saw
//!   saying the line, never just the one face in view. The faces read
//!   speaking through the open line (`humans/faces/tracked`, by the voice's
//!   own rule, [`crate::speaking_faces::SpeakingFaces::speakers`]) must be
//!   one face, numbered as the world view numbers its people (nearest
//!   first, [`slot_of`]). A line placed, or whose placement changes or is
//!   taken back, while it is open is said again, not final, so memory
//!   recalls ahead of the turn (`memory/ahead`); the final line keeps the
//!   last placement. The voice's own ask of the mind (`mind/hear`) carries
//!   the same `who` ([`placed`]).
//!
//! No words, no names: ids, states and times only. A line's id is new
//! across restarts: this process's start tag and a count.
use pai_msgs::{
    Called, CalledWhy, Faces, HearingLine, HearingTurn, PersonActivity, PersonSlot, Speech,
    TurnState, TurnVerdict, Voice, VoiceState, VoiceTurn, WorldView,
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
/// A line whose words were heard whole waits this long for the voice's
/// verdict; with none by then it was not taken as said to the lamp.
pub const VERDICT_WAIT_US: u64 = 3_000_000;
/// At most this many lines wait for a verdict.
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
    who: Option<PersonSlot>,
}

/// A line over, waiting for its verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Waiting {
    line: String,
    request: u64,
    start_us: u64,
    ended_at: u64,
    who: Option<PersonSlot>,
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
    turns: Vec<HearingTurn>,
    lines: Vec<HearingLine>,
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

    /// The person's activity in the voice's listening turn (`voice/activity`).
    pub fn activity(&mut self, activity: &PersonActivity, at_us: u64) {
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
                    if open.state == TurnState::Pausing {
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

    /// The voice's state (`voice/state`): out of listening, the line is over.
    pub fn voice_state(&mut self, state: &VoiceState, at_us: u64) {
        if state.state != Voice::Listening && self.open.is_some() {
            self.end(at_us);
        }
    }

    /// What was heard (`voice/heard`): words heard whole end their line.
    pub fn heard(&mut self, speech: &Speech, at_us: u64) {
        if !speech.finished {
            return;
        }
        let Some(request) = speech.request else {
            return;
        };
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.request == request)
        {
            self.end(at_us);
        }
    }

    /// The voice's verdict on a turn (`voice/turn`): its line, final.
    pub fn verdict(&mut self, turn: &VoiceTurn, at_us: u64) {
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.request == turn.request)
        {
            self.end(at_us);
        }
        if let Some(at) = self.waiting.iter().position(|w| w.request == turn.request) {
            let waiting = self.waiting.remove(at).expect("found");
            let called = match turn.verdict {
                TurnVerdict::Answered => self
                    .called_between(waiting.start_us, waiting.ended_at)
                    .unwrap_or(Called {
                        open: true,
                        why: Some(CalledWhy::Window),
                    }),
                TurnVerdict::HeldBack => not_called(),
            };
            self.say_line(&waiting.line, true, called, waiting.who, waiting.start_us);
        }
    }

    /// The open line's start, while one is open: from when the eyes' looks
    /// say who is saying it.
    pub fn open_since(&self) -> Option<u64> {
        self.open.as_ref().map(|open| open.start_us)
    }

    /// Who the eyes saw saying the open line so far (`None`: nobody, or
    /// more than one face). A change is said at once, the line not final;
    /// the same placement is said once.
    pub fn seen(&mut self, who: Option<PersonSlot>) {
        let Some(open) = &mut self.open else {
            return;
        };
        if open.who == who {
            return;
        }
        open.who = who;
        let (line, called, start_us) = (open.line.clone(), open.called, open.start_us);
        self.say_line(&line, false, called, who, start_us);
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
        let (line, called, who, start_us) =
            (open.line.clone(), open.called, open.who, open.start_us);
        self.say_line(&line, false, called, who, start_us);
    }

    /// Time goes on: the open line's turn is said every 100 ms, a line whose
    /// voice went quiet ends, and a line that waited long enough for its
    /// verdict is said as not called.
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
            });
        }
        while let Some(first) = self.waiting.front() {
            if now_us.saturating_sub(first.ended_at) < VERDICT_WAIT_US {
                break;
            }
            let waiting = self.waiting.pop_front().expect("front");
            self.say_line(
                &waiting.line,
                true,
                not_called(),
                waiting.who,
                waiting.start_us,
            );
        }
    }

    fn begin(&mut self, activity: &PersonActivity, at_us: u64) {
        self.serial += 1;
        let tag = if self.tag.is_empty() {
            "world"
        } else {
            &self.tag
        };
        let line = format!("{tag}-line-{}", self.serial);
        let called = self.called(at_us).unwrap_or_else(not_called);
        self.say_line(&line, false, called, None, at_us);
        self.open = Some(Open {
            called,
            who: None,
            line,
            session: activity.session_id.clone(),
            request: activity.request,
            state: TurnState::Speaking,
            since_us: at_us,
            start_us: at_us,
            activity_at: at_us,
            said_at: None,
        });
    }

    /// The open line ends at `at_us`: its turn is said once more, as ended,
    /// and it waits for its verdict.
    fn end(&mut self, at_us: u64) {
        let Some(open) = self.open.take() else {
            return;
        };
        self.turns.push(HearingTurn {
            line: open.line.clone(),
            state: TurnState::Ended,
            since_us: at_us.max(open.since_us),
            request: Some(open.request),
        });
        self.waiting.push_back(Waiting {
            line: open.line,
            request: open.request,
            start_us: open.start_us,
            ended_at: at_us,
            who: open.who,
        });
        while self.waiting.len() > WAITING_MOST {
            let dropped = self.waiting.pop_front().expect("over");
            self.say_line(
                &dropped.line,
                true,
                not_called(),
                dropped.who,
                dropped.start_us,
            );
        }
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
    /// final, called for `typed` and with no `who`, since its words are whole and nobody was
    /// heard. Its id, from the same count as a heard line's.
    pub fn typed(&mut self, at_us: u64) -> String {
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
        self.say_line(&line, true, called, None, at_us);
        line
    }

    fn say_line(
        &mut self,
        line: &str,
        r#final: bool,
        called: Called,
        who: Option<PersonSlot>,
        start_us: u64,
    ) {
        let said = HearingLine {
            line: line.to_owned(),
            r#final,
            called,
            who,
            start_us: start_us.max(1),
        };
        if said.check().is_ok() {
            self.lines.push(said);
        }
    }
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
        .filter(|face| makes_a_code(&face.id))
        .map(|face| (face.id.as_str(), (face.ymax - face.ymin).clamp(0.0, 1.0)))
        .collect();
    seen.sort_by(|a, b| b.1.total_cmp(&a.1));
    seen.iter()
        .take(WorldView::PEOPLE_MOST)
        .position(|(face, _)| *face == id)
        .and_then(|at| PersonSlot::try_from(at).ok())
}

/// Whether `pai-world` makes `id` a code and so numbers its face
/// (`contract::to_code`: trimmed, lower case, anything but a letter, digit,
/// `_`, `-`, `:` or `.` as `_`, cut to [`pai_msgs::BRAIN_CODE_MOST`], and
/// something left once `_` is trimmed from both ends).
fn makes_a_code(id: &str) -> bool {
    id.trim()
        .chars()
        .take(pai_msgs::BRAIN_CODE_MOST)
        .map(|c| c.to_ascii_lowercase())
        .any(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-:.".contains(c))
}

/// The one face read speaking through a line (`speakers`), as a slot of
/// `faces`; none when no face or more than one was.
pub fn who_said(speakers: &[String], faces: Option<&Faces>) -> Option<PersonSlot> {
    match (speakers, faces) {
        ([one], Some(faces)) => slot_of(faces, one),
        _ => None,
    }
}

/// How many lines' placements [`placed`] keeps: more than wait for a verdict.
const PLACED_MOST: usize = 16;

/// The newest lines said and who each was placed on, for the voice's own
/// ask of the mind ([`placed`]). Memory only, ids and slots.
static PLACED: std::sync::Mutex<VecDeque<(String, Option<PersonSlot>)>> =
    std::sync::Mutex::new(VecDeque::new());

/// Who `hearing/line` last placed the line `line` on: what the voice's ask
/// of the mind (`mind/hear`) says of the same line. None for a line not
/// said here, or placed on nobody.
pub fn placed(line: &str) -> Option<PersonSlot> {
    let kept = PLACED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.iter()
        .rev()
        .find(|(said, _)| said == line)
        .and_then(|(_, who)| *who)
}

/// Keeps `line`'s newest placement for [`placed`].
fn keep_placed(line: &HearingLine) {
    let mut kept = PLACED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|(said, _)| *said != line.line);
    kept.push_back((line.line.clone(), line.who));
    while kept.len() > PLACED_MOST {
        kept.pop_front();
    }
}

/// The voice's own topics and the two calls it reads, under this name.
pub const SUBSCRIBER: &str = "voice_hearing";
/// How often the thread looks: well inside the turn's 100 ms.
pub const LOOK_EVERY: std::time::Duration = std::time::Duration::from_millis(20);

/// Says `hearing/turn` and `hearing/line` on `bus_root`, on a thread of the
/// voice's own, once per process. A bus that can't be opened leaves them
/// unsaid, with one journal line; the voice goes on.
/// Typed lines waiting for the thread ([`typed_line`]): when each began, and where its id goes.
static TYPED: std::sync::Mutex<Vec<(u64, std::sync::mpsc::Sender<String>)>> =
    std::sync::Mutex::new(Vec::new());

/// The longest a typed line waits for the thread to say it.
pub const TYPED_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

/// Says a line typed on the lamp itself, begun at `start_us`, on `hearing/line`
/// ([`Hearing::typed`]), and gives its id; none when the thread doesn't say it in
/// [`TYPED_WAIT`] (it isn't running).
pub fn typed_line(start_us: u64) -> Option<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    TYPED.lock().ok()?.push((start_us, tx));
    rx.recv_timeout(TYPED_WAIT).ok()
}

pub fn start(bus_root: &std::path::Path) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    let root = bus_root.to_owned();
    STARTED.call_once(move || {
        let started = std::thread::Builder::new()
            .name("pai-voice-hearing".into())
            .spawn(move || match pai_bus::Bus::new(&root) {
                Ok(bus) => {
                    if let Err(error) = run(&bus, &std::sync::atomic::AtomicBool::new(false)) {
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
/// name (`bus_out::SOURCE`).
pub fn run(bus: &pai_bus::Bus, stop: &std::sync::atomic::AtomicBool) -> std::io::Result<()> {
    use pai_msgs::{NameHeard, TouchEvent};
    let source = crate::bus_out::SOURCE;
    let mut turns =
        bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), source)?;
    let mut lines =
        bus.publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), source)?;
    let topics = [
        (PersonActivity::TOPIC, PersonActivity::TYPE),
        (VoiceState::TOPIC, VoiceState::TYPE),
        (Speech::TOPICS[0], Speech::TYPE),
        (VoiceTurn::TOPIC, VoiceTurn::TYPE),
        (NameHeard::TOPIC, NameHeard::TYPE),
        (TouchEvent::TOPIC, TouchEvent::TYPE),
        (Faces::TOPIC, Faces::TYPE),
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
    eprintln!("pai-voice: hearing/turn and hearing/line said by the voice");
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        let mut looked = false;
        for (at, ear) in ears.iter_mut().enumerate() {
            while let Ok(Some(message)) = ear.recv(std::time::Duration::ZERO) {
                if message.expired {
                    continue;
                }
                let now = pai_bus::monotonic_us();
                match topics[at].0 {
                    Faces::TOPIC => {
                        if let Ok(faces) = message.parse::<Faces>() {
                            let frame = (message.header.boot.as_str(), message.header.seq);
                            eyes.look(std::time::Instant::now(), Some((frame, &faces)));
                            faces_now = Some(faces);
                            looked = true;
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
                    VoiceTurn::TOPIC => {
                        if let Ok(value) = message.parse::<VoiceTurn>() {
                            hearing.verdict(&value, now);
                        }
                    }
                    NameHeard::TOPIC => hearing.name_heard(now),
                    // As pai-world took it: one with touch controls off is
                    // not a call.
                    TouchEvent::TOPIC => {
                        if message
                            .parse::<TouchEvent>()
                            .is_ok_and(|touch| touch.enabled)
                        {
                            hearing.touch(now);
                        }
                    }
                    _ => {
                        if let Ok(value) = message.parse::<Speech>() {
                            hearing.heard(&value, now);
                        }
                    }
                }
            }
        }
        let now = pai_bus::monotonic_us();
        let instant = std::time::Instant::now();
        if !looked {
            // Nothing fresh from the eyes: counted as no face speaking, at
            // most once each of their periods.
            eyes.look(instant, None);
        }
        if let Some(since) = hearing.open_since() {
            let from = instant
                .checked_sub(std::time::Duration::from_micros(now.saturating_sub(since)))
                .unwrap_or(instant);
            hearing.seen(who_said(&eyes.speakers(from, instant), faces_now.as_ref()));
        }
        hearing.tick(now);
        if let Ok(mut typed) = TYPED.lock() {
            for (start_us, id) in typed.drain(..) {
                let _ = id.send(hearing.typed(start_us));
            }
        }
        let (said_turns, said_lines) = hearing.take();
        for turn in said_turns {
            let _ = turns.publish_json(now, &turn);
        }
        for line in said_lines {
            keep_placed(&line);
            let _ = lines.publish_json(now, &line);
        }
        std::thread::sleep(LOOK_EVERY);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
