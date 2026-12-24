//! The wire between the coordinator and its voice worker (`second`, or a
//! cached fixture's): what a request sends, what an answer brings back, the
//! worker's flags, and the notes both sides hold a turn to. The answer side
//! is [`crate::second_provider`].
use crate::{provider_link::LinkFailure, visual_context::Source as VisualSource};
use serde::{Deserialize, Serialize};
use std::{io, str::FromStr};

mod reminder_policy;
/// Files the provider worker is told of by its flags.
#[derive(Default)]
pub struct Files {
    /// The eyes' newest frame (`--eyes-look`).
    pub look: Option<std::path::PathBuf>,
    /// A look is a full look (`--eyes-look-full`, #836).
    pub look_full: bool,
    /// The conversation's thread (`--thread-file`).
    pub thread: Option<std::path::PathBuf>,
    /// Whether a new session is told how things stand (`--session-fact`).
    pub session_fact: bool,
    /// Whether the session is told how busy the room is (`--room-facts`).
    pub room_facts: bool,
    /// Whether a line said over the lamp's reply and left unanswered is
    /// kept out of the busy room's count (`--cut-ins-not-talk`).
    pub cut_ins_not_talk: bool,
    /// Where the room is kept across a restart (`--room-file`, #1465).
    pub room_file: Option<std::path::PathBuf>,
    /// Whether a stuffy room is told beside what a person says
    /// (`--air-facts`, `crate::air_told`).
    pub air_facts: bool,
    /// Whether an unwell part is told beside what a person says
    /// (`--health-facts`, `crate::health_told`).
    pub health_facts: bool,
    /// What the model may do other than speak (`--tools`, `--actions-dir`).
    pub tools: crate::tools::Settings,
    /// Whether the lamp's own rule for whom it answers is applied
    /// (`--attention`).
    pub attention: bool,
    /// Whether that rule is in its busy form (`--attention-busy`).
    pub attention_busy: bool,
    /// Whether a name heard close to the lamp counts as a call in a busy
    /// room (`--attention-near`).
    pub attention_near: bool,
    /// Whether "the lamp" said in passing is no call
    /// (`--name-in-passing-ignored`, #829).
    pub name_in_passing_ignored: bool,
    /// Whether a stop said over the lamp's answer is answered with one fixed
    /// line, not asked of the model (`--spoken-stop-ends`,
    /// `PAI_SPOKEN_STOP_ENDS`, [`crate::spoken_stop`], #3985).
    pub spoken_stop_ends: bool,
    /// Whether texts from the Autonomous app are answered in text, on the
    /// second route's model (`--messages`, `PAI_MESSAGES`,
    /// [`crate::messages`], #1673). Only the second route's worker answers.
    pub messages: bool,
    /// Whether, in a busy room, the second route's rule lets a line out as
    /// the conversation going on only from the one the lamp answered
    /// (`--going-on-same-one`, the same-speaker rule,
    /// [`crate::going_on_same_one`], #2191).
    pub going_on_same_one: bool,
    /// Whether, in a busy room, the second route's rule holds a line let
    /// out only as the conversation going on that turns to someone else
    /// (`--turned-away`, `PAI_TURNED_AWAY`, [`crate::turned_away`], #3882).
    pub turned_away: bool,
    /// Whether the second route holds an answer's hand-on to memory until
    /// it is known how much of it was heard (`--said-as-heard`,
    /// [`crate::said_as_heard`]).
    pub said_as_heard: bool,
    /// Whether an answer is played only when the lamp was spoken to
    /// (`--spoken-to`, #829).
    pub spoken_to: bool,
    /// Whether the name is held to the day's own bars as well
    /// (`--spoken-to-by-day`, `crate::attention::BY_DAY_FLAG`).
    pub spoken_to_by_day: bool,
    /// The same-voice check's model (`--same-voice-model`, #829): a line in
    /// another voice than the conversation's is no part of it. Only with
    /// `spoken_to`.
    pub same_voice: Option<std::path::PathBuf>,
    /// Its prints are for the linked services' judging only
    /// (`--same-voice-for-services`, `PAI_SAME_VOICE_FOR=services`): the
    /// second route makes them only with services, and no conversation rule
    /// reads them; the Live route, which has no services' judge, none.
    pub same_voice_for_services: bool,
    /// Whether each request is judged said to the lamp from close to it,
    /// published, and let out in a busy room (`--addressed`,
    /// `crate::addressed`).
    pub addressed: bool,
    /// Always false: the name signal (`--name-signal`, `PAI_NAME_SIGNAL`)
    /// was removed as measured worse (attention.md). Kept only for the
    /// second route's worker, which still reads it.
    pub name_signal: bool,
    /// Whether the model is told beside what it hears that the lamp's
    /// name was heard (`--name-note`).
    pub name_note: bool,
    /// Whether, in a busy room, that waits for someone turned to the lamp
    /// (`--name-note-busy-face`).
    pub name_note_busy_face: bool,
    /// Whether the note says the name may have sounded like another word
    /// (`--name-note-heard-as`, `PAI_NAME_NOTE_HEARD_AS`, #829).
    pub name_note_heard_as: bool,
    /// Whether a tap on the lamp's head counts as a call (`--head-touch`).
    pub head_touch: bool,
    /// The lamp's bus, if how the room is gets published on it
    /// (`--bus-root`).
    pub bus_root: Option<std::path::PathBuf>,
    /// Where whom it answered is recorded (`--first-output-log`,
    /// [`crate::first_output`]), if anywhere.
    pub first_output: Option<std::path::PathBuf>,
    /// Whether a short sound let through in a quiet room is held unless
    /// something shows it was said to the lamp (`--sounds-checked`,
    /// `crate::not_speech::CHECKED`). Only with `attention`.
    pub sounds_checked: bool,
    /// Whether the model is told, while a request is heard, that its words
    /// name one of the staff (`--staff-note`, `crate::staff_note`). Only
    /// with the tasks part.
    pub staff_note: bool,
    /// Whether a holding-only answer is reported for one continuation.
    pub holding_answer: bool,
    /// Whether, on both routes, a face turned to the lamp lets no line out
    /// alone and the conversation going on ends soon after the lamp's own
    /// words (`--name-or-follow-up`, `PAI_NAME_OR_FOLLOW_UP`,
    /// [`crate::name_or_follow_up`]). Only with the attention rule.
    pub name_or_follow_up: bool,
}
/// What the flags after a provider worker's configuration ask for, in the
/// order `coordinator::provider_arguments` passes them: the files and the
/// camera context. A flag out of its place or unknown is
/// refused (by the camera context's parse, which takes the rest).
pub type Parsed = (Files, Option<VisualSource>);
pub fn parse_flags(dir: &std::path::Path, flags: &[String]) -> io::Result<Parsed> {
    let (look, flags) = crate::sight::take_look(flags)?;
    let (look_full, flags) = crate::sight::take_look_full(flags);
    let (thread, flags) = crate::thread::take_file(flags)?;
    let (session_fact, flags) = crate::session_fact::take(flags);
    let (room_facts, flags) = crate::room_told::take(flags);
    let (cut_ins_not_talk, flags) = crate::room_told::take_cut_ins(flags);
    let (room_file, flags) = crate::room_told::take_file(flags)?;
    let (air_facts, flags) = crate::air_told::take(flags);
    let (health_facts, flags) = crate::health_told::take(flags);
    let (mut tools, flags) = crate::tools::take(flags)?;
    let (attention, flags) = crate::attention::take(flags);
    let (attention_busy, flags) = crate::attention::take_busy(flags);
    let (attention_near, flags) = crate::attention::take_near(flags);
    let (name_in_passing_ignored, flags) = crate::attention::take_passing(flags);
    let (spoken_to, flags) = crate::attention::take_spoken_to(flags);
    let (spoken_to_by_day, flags) = crate::attention::take_by_day(flags);
    let (same_voice, flags) = crate::same_voice::take(flags)?;
    let (same_voice_for_services, flags) = crate::same_voice::take_for_services(flags);
    let (addressed, flags) = crate::addressed::take(flags);
    let flags = crate::attention::take_name(flags);
    let (name_note, name_note_busy_face, flags) = crate::called::take(flags);
    let (name_note_heard_as, flags) = crate::called::take_heard_as(flags);
    let (head_touch, flags) = crate::attention::take_head_touch(flags);
    let (head_sleep, flags) = crate::without_a_tool::take_head_sleep(flags);
    tools.head = crate::without_a_tool::Head::of(head_touch, head_sleep);
    let (bus_root, flags) = crate::bus_out::take_root(flags)?;
    let (first_output, flags) = crate::first_output::take(flags)?;
    let (sounds_checked, flags) = crate::not_speech::take_checked(flags);
    let (staff_note, flags) = crate::staff_note::take(flags);
    let (spoken_stop_ends, flags) = crate::spoken_stop::take(flags);
    let (holding_answer, flags) = crate::holding_answer::take(flags);
    let (messages, flags) = crate::messages::take(flags);
    let (going_on_same_one, flags) = crate::going_on_same_one::take(flags);
    let (turned_away, flags) = crate::turned_away::take(flags);
    let (said_as_heard, flags) = crate::said_as_heard::take(flags);
    let (name_or_follow_up, flags) = crate::name_or_follow_up::take(flags);
    // The faint floor, for each line's end in the journal (#8776).
    let flags = crate::second_provider::net::take_sent_floor(flags);
    // `start_agent_task` says what the staff's note asks, when it is sent.
    if let Some(place) = tools.tasks.as_mut() {
        place.staff_note = staff_note;
    }
    let visual = VisualSource::parse(dir, flags)?;
    let files = Files {
        look,
        look_full,
        thread,
        session_fact,
        room_facts,
        cut_ins_not_talk,
        room_file,
        air_facts,
        health_facts,
        tools,
        attention,
        attention_busy,
        attention_near,
        name_in_passing_ignored,
        spoken_to,
        spoken_to_by_day,
        same_voice,
        same_voice_for_services,
        addressed,
        name_signal: false,
        name_note,
        name_note_busy_face,
        name_note_heard_as,
        head_touch,
        bus_root,
        first_output,
        sounds_checked,
        staff_note,
        spoken_stop_ends,
        holding_answer,
        messages,
        going_on_same_one,
        turned_away,
        said_as_heard,
        name_or_follow_up,
    };
    Ok((files, visual))
}
/// The value of `--provider-continuation`, which chose how Gemini Live's
/// transport kept a next request's start back. The second route never read
/// it. It is still taken, and recorded in `run_start`, because every voice
/// unit's ExecStart names it: refused, a lamp whose unit is older than its
/// binary would have no voice.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Continuation {
    #[default]
    Off,
    KeptStart,
}
impl Continuation {
    pub const FLAG: &'static str = "--provider-continuation";
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::KeptStart => "kept-start",
        }
    }
}
impl FromStr for Continuation {
    type Err = io::Error;
    fn from_str(value: &str) -> io::Result<Self> {
        match value {
            "off" => Ok(Self::Off),
            "kept-start" => Ok(Self::KeptStart),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "provider continuation must be off or kept-start",
            )),
        }
    }
}
/// Whether a Start's soft lead is none, and left off the wire (#4226).
fn no_soft_lead(lead_us: &u64) -> bool {
    *lead_us == 0
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProviderInput {
    Start {
        request: u64,
        /// The connection selected at admission, never replaced at dequeue.
        session: u64,
        privacy_generation: u64,
        /// The same utterance going on after the lamp ended it, soon after
        /// the end or after an end sent early (`EndedTurn::goes_on_in`,
        /// `continue_after_early_end` in the coordinator), said only with
        /// `PAI_CUT_KEEPS_NAME=on` ([`crate::attention::cut_keeps_name`]):
        /// the busy-room rule keeps what it knew of the request before.
        /// Without the switch it is never sent, and the Start is as it was.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        continues: bool,
        /// The request goes on from one whose end was sent early and given
        /// up when the person spoke again (`--early-end-ms`): the
        /// second route answers both as one request. Left off the wire when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        continues_cut_off: bool,
        /// The line began over the lamp's reply (a reply was in hand when it
        /// was admitted), whether or not the reply had made a sound. It gets
        /// no staff's note (`crate::staff_note`). The same-voice check goes by
        /// `over_the_lamps_voice` instead, since a reply in hand is often
        /// silent (#829). Left off the wire when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        over_the_lamp: bool,
        /// The first request after a hand or the lamp's head stopped its
        /// speech (`hand_stop`, `head_stop`): the model is told the person
        /// stopped it ([`STOPPED_NOTE`], #829, the first builder at 16:33).
        /// Left off the wire when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        after_stop: bool,
        /// The line began soon after the lamp's own words finished playing,
        /// not over them (follows on): the model is told it may
        /// follow on from them ([`crate::follows_on::NOTE`]), unless the
        /// room is busy. Left off the wire when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        follows_on: bool,
        /// The line began while the lamp's own answer could be heard: its
        /// reply had sound or was playing, not only in hand. With
        /// the cut-in exclusion, left unanswered it isn't counted
        /// toward a busy room (`crate::room_told`, #828). The same-voice
        /// check never judges it: what was heard of it is the lamp's voice as
        /// much as the person's ([`crate::same_voice`], #829). Left off the
        /// wire when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        over_the_lamps_voice: bool,
        /// With `--said-as-heard`, the reply this line cut, or the one
        /// the Stop before it cut: its request and how much of it was played
        /// ([`crate::said_as_heard::HeardOfCut`]). The second route then keeps
        /// only those words of it as the lamp's. Left off the wire otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        heard_of_cut: Option<crate::said_as_heard::HeardOfCut>,
        /// How long the line's sound begins before its usual start, the
        /// detector's 300 ms pre-roll, by the soft start's lead
        /// in microseconds, never more than
        /// [`crate::activity::SOFT_START_LEAD_BLOCKS`] blocks' worth, and 0
        /// for any start that is not an ordinary one (#4226). The second
        /// route dates the name at the line's start from the usual start with
        /// `PAI_NAME_START_USUAL=on`. Left off the wire when 0.
        #[serde(default, skip_serializing_if = "no_soft_lead")]
        soft_lead_us: u64,
    },
    Audio {
        request: u64,
        privacy_generation: u64,
        sequence: u64,
        read_completed_at_us: u64,
        samples: Vec<i16>,
    },
    End {
        request: u64,
        privacy_generation: u64,
        /// Judged a sound and sent only for the model to judge by its sound
        /// (`PAI_SHORT_SOUNDS`, [`crate::not_speech::sent_anyway`]): left
        /// unanswered, it is not talk the lamp ignored, and the room
        /// ([`crate::room_told`]) and the run of unanswered requests do not
        /// count it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sound: bool,
        /// The request took over from the lamp's own answer: a cut-in after
        /// a yield (#926). Without it the End is as it was.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        cut_in: bool,
    },
    /// The request in hand was only the lamp's name, and its call's wait
    /// ran out with nothing more said (`--call-wait-ms`, #782). Sent just
    /// before its End, only then: the model is told so beside the request
    /// ([`CALLED_NOTE`]) and answers as someone who hears their name does.
    Called {
        request: u64,
        privacy_generation: u64,
    },
    /// How much of the request's line held speech, by the coordinator's own
    /// speech detector (the same caller, #9697 goal 2): its blocks of
    /// [`pai_audio::BLOCK_MS`] scored 0.5 or more, the span from the first
    /// of them to the line's last block, and their levels' middle and upper
    /// tenth on the face's scale. Sent just before its End, and only with
    /// that switch set, so a run without it sends what it always sent; the
    /// second route's one rule reads it ([`crate::second_provider::same_caller`]),
    /// and the Live route ignores it.
    Voiced {
        request: u64,
        privacy_generation: u64,
        blocks: u32,
        span_ms: u32,
        median: u8,
        upper_tenth: u8,
    },
    /// The request's line has gone quiet for a moment
    /// (`PAI_SECOND_EARLY_FINALIZE=on`, `coordinator::early_finalize`):
    /// the second route asks its speech to text for the words so far, the
    /// stream kept open. The Live worker takes nothing from it.
    Paused {
        request: u64,
        privacy_generation: u64,
    },
    /// The request in hand is a cut-in whose yield committed before its
    /// words came, and they came a stop phrase while the commit waited
    /// (`PAI_STOP_WORDS_COMMIT_WAITS=on`, #5076), sent before its End,
    /// only then: the second route takes `words` as the line's when its own
    /// are no stop, and ends it with the stop line
    /// (`PAI_SPOKEN_STOP_ENDS`). The Live worker takes nothing from it.
    StopWords {
        request: u64,
        privacy_generation: u64,
        words: String,
    },
    /// Coordinator proof that every original microphone read in this input
    /// was outside speaker playback and its tail. Sent before the actual End;
    /// absent or stale proof cannot authorize setup controls.
    SetupInput {
        request: u64,
        privacy_generation: u64,
        camera_generation: u64,
        capture: SetupCapture,
    },
    /// The request in hand is onboarding's sentence (#1803), sent just
    /// after its Start: its words are counted by the coordinator and kept
    /// nowhere else, neither in the thread, the memory's journal nor a
    /// later prompt, and no answer to it is kept either
    /// ([`crate::thread::count_only`]).
    CountOnly {
        request: u64,
        privacy_generation: u64,
    },
    /// The request in hand began while onboarding's `how_you_sound` waits
    /// for a call (#3504). The second route reports the name alone to
    /// the step and proceeds normally. The Live worker ignores this mark.
    StepCall {
        request: u64,
        privacy_generation: u64,
    },
    /// The request in hand began while onboarding is under way, with
    /// `PAI_SLEEP_ASKED=on` (#3748), sent just after its Start: a
    /// `go_to_sleep` it calls is answered not now ([`crate::sleep_asked`]).
    Onboarding {
        request: u64,
        privacy_generation: u64,
    },
    /// The request in hand began in a turn a computer opened through
    /// pai-control (`crate::control_turn`), sent just after its Start:
    /// the busy-room rule takes it as a call, as a tap on the head
    /// (`crate::attention::Attention::turn_opened`), on the Live worker
    /// and on the second route (`second_provider::Engine::opening`).
    TurnOpened {
        request: u64,
        privacy_generation: u64,
    },
    /// The lamp said a line of its own not long before the request in hand
    /// began, last heard at `until_us` by the host's monotonic clock: a line
    /// `voice/say` asked, which the coordinator plays itself and no provider
    /// hears of. Sent after the request's Start and before its End: the second route's one
    /// rule counts it as the lamp's words
    /// ([`crate::second_provider::Did::OwnLine`]), so a reply to what the
    /// lamp said unprompted needs no name. The Live worker takes nothing
    /// from it.
    LampSaid {
        request: u64,
        privacy_generation: u64,
        until_us: u64,
    },
    /// Whether the walk is under way (`onboarding::set_under_way`), told
    /// the worker with each turn in hand while it is, and once as it ends:
    /// the second route's replies drop the walk's step words in its own
    /// process, which never reads the coordinator's (#5931). The Live
    /// worker takes nothing from it.
    /// The look the coordinator still holds as this line begins, parked or
    /// about to go (`PAI_LOOK_CARRIES_STILL`): the turn that asked it and
    /// the id its still was asked with (`sight::still_id`). Only that look,
    /// with that still, may be carried by this line on the second route;
    /// one the coordinator let go (a stop, a head touch, a gap, a mute, a
    /// privacy close, a line that played) is never told. Sent just after the
    /// line's Start, and only with the switch on. The Live worker takes
    /// nothing from it.
    LookHeld {
        request: u64,
        privacy_generation: u64,
        look: u64,
        still: u64,
    },
    /// The look told held with the line `request` (`LookHeld`) let go by the
    /// coordinator before that line answered it: the lines that parked it
    /// did not end in time, one of them played, a newer look was asked, or a
    /// push. The route carries it no more, lets go one it carries now, never
    /// putting it back, and lets go its own parked ask of it
    /// (`PAI_LOOK_CARRIES_STILL`, the re-review's P3 on #9756). The Live
    /// worker takes nothing from it.
    LookLetGo {
        request: u64,
        privacy_generation: u64,
        look: u64,
    },
    WalkUnderWay {
        request: u64,
        privacy_generation: u64,
        on: bool,
        /// The first update's waiting line while it holds the walk (#6284,
        /// `onboarding::set_updating`), for the worker's process: a person's
        /// line is answered with it, no chat. Absent otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        updating: Option<String>,
        /// Where the walk Lamp leads by voice stands (#8871,
        /// `onboarding::walk_v2`): its own lines for "which step?", "how
        /// many more?" and "is setup done?", said as they are, no chat.
        /// Absent with its switch off.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<Box<crate::onboarding::walk_v2::StateLines>>,
    },
    /// Trusted whole playback of the exact long-make news in this admitted
    /// request. The provider retains the original make/person/walk binding;
    /// this message alone cannot grant it or revive a retired request.
    LongMakeHeard {
        request: u64,
        privacy_generation: u64,
        key: String,
    },
    /// A whole request in writing, for a turn the lamp begins itself: it is
    /// a start and an end at once and carries no sound.
    Written {
        request: u64,
        session: u64,
        privacy_generation: u64,
        text: String,
        /// The lamp is taking a look: the eyes' newest frame goes with the
        /// note, if they are open and this worker was told where it is.
        #[serde(default)]
        look: bool,
        /// The turn goes on with a skill's search a person asked for on the
        /// second route: its newest look's turn
        /// (`coordinator::look_note`). A skill's look asked in it is taken,
        /// though the lamp wrote it (`PAI_SECOND_SKILL_LOOK`); every other
        /// turn the lamp wrote takes none. Sent only when true, so the wire
        /// is as before for every other turn and on the Live route.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        search: bool,
        /// For a look's turn (`look`) with `PAI_LOOK_OUTLASTS_WORDLESS` on:
        /// the turn that asked that look. The second route takes only that
        /// look's parked ask for it, never another look's (the re-review's
        /// P3 on #9756). The coordinator sets it on every look's turn while
        /// that switch is on, whichever route answers; the Live worker reads
        /// nothing from it. With the switch off, and for every other turn,
        /// it is left off the wire, as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        look_of: Option<u64>,
        /// A skill's own note marked `moment` (`say::Ticket::moment`,
        /// #10683): the second route frames it as a moment and offers
        /// `stay_quiet` on it alone. Left off the wire when false; the Live
        /// worker reads nothing from it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        moment: bool,
        /// A quoted line (the agent's answer `say::Words::Agent`, a made
        /// skill's words `say::Words::Made`): the second route asks it with no functions declared and runs none
        /// called, and keeps it out of memory. The Live route never gets one
        /// (the say service refuses it there). Sent only when true.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        quoted: bool,
        /// A finished task's news, the lamp telling it (`lamp_tells_news`):
        /// the second route waits [`crate::second_provider::WRITTEN_NEWS_BEGIN_WITHIN`]
        /// for its first round, with no switch; given up, the news is lost
        /// (#10162, lamp-b028 on 11 Dec: task 70's news ended unanswered at
        /// 3006 ms). The Live worker reads nothing from it. Sent only when
        /// true.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        news: bool,
        /// A person's line typed on the lamp itself (`crate::typed_line`): the person's words,
        /// not the lamp's note, answered as a line said to it. Its `hearing/line` id, by which
        /// the mind's talk for it is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        typed: Option<String>,
    },
    /// A turn of its own for a talk sent in pieces (`voice/say`'s `talk`),
    /// by the name its words are kept under. The second route's alone.
    Talk {
        request: u64,
        session: u64,
        privacy_generation: u64,
        name: String,
    },
    /// A due occurrence whose durable identity is owned by the coordinator's
    /// consumer. The provider receives data, never permission to run tools.
    Reminder {
        request: u64,
        session: u64,
        privacy_generation: u64,
        text: String,
        late: bool,
        late_by_ms: Option<u64>,
        /// Others as late, said with it in one line (29e7, 2 Nov).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        also: Vec<String>,
        /// Said once more after a line cut it with some of it played: a
        /// repeat ([`crate::reminders::Offer::again`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        again: bool,
        /// The Schedule ids said in it, its own then those joined, for the
        /// second route's reminder rows (`PAI_SERVICE_RECORDS_REMINDERS`,
        /// [`crate::service_records::reminder_rows::said`]). Given only
        /// with that switch on, so the packet is as before when off.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ids: Vec<u64>,
        /// A timer (Schedule's `kind`), not a reminder: at the usage limit
        /// the second route rings it with its own fixed line
        /// (#7642). Sent only when true, so an
        /// older build's packet is a reminder's.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        timer: bool,
    },
}
/// First and last microphone read completions of one setup-control input.
/// These are capture times, never transcript-delivery times.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupCapture {
    pub first_read_us: u64,
    pub last_read_us: u64,
}
impl SetupCapture {
    pub(crate) fn valid(self) -> bool {
        self.first_read_us != 0 && self.last_read_us >= self.first_read_us
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchCall {
    pub name: String,
    pub args: serde_json::Value,
}
/// Device monotonic microseconds on an explicitly instrumented second-route turn.
/// POST timing is the first poll of the HTTP client, before any network receipt.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderStageClocks {
    pub http_posts: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stt_final_ready_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_poll_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success_headers_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_text_delta_us: Option<u64>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProviderOutput {
    Ready {
        setup_us: u64,
    },
    Started {
        request: u64,
        /// The connection that actually accepted Start, never current link state.
        session: u64,
        waiting_for_barrier: bool,
    },
    Audio {
        /// Provider answer audio: Second speech packets or Live model output,
        /// never a locally injected wait cue or announcement.
        /// Older workers omit it and therefore cannot establish this proof.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        spoken: bool,
        request: u64,
        sequence: u64,
        /// Wrapper event observation, not a socket-read or acoustic timestamp.
        provider_event_at_us: u64,
        source_frames: usize,
        source_offset: usize,
        samples: Vec<i16>,
    },
    Transcript {
        request: Option<u64>,
        text: String,
        finished: bool,
    },
    /// Final, original captured words from the Second route after its input
    /// checks. The coordinator must join this to its own current capture proof.
    PersonTranscript {
        request: u64,
        privacy_generation: u64,
        capture: SetupCapture,
        text: String,
    },
    GenerationComplete {
        request: u64,
    },
    Interrupted {
        request: u64,
    },
    TurnComplete {
        request: u64,
        idle: bool,
    },
    /// The failed calls and proofs of `request`, from the second worker (a
    /// process of its own) to the coordinator, sent before the request's
    /// `TurnComplete` (#8726, `turn_ledger`): the coordinator's ledger makes the
    /// turn's record, and the calls fail in the worker. Numbers and fixed
    /// names only.
    Cases {
        request: u64,
        failed: Vec<pai_msgs::doctor::FailedCall>,
        proofs: Vec<pai_msgs::doctor::Proof>,
    },
    /// A holding answer (a short wait phrase, or a last sentence promising
    /// a check, `holding_answer::holding_only`) with no function call.
    /// Observed before its idle TurnComplete; no input or speech is granted.
    HoldingAnswer {
        request: u64,
        session: u64,
    },
    /// pai-skills (`skills/call`) offered a recording for this spoken tool call.
    /// The coordinator still owns confirmation playback and every final guard.
    RequestedAudio {
        request: u64,
        session: u64,
        offer: pai_msgs::RequestedAudioOffer,
    },
    /// What was heard for `request` made no sense in the conversation and
    /// its answer is held (#926): the coordinator asks again. Sent before
    /// the request's `TurnComplete`.
    Unclear {
        request: u64,
        why: String,
        /// Whether the lamp hums its "hm?" for `request` rather than ask the
        /// model: it ended as a cut-in over the lamp's answer
        /// (`ProviderInput::End { cut_in: true }`), with `PAI_MISHEARD_HUM`
        /// ([`crate::misheard_hum`]). Sent only when true, so the wire is
        /// as before without the switch.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        cut_in: bool,
    },
    /// A skill's function the model called for `request` was answered with
    /// `"look": true` (a skill's look step, #941): the coordinator takes
    /// the full look for that turn itself, as if the lamp had said it
    /// would look, for `session`, the one that made the call. With
    /// `dropped`, the look is not taken, and why: the answer never reached
    /// the model, or the turn is one the lamp wrote itself.
    LookAsked {
        request: u64,
        session: u64,
        dropped: Option<String>,
        /// A skill's look on the second route: a search the person asked
        /// for, which may go on in the lamp's own turns after it
        /// (`ProviderInput::Written`'s `search`). Never for the route's own
        /// look call (`take_a_look`), nor on the Live route. Sent only when
        /// true, so the wire is as before for every other look.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        search: bool,
        /// With `search`, the skill's call that asked the look, as the model
        /// made it. Sent only when there is one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call: Option<SearchCall>,
    },
    /// A spoken line `request` on the second route carried the still of a
    /// look parked by it (`PAI_LOOK_CARRIES_STILL`): the look asked in turn
    /// `look` is answered in that line's turn, so the coordinator lets its
    /// parked look go and never sends its look turn after the line. Sent
    /// only with the switch on.
    LookCarried {
        request: u64,
        session: u64,
        look: u64,
    },
    /// A spoken line `request` that carried the still of the look asked in
    /// turn `look` (`LookCarried` not sent) put it back as parked: its answer
    /// played nothing (a silent decline, a failure, a chat that never began,
    /// a still refused), or a newer line cut it first. The look was not
    /// answered: what that line played (a wait sound, "my thoughts are
    /// slow") never drops it, and the coordinator sends it on as its own look
    /// turn once the lines over it end. Sent only with
    /// `PAI_LOOK_CARRIES_STILL` on (the look run's finding on #9756, 9 Dec).
    LookPutBack {
        request: u64,
        session: u64,
        look: u64,
    },
    /// `PAI_LOOK_SAYS_AT_ONCE` (`crate::look_at_once`): the second route
    /// said its look phrase ("Let me look.") for the spoken line `request`
    /// as its forced round 1 was asked, before any call (`taken_back`
    /// false): the look the phrase's words ask is that line's own, which its
    /// call's ask (or the route's own, for a round with none) joins, its wait
    /// to begin counted from that ask. Told again with `taken_back` when
    /// that round was refused (a usage limit, a 4xx) before any look was
    /// asked: the look the phrase's words asked is dropped, and the line's
    /// later words ask none, so no still is sent for it. Sent only with the
    /// switch on; no input or speech is granted by it.
    LookAtOnce {
        request: u64,
        taken_back: bool,
    },
    /// `check_agent_task` answered `request` with a finished task's news, and
    /// the answer reached the model (#1390): the coordinator puts its `key` on
    /// that turn, so the tasks part is told it was heard only once the turn
    /// is heard whole, as news told unasked is.
    NewsAnswered {
        request: u64,
        key: String,
    },
    /// The second route answered `request` as a stop said over, or just
    /// after, the lamp's answer (`PAI_SPOKEN_STOP_ENDS`): a reminder's ring
    /// that line cut is held, not rung once more (always, the
    /// Reviewer-lead's P2 on #5351).
    StopAnswered {
        request: u64,
    },
    /// The model called `go_to_sleep` for `request` and was told the line
    /// to say (#3748, [`crate::sleep_asked`]): the coordinator asks the
    /// sleep once that turn has played, and never during onboarding.
    SleepAsked {
        request: u64,
    },
    /// A made skill was run now for `request`, as its owner asked by voice
    /// (`crate::made_run`, a call's answer `"ran": true`): the coordinator
    /// keeps it ([`crate::made_run::ran_now`]), as its say service reads it
    /// there, never in this process (El's P1 on #7363). Sent once a call;
    /// owed even for a retired request, as the run was made.
    MadeRunNow {
        request: u64,
        skill: String,
    },
    /// The model called a linked service's function
    /// ([`crate::services::NAMES`]: `service_read` and the rest) for
    /// `request` on the second route, so its own "Let me look." in that
    /// turn was it looking something up, never asking for the eyes
    /// (lamp-9adf, 4 Nov 21:45: "what's on my calendar tomorrow?" opened
    /// "Let me look.", called `service_read`, and once the calendar was
    /// read the lamp took a picture and described the room unasked). The
    /// coordinator drops that turn's look asked by words, and takes none
    /// from its later words; a tool's look stands. Sent once a request,
    /// before its calls run; no input or speech is granted by it.
    ServiceCalled {
        request: u64,
    },
    /// A line begun while onboarding's `how_you_sound` waits for a call
    /// (`ProviderInput::StepCall`) whose words were the lamp's name alone
    /// (#3923): the coordinator gives the step its start, as a call heard by
    /// speech to text. Sent before the transcript.
    StepCallHeard {
        request: u64,
    },
    /// An onboarding fixed line's own words were said for `request`, its
    /// chat having failed or not begun in time (#4263): its
    /// `GenerationComplete` is no answer of the model's, so it ends no
    /// refusal (the Reviewer-lead's P2 on #4279). Sent before it; nothing is
    /// asked or answered.
    OwnWordsSaid {
        request: u64,
    },
    /// The second route said its down line ([`crate::second_provider::DOWN_LINE`]
    /// or the shorter one) for `request`, a spoken turn whose chat refused it
    /// before any word (#4332): the person was told it broke, so its failure
    /// says no `turn_lost` over it. Sent after the line's audio, before its
    /// `TurnFailed`; nothing is asked or answered.
    DownLineSaid {
        request: u64,
    },
    /// A phrase of `request`'s answer is marked, told under `of`
    /// (`voice/phrase`). The route reads the marks and the coordinator, a
    /// process of its own, times them at the speaker
    /// ([`crate::phrases::Phrases::observe`]). Sent before the piece of words
    /// the phrase begins in; never what the mark stands for.
    Marked {
        request: u64,
        of: String,
        mark: pai_msgs::WordMark,
    },
    /// `request` is answered from here on, and `of` is the line, by the id
    /// the mind has it under (`voice/now`).
    Answering {
        request: u64,
        of: String,
    },
    /// `request`'s words are one of the voice's own lines, no model asked
    /// (`voice/line`'s `own`, contract 0.124). For the care line, said after
    /// an answer, it is a line beside the answer's.
    OwnLine {
        request: u64,
        own: pai_msgs::OwnLine,
    },
    /// All the sound of the newest piece of `request`'s answer is sent: a
    /// phrase near its end has its time before the next piece comes. Only
    /// for an answer with a marked phrase.
    PieceOver {
        request: u64,
    },
    /// With the make's one run path (always on, #7371),
    /// the make's waiting line, or its long-wait line, was said whole for
    /// `request`: sent just after that line's `GenerationComplete`, which
    /// follows its last audio. The turn stays open for the make's answer;
    /// the coordinator shows thinking until audio comes again.
    MakeWaiting {
        request: u64,
    },
    /// A moment's turn `request` (`say::moment_turn`, #10683) ended with the
    /// model's `stay_quiet` call and none of its words out: its say is
    /// answered `unsaid` (`say::STAYED_QUIET`). Sent just before the turn's
    /// end, by the second route only.
    StayedQuiet {
        request: u64,
    },
    /// With the make's one run path (always on, #7418):
    /// how many voice makes run now in the worker, `count`, sent as it
    /// changes. A make counts from its work's start until the work
    /// returns, not until its line is said, and never once it was let run
    /// on (`crate::long_make::let_go`: its person was told they'd hear when
    /// it's ready). Tied to no request, so it outlives a turn its make's
    /// wait was cut from: the coordinator shows thinking with no turn for
    /// at most `within_ms` ([`crate::make_skill_agent::MAKE_WITHIN`] at
    /// most) while it is over 0. Nothing is asked or granted by it. Never
    /// sent with the switch off.
    MakesUnderWay {
        count: u32,
        within_ms: u64,
    },
    /// A whole-news activation/check attempt has settled. This is only a
    /// teardown acknowledgement, not a success or step-completion receipt.
    LongMakeFinished {
        request: u64,
        key: String,
    },
    /// The second route's times for `request` (19 Oct: an A/B is scored on
    /// each request's first answer audio, never a wait cue), sent once,
    /// before its `TurnComplete` or `TurnFailed`, for every request: in
    /// milliseconds from the line's end as the route got it (a spoken
    /// request's End) or from a written request's start. Each is absent
    /// when the request never came to it. The Live route sends none.
    Stages {
        request: u64,
        /// Speech to text's words came.
        words_ms: Option<u64>,
        /// A wait cue began, before any of the answer.
        cue_ms: Option<u64>,
        /// The chat's first event (text or a call) of the first round.
        chat_ms: Option<u64>,
        /// The answer's first audio was sent.
        audio_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider_clocks: Option<ProviderStageClocks>,
    },
    /// The second route only ([`crate::unfinished_words`]), while
    /// `request`'s line is still heard: its words so far now end on an
    /// unfinished word of this class, or no longer do (`None`)
    /// ([`crate::unfinished_words`]). Sent only when that changes; the
    /// words themselves never go. The coordinator's detector holds a due
    /// end while they do.
    WordsEnd {
        request: u64,
        unfinished: Option<crate::unfinished_words::Trailing>,
    },
    /// The second route only: `request` is a sound still heard, with no words
    /// so far, and the answer to the line before it can be said. The
    /// coordinator ends the sound, and gives no newer one the turn until that
    /// answer begins. Not `ready`: the sound had words after all, so it is a
    /// line of its own, and the turn is free again.
    AnswerReady {
        request: u64,
        ready: bool,
        /// When the newest of its sound that speech to text has listened to
        /// was read from the microphone. It says so again as it listens on.
        listened_us: u64,
    },
    TurnFailed {
        request: u64,
        stage: FailedStage,
        reason: Fault,
    },
    /// A local policy refusal, not completion or a provider failure. The due
    /// occurrence stays pending and ordinary input remains available.
    ReminderDeferred {
        request: u64,
        session: u64,
        reason: ReminderDeferral,
    },
    /// Input up to `request` was abandoned, not continued, while the
    /// transport still kept some of it or had written some of it without an
    /// End. Only under `Continuation::KeptStart`. `dropped_samples` were
    /// kept and never sent. `sent_samples` had already been handed to the
    /// connection: they are not discarded and cannot be recalled, and the
    /// next request is heard after them.
    InputDiscarded {
        request: u64,
        dropped_samples: u64,
        sent_samples: u64,
    },
    OwnershipAssumed {
        request: Option<u64>,
        superseded: Option<u64>,
    },
    /// The upstream output stream has ended, after its retained PCM and turn
    /// outcomes. This is not process EOF: a later local Start refusal can
    /// still produce TurnFailed(NotDelivered), until explicit Stop.
    Ended {
        reason: LinkFailure,
        fault: Fault,
        attempts: u32,
    },
}
/// What a voice route is asked to say for a due item's `text`, or why it
/// cannot be said.
pub(crate) fn reminder_note(
    text: &str,
    also: &[String],
    late: bool,
    late_by_ms: Option<u64>,
    again: bool,
) -> std::result::Result<String, ReminderDeferral> {
    reminder_policy::checked_note(text, also, late, late_by_ms, again)
}
/// Whether a due item is said on time, alone and not again
/// (`PAI_REMINDER_SAID_FIXED`, #9784).
pub(crate) fn reminder_plain(
    also: &[String],
    late: bool,
    late_by_ms: Option<u64>,
    again: bool,
) -> bool {
    reminder_policy::plain(also, late, late_by_ms, again)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderDeferral {
    Disabled,
    Invalid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailedStage {
    /// Admitted while no connection existed; nothing of it reached the provider.
    NotDelivered,
    InputOpen,
    AwaitingResponse,
    /// Part of an answer was delivered before the connection was lost.
    Responding,
}
/// Fixed failure categories. No server text, URL or credential is carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "category", rename_all = "snake_case", deny_unknown_fields)]
pub enum Fault {
    ConnectTimeout,
    SetupTimeout,
    ReadTimeout,
    /// Which write did not finish in time, the message's size in KiB and
    /// its bound (lampOS#705). Absent in records from before.
    WriteTimeout {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        write: Option<pai_gemini::Write>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kib: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deadline_ms: Option<u32>,
    },
    BarrierTimeout,
    ResponseTimeout,
    StalledResponse,
    CompletionTimeout,
    Authentication,
    RateLimited,
    QuotaExceeded,
    ServerUnavailable,
    ServerRejected,
    ServerGoAway,
    Transport,
    PeerClosed {
        code: Option<u16>,
    },
    /// The provider sent something this client does not accept.
    Protocol,
    /// A fault inside this process, including a closed or overloaded queue.
    Local,
}
/// What the model is told beside a request that was only the lamp's name,
/// with nothing more said in the call's wait (`--call-wait-ms`, #782). A
/// person who hears their name and nothing more says "Yes?" and waits.
pub(crate) const CALLED_NOTE: &str = "The person said your name, Lamp, and nothing more: they are calling you. Answer as someone who hears their name does, with one short word such as \"Yes?\", and wait for them to go on.";
pub(crate) fn called_note() -> &'static str {
    crate::call_name::robot().map_or(CALLED_NOTE, |robot| robot.called_note.as_str())
}
/// What the model is told beside the first request after a hand or the
/// lamp's head stopped its speech (#829, the first builder at 16:33: after
/// each tap that stopped a story, the story began again). In the form of the lamp's other notes, which
/// its character says nobody said aloud: never answered, never mentioned
/// (the first builder on #1148: "Okay, I'll stop" said aloud is no better).
pub(crate) const STOPPED_NOTE: &str = "(For you to know, not to answer: the person stopped you just now, with a touch or the stop button, while you were speaking. What you were saying is over: do not go back to it or start it again unless they ask for it, and say nothing about the stop.)";
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn audio_spoken_provenance_defaults_false_and_roundtrips_true() {
        let mut value = serde_json::json!({
            "kind": "audio", "request": 1, "sequence": 1,
            "provider_event_at_us": 1, "source_frames": 1,
            "source_offset": 0, "samples": [7]
        });
        let legacy: ProviderOutput = serde_json::from_value(value.clone()).unwrap();
        assert!(matches!(
            legacy,
            ProviderOutput::Audio { spoken: false, .. }
        ));
        assert!(
            serde_json::to_value(&legacy)
                .unwrap()
                .get("spoken")
                .is_none()
        );
        value["spoken"] = serde_json::json!(true);
        let speech: ProviderOutput = serde_json::from_value(value).unwrap();
        assert!(matches!(speech, ProviderOutput::Audio { spoken: true, .. }));
        assert_eq!(serde_json::to_value(&speech).unwrap()["spoken"], true);
    }

    #[test]
    fn start_wire_requires_an_explicit_selected_session() {
        let command = serde_json::json!({
            "kind":"start", "request":1, "session":7, "privacy_generation":2
        });
        assert!(matches!(
            serde_json::from_value::<ProviderInput>(command.clone()).unwrap(),
            ProviderInput::Start {
                request: 1,
                session: 7,
                privacy_generation: 2,
                continues: false,
                continues_cut_off: false,
                over_the_lamp: false,
                after_stop: false,
                follows_on: false,
                over_the_lamps_voice: false,
                heard_of_cut: None,
                soft_lead_us: 0,
            }
        ));
        for field in ["request", "session", "privacy_generation"] {
            let mut missing = command.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(serde_json::from_value::<ProviderInput>(missing).is_err());
        }
        let mut unknown = command;
        unknown["current_session"] = serde_json::json!(8);
        assert!(serde_json::from_value::<ProviderInput>(unknown).is_err());
    }

    #[test]
    fn a_start_that_continues_says_so_and_one_that_does_not_is_as_it_was() {
        let start = |continues| ProviderInput::Start {
            request: 4,
            session: 7,
            privacy_generation: 2,
            continues,
            continues_cut_off: false,
            over_the_lamp: false,
            after_stop: false,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        };
        // Without `PAI_CUT_KEEPS_NAME` the coordinator never sets it, and
        // the line on the worker's socket is the one it always was.
        assert_eq!(
            serde_json::to_string(&start(false)).unwrap(),
            r#"{"kind":"start","request":4,"session":7,"privacy_generation":2}"#
        );
        let said = serde_json::to_value(start(true)).unwrap();
        assert_eq!(said["continues"], serde_json::json!(true));
        assert!(matches!(
            serde_json::from_value::<ProviderInput>(said).unwrap(),
            ProviderInput::Start {
                continues: true,
                ..
            }
        ));
    }

    /// `--said-as-heard`: a Start that cut a reply says how much of it
    /// was played, and one that cut nothing is written as it always was.
    #[test]
    fn a_start_says_how_much_of_the_reply_it_cut_was_played_only_when_told() {
        let start = |heard_of_cut| ProviderInput::Start {
            request: 5,
            session: 7,
            privacy_generation: 2,
            continues: false,
            continues_cut_off: false,
            over_the_lamp: true,
            after_stop: false,
            follows_on: false,
            over_the_lamps_voice: true,
            heard_of_cut,
            soft_lead_us: 0,
        };
        let plain = serde_json::to_string(&start(None)).unwrap();
        assert!(!plain.contains("heard_of_cut"), "{plain}");
        let cut = crate::said_as_heard::HeardOfCut {
            request: 4,
            samples: 36_000,
        };
        let said = serde_json::to_value(start(Some(cut))).unwrap();
        assert_eq!(
            said["heard_of_cut"],
            serde_json::json!({"request": 4, "samples": 36_000})
        );
        assert!(matches!(
            serde_json::from_value::<ProviderInput>(said.clone()).unwrap(),
            ProviderInput::Start {
                heard_of_cut: Some(read),
                ..
            } if read == cut
        ));
        let mut odd = said;
        odd["heard_of_cut"]["played"] = serde_json::json!(1);
        assert!(serde_json::from_value::<ProviderInput>(odd).is_err());
    }

    /// A request that goes on from one ended early says so on the wire;
    /// every other Start is written exactly as it was before the flag, and
    /// a Start written without it reads as not going on from anything.
    #[test]
    fn a_start_is_written_as_before_unless_it_goes_on_from_one_cut_off() {
        let plain = ProviderInput::Start {
            request: 1,
            session: 7,
            privacy_generation: 2,
            continues: false,
            continues_cut_off: false,
            over_the_lamp: false,
            after_stop: false,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        };
        assert_eq!(
            serde_json::to_string(&plain).unwrap(),
            r#"{"kind":"start","request":1,"session":7,"privacy_generation":2}"#
        );
        let cut_off = ProviderInput::Start {
            request: 2,
            session: 7,
            privacy_generation: 2,
            continues: false,
            continues_cut_off: true,
            over_the_lamp: false,
            after_stop: false,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        };
        let written = serde_json::to_value(&cut_off).unwrap();
        assert_eq!(written["continues_cut_off"], true);
        assert!(matches!(
            serde_json::from_value::<ProviderInput>(written).unwrap(),
            ProviderInput::Start {
                continues_cut_off: true,
                ..
            }
        ));
        let stopped = ProviderInput::Start {
            request: 3,
            session: 7,
            privacy_generation: 2,
            continues: false,
            continues_cut_off: false,
            over_the_lamp: false,
            after_stop: true,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        };
        assert_eq!(serde_json::to_value(&stopped).unwrap()["after_stop"], true);
        let old =
            serde_json::json!({"kind":"start","request":1,"session":7,"privacy_generation":2});
        assert!(matches!(
            serde_json::from_value::<ProviderInput>(old).unwrap(),
            ProviderInput::Start {
                continues_cut_off: false,
                ..
            }
        ));
    }

    /// One test at a time drives the worker's state that is one for the
    /// whole process: the conversation (`crate::thread::THREAD`) and the
    /// room (`crate::room_told::room()`), which every worker reads and
    /// writes. Held by each rig for its life and by `OwnRoom`, and taken
    /// again freely by the test's thread while it holds it (#1422: a test
    /// that read the lamp's question from the thread failed 1 in 3 parallel
    /// runs, when another test's rig wrote its own lines between).
    pub(crate) struct OneThread {
        /// The lock itself, on the first hold of a thread's test.
        _lock: Option<std::sync::MutexGuard<'static, ()>>,
    }

    static ONE_THREAD: std::sync::Mutex<()> = std::sync::Mutex::new(());

    thread_local! {
        /// How many of this thread's tests' holds are open.
        static HELD: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    /// The lock, or another hold on it if this thread has it already.
    pub(crate) fn one_thread() -> OneThread {
        let held = HELD.with(|held| held.replace(held.get() + 1));
        OneThread {
            _lock: (held == 0).then(|| {
                ONE_THREAD
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
            }),
        }
    }

    impl Drop for OneThread {
        fn drop(&mut self) {
            HELD.with(|held| held.set(held.get().saturating_sub(1)));
        }
    }

    /// `--staff-note` is read after the tasks part's flag, and sets the
    /// tasks part's switch too, so `start_agent_task` says what the note
    /// asks; out of its place it is refused; without it, both are off.
    #[test]
    fn the_staff_note_is_read_after_the_tasks_flag_and_reaches_the_tasks_part() {
        let dir = std::path::Path::new("/run/test");
        let flags =
            |list: &[&str]| -> Vec<String> { list.iter().map(|flag| (*flag).to_owned()).collect() };
        let (files, _) = parse_flags(
            dir,
            &flags(&[
                crate::agent_tasks::FLAG,
                "/run/tasks",
                crate::staff_note::FLAG,
            ]),
        )
        .unwrap();
        assert!(files.staff_note);
        assert!(files.tools.tasks.as_ref().unwrap().staff_note);
        let (files, _) =
            parse_flags(dir, &flags(&[crate::agent_tasks::FLAG, "/run/tasks"])).unwrap();
        assert!(!files.staff_note && !files.tools.tasks.as_ref().unwrap().staff_note);
        assert!(
            parse_flags(
                dir,
                &flags(&[
                    crate::staff_note::FLAG,
                    crate::agent_tasks::FLAG,
                    "/run/tasks"
                ])
            )
            .is_err()
        );
    }

    /// A `Started` names its source session, and one without it is refused:
    /// it cannot borrow the current connection's.
    #[test]
    fn a_started_requires_its_source_session() {
        let started = json!({
            "kind":"started", "request":23, "session":7, "waiting_for_barrier":true
        });
        assert!(matches!(
            serde_json::from_value::<ProviderOutput>(started).unwrap(),
            ProviderOutput::Started {
                request: 23,
                session: 7,
                waiting_for_barrier: true
            }
        ));
        assert!(
            serde_json::from_value::<ProviderOutput>(json!({
                "kind":"started", "request":23, "waiting_for_barrier":true
            }))
            .is_err()
        );
    }

    #[test]
    fn the_holding_flag_is_opt_in_and_parsed_after_the_spoken_stop_flag() {
        let dir = Path::new("/run/test");
        assert!(!parse_flags(dir, &[]).unwrap().0.holding_answer);
        let flag = crate::holding_answer::FLAG.to_owned();
        assert!(
            parse_flags(dir, std::slice::from_ref(&flag))
                .unwrap()
                .0
                .holding_answer
        );
        let combined = vec![crate::spoken_stop::FLAG.to_owned(), flag.clone()];
        let files = parse_flags(dir, &combined).unwrap().0;
        assert!(files.spoken_stop_ends && files.holding_answer);
        assert!(parse_flags(dir, &[flag.clone(), flag]).is_err());
        assert!(parse_flags(dir, &["--holding-answer=on".into()]).is_err());
    }

    /// The worker reads `--sounds-checked` where the coordinator puts it, after
    /// the first-output file and before the camera; and the second voice's
    /// worker, which takes the same flags, takes it too, rather than refusing
    /// it as unknown and leaving the lamp without its second voice, and checks
    /// sounds with it (`second_provider`'s own test holds the answer).
    #[test]
    fn both_workers_take_the_flag_that_checks_sounds() {
        let dir = std::path::Path::new("/run/pai-voice");
        let flags = |list: &[&str]| {
            list.iter()
                .map(|flag| (*flag).to_owned())
                .collect::<Vec<_>>()
        };
        let checked = flags(&[
            "--attention",
            crate::first_output::FLAG,
            "/run/pai-voice/first-output",
            crate::not_speech::CHECKED_FLAG,
        ]);
        let (files, visual) = parse_flags(dir, &checked).unwrap();
        assert!(files.attention && files.sounds_checked && visual.is_none());
        let (files, _) = parse_flags(dir, &flags(&["--attention"])).unwrap();
        assert!(!files.sounds_checked);
        let (files, _) = crate::second_provider::worker::parse_flags(dir, &checked).unwrap();
        assert!(crate::second_provider::worker::checks_sounds(&files));
        // Only with the attention rule on.
        let (files, _) = crate::second_provider::worker::parse_flags(
            dir,
            &flags(&[crate::not_speech::CHECKED_FLAG]),
        )
        .unwrap();
        assert!(files.sounds_checked && !crate::second_provider::worker::checks_sounds(&files));
    }

    /// Both workers take `--spoken-to` where the coordinator puts it, right
    /// after `--name-in-passing-ignored`: the second voice's worker, which
    /// takes the same flags, would otherwise refuse it and leave the lamp
    /// without its second voice. That route has no attention rule, and does
    /// not apply it.
    #[test]
    fn both_workers_take_the_spoken_to_flag_in_its_place() {
        let dir = std::path::Path::new("/run/pai-voice");
        let flags = [
            crate::attention::FLAG,
            crate::attention::BUSY_FLAG,
            crate::attention::NEAR_FLAG,
            crate::attention::PASSING_FLAG,
            crate::attention::SPOKEN_TO_FLAG,
            crate::first_output::FLAG,
            "/run/pai-voice/first-output",
        ]
        .map(str::to_owned);
        let (files, visual) = parse_flags(dir, &flags).unwrap();
        assert!(files.attention && files.name_in_passing_ignored && files.spoken_to);
        assert!(visual.is_none());
        let (files, _) = crate::second_provider::worker::parse_flags(dir, &flags).unwrap();
        assert!(files.spoken_to);
        let (files, _) = parse_flags(dir, &flags[..3]).unwrap();
        assert!(!files.spoken_to);
        assert!(!files.spoken_to_by_day);
        // `PAI_SPOKEN_TO=day-and-night`: the day's own bars right after it.
        let by_day = [
            crate::attention::FLAG,
            crate::attention::SPOKEN_TO_FLAG,
            crate::attention::BY_DAY_FLAG,
            crate::first_output::FLAG,
            "/run/pai-voice/first-output",
        ]
        .map(str::to_owned);
        let (files, _) = parse_flags(dir, &by_day).unwrap();
        assert!(files.spoken_to && files.spoken_to_by_day);
        let (files, _) = crate::second_provider::worker::parse_flags(dir, &by_day).unwrap();
        assert!(files.spoken_to && files.spoken_to_by_day);
    }

    #[test]
    fn ordinary_written_wire_bytes_stay_exact_and_reminder_is_a_separate_variant() {
        let old = r#"{"kind":"written","request":7,"session":4,"privacy_generation":2,"text":"note","look":false}"#;
        let input: ProviderInput = serde_json::from_str(old).unwrap();
        assert_eq!(serde_json::to_string(&input).unwrap(), old);
        let old_end = r#"{"kind":"end","request":7,"privacy_generation":2}"#;
        let input: ProviderInput = serde_json::from_str(old_end).unwrap();
        assert!(matches!(input, ProviderInput::End { sound: false, .. }));
        assert_eq!(serde_json::to_string(&input).unwrap(), old_end);
        let sound_end = r#"{"kind":"end","request":7,"privacy_generation":2,"sound":true}"#;
        let input: ProviderInput = serde_json::from_str(sound_end).unwrap();
        assert!(matches!(input, ProviderInput::End { sound: true, .. }));
        assert_eq!(serde_json::to_string(&input).unwrap(), sound_end);
        let new = r#"{"kind":"reminder","request":7,"session":4,"privacy_generation":2,"text":"Tea","late":true,"late_by_ms":1200}"#;
        let input: ProviderInput = serde_json::from_str(new).unwrap();
        assert_eq!(serde_json::to_string(&input).unwrap(), new);
        let mut value: serde_json::Value = serde_json::from_str(new).unwrap();
        value["look"] = json!(true);
        assert!(serde_json::from_value::<ProviderInput>(value).is_err());
        for missing in ["request", "session", "privacy_generation", "text", "late"] {
            let mut value: serde_json::Value = serde_json::from_str(new).unwrap();
            value.as_object_mut().unwrap().remove(missing);
            assert!(
                serde_json::from_value::<ProviderInput>(value).is_err(),
                "{missing}"
            );
        }
    }
}
