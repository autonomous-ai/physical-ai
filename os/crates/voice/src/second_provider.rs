//! The second voice route: speech-to-text, an OpenAI-compatible chat model
//! and text-to-speech in place of one Live session, configured by
//! [`crate::second_config`].
//!
//! [`Engine`] speaks the provider protocol ([`ProviderInput`] in,
//! [`ProviderOutput`] out) over three services behind [`Services`]; the
//! worker loop in [`worker::run`] carries it over the ordinary provider IPC,
//! as [`crate::fixture_provider`] does; [`worker::serve`] is the process
//! `pai-voice worker second` (role `second`).
//!
//! A spoken turn: `Started` at once and speech-to-text opened while the
//! person is still talking; at the end, their words (`Transcript` with no
//! request), then the chat answer cut into sentences, each said as a
//! `Transcript` for the request and its audio. Speech of a sentence starts
//! while the chat is still writing the next one; audio keeps sentence order.
//! A written turn is the same from the chat on.
//!
//! With `--sounds-checked` (`PAI_SHORT_SOUNDS=quiet-room-checked`, #800),
//! a spoken turn whose end came marked as a short sound let through is
//! answered only when what was heard is, whole, a short word said to the
//! lamp ([`crate::not_speech::short_word`]), or it has a word in it and
//! the lamp's own last line was a question in a conversation going on
//! ([`Asked`], 17 October); otherwise it ends quietly after its words, as
//! the Live route holds it. This route has no ears and no eyes, so the
//! heard words and the thread are all that can show it was said to the
//! lamp: a sound said close or facing the lamp but not heard as a short
//! word is held here where the Live route would answer it.
//!
//! With a [`Heed`] (`--attention`, `worker::Heeding`), a spoken turn's words
//! are judged by the Live route's rule for whom it answers before the chat
//! is asked; words it holds end the turn unanswered (#1014).
//!
//! Failures are `TurnFailed` with the stage the coordinator accepts
//! (`coordinator/cloud.rs`): `InputOpen` while the request's input is still
//! coming (speech-to-text could not be opened or fed); `AwaitingResponse`
//! after its end and before any answer audio (final transcript, chat or
//! speech failed); `Responding` once some answer audio was sent.
//! `NotDelivered` is never used: `Started` always comes first. `Interrupted`
//! and `Ended` are never sent.
use crate::provider_flow::PACKET_SAMPLES;
use crate::provider_worker::{FailedStage, Fault, ProviderInput, ProviderOutput};
use futures_util::{StreamExt, future::BoxFuture};
use net::{ChatEvent, Message};
use pai_ipc::monotonic_us;
use serde_json::Value;
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc,
    task::{JoinHandle, JoinSet},
};

mod agent_line;
mod agent_reply;
mod ahead;

/// The second route's guard showed a request's own ask for everything
/// (#3608): its words now, the same person's ask just before, or their yes
/// to one held. Only this module makes one, so only this route can mark a
/// request as asking for everything, the mark a forget of everything needs
/// before it takes the face too
/// ([`crate::memory_scope::ScopeLease::mark_everything_asked`], #3564).
// Nothing calls this yet.
#[allow(dead_code)]
pub(crate) struct EverythingShown(());

/// [`EverythingShown`] for a test of the face step itself.
#[cfg(test)]
pub(crate) fn everything_shown_for_test() -> EverythingShown {
    EverythingShown(())
}

/// A carried line's held keep released by its person's own seen yes
/// ([`take_held_forget`]). Only this module makes one, so only the second
/// route's held run marks a request's `remember` as that yes
/// ([`crate::memory_scope::ScopeLease::release_held_keep`]).
// Nothing calls this yet.
#[allow(dead_code)]
pub(crate) struct HeldKeepYes(());

/// This request's own new keep, taken back on its own next round's doubt
/// (`PAI_MEMORY_DOUBT_UNDOES`, C37, [`undo_doubted_keep`]). Only this
/// module makes one, so only that undo marks the one forget by id that may
/// run on a line its person's by their face alone in view
/// ([`crate::memory_scope::ScopeLease::mark_own_keep_undone`]).
// Nothing calls this yet.
#[allow(dead_code)]
pub(crate) struct OwnKeepUndone(());

/// [`OwnKeepUndone`] for a test of the scope's mark itself.
#[cfg(test)]
pub(crate) fn own_keep_undone_for_test() -> OwnKeepUndone {
    OwnKeepUndone(())
}

mod in_language;
mod kept_round;
pub mod link;
pub mod name_rule;
pub mod name_ruler;
pub mod name_words;
pub mod net;
mod own_echo;
pub mod probe;
pub mod same_caller;
mod services;
pub(crate) mod sounds;
mod stage_clocks;
mod talks;
mod usage_limit;
pub mod wordless_call;
pub mod worker;

pub use agent_line::{AgentLine, ReadAgain};
#[cfg(test)]
pub(crate) use net::{ChatEvent as TalkEvent, Error as TalkError};
pub use services::{Listener, Net, Services};
#[cfg(test)]
pub(crate) use talks::Talks;
pub(crate) use talks::{Hand, Handed};

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{failed_by_the_mind, whole_turn_engine};

/// A turn's first chat round that has not begun (no word, no call) this
/// long after it was asked, which is as soon as speech to text gave the
/// words, is given up and the turn ends unanswered: an answer said 12 s
/// after the question is worse than none (lamp-4ace on 2026-10-16: first
/// events 1.6 to 20.5 s). A round after a tool ran is not bounded: what was
/// done has to be said, or the person asks again and it is done twice
/// (Second on #1049).
pub const BEGIN_WITHIN: Duration = Duration::from_secs(3);
/// Where the voice reads the region the backend places the lamp in (#6414):
/// the file pai-cloud keeps in its state folder from the ping's reply,
/// `CN` or empty. Unset: [`REGION_FILE`].
pub const REGION_FILE_ENVIRONMENT: &str = "PAI_REGION_FILE";
pub const REGION_FILE: &str = "/var/lib/pai-cloud/region";

/// The region file's text, from [`REGION_FILE_ENVIRONMENT`] or
/// [`REGION_FILE`].
pub fn region_from_file() -> Option<String> {
    let path = pai_env::var_os(REGION_FILE_ENVIRONMENT)
        .unwrap_or_else(|| std::ffi::OsString::from(REGION_FILE));
    // As one regular file in the cloud's folder, of at most 256 bytes (`others_file`).
    crate::others_file::read_text(std::path::Path::new(&path), 256)
        .ok()
        .flatten()
}

/// The most of the last line's sound kept for the next: its last 1.5 s at
/// 16 kHz, enough for "Lamp," and a pause. Carried whole, 2 to 4 s of it
/// held each line's words back 1 to 2.5 s while Deepgram worked through it
/// (the first builder on lamp-4ace on 19 Oct at 18:56).
pub const KEPT_SAMPLES: usize = 16_000 * 3 / 2;
/// With `PAI_CARRY_UNANSWERED_SOUND=on`: the most of a line's sound kept for
/// the next, 6 s at 16 kHz (#7939). A line is carried only when its words
/// did not come back (the `carries` rule in [`Engine`]'s start), so a line
/// that was heard keeps and carries nothing more than before. On lamp-9adf,
/// "Lamp, make a skill called tech news: tell me one short tech headline"
/// was cut in three pieces none of which came back with words; each went on
/// with only the last 1.5 s, and "Lamp, make a skill" was lost, so no make
/// was asked.
pub const KEPT_SAMPLES_LONG: usize = 16_000 * 6;

/// The most of a line's sound kept for the next: [`KEPT_SAMPLES`], or with
/// a test override, [`KEPT_SAMPLES_LONG`].
fn kept_most() -> usize {
    #[cfg(test)]
    if let Some(long) = tests::LONG_FOR_TEST.with(std::cell::Cell::get) {
        return most_kept(long);
    }
    KEPT_SAMPLES
}

/// [`kept_most`] for `long` (the switch).
#[cfg(test)]
fn most_kept(long: bool) -> usize {
    if long {
        KEPT_SAMPLES_LONG
    } else {
        KEPT_SAMPLES
    }
}

/// `new` after `kept`, the oldest dropped past `most`.
fn keep_sound(kept: &mut VecDeque<i16>, new: &[i16], most: usize) {
    kept.extend(new.iter().copied());
    let over = kept.len().saturating_sub(most);
    kept.drain(..over);
}

/// A line beginning this soon after the last one ended, that one not
/// answered, goes on from it: its sound goes first ([`KeptSound`]).
pub const CARRY_AFTER_END: Duration = Duration::from_millis(1_500);

/// The last line's sound is let go this long after it ended, whatever comes.
pub const KEEP_AFTER_END: Duration = Duration::from_secs(2);

/// Functions one chat request of this route may be told of. Live's bound of
/// [`pai_gemini::MAX_TOOLS`] (32) is Gemini Live's; the chat models this
/// route asks take far more (DeepSeek's API up to 128). On lamp-4ace on
/// 22 Oct the lamp's own 17 actions, its skills' and the voice's own came to
/// 37, and Live's bound left out the time, the search and the light scenes
/// from 00:35 on, and the web search too after the look became one of the
/// core at 15:42: "what's the weather in Hanoi" was answered from the
/// lamp's own place, with no search (the owner at the lamp, 16:0x).
/// It was 48 until 17 Nov: by then a product lamp's spoken turn had 52
/// (the voice's own 30 with pai-services' 3, the actions part's 17,
/// `use_skill`, and the search, its fetch, the weather and the look), so
/// every turn left out the fetch, the time elsewhere, `reports_state` and
/// the weather (lamp-9adf's bound line on #7448, #7433). 64 keeps them with
/// room for what is switched on next, within DeepSeek's 128.
pub const MAX_TOOLS: usize = 64;
/// The most bytes of a function's description this route is held to, its
/// own and not Gemini Live's 1,024 ([`pai_gemini::MOST_DESCRIPTION_BYTES`]):
/// DeepSeek through the relay is told the descriptions as they are
/// (`net::chat`), and CI holds every description this route declares to
/// this (the first builder's ruling on #8756). One probe through the relay
/// (lamp-52e6, build 16345, 26 Nov 20:35, 56 tools a request, thinking off)
/// had every size taken, 1,024 to 16,384 bytes, its first byte at 177 to
/// 224 ms with no growth with size; 16,384 is the largest measured.
pub const MOST_DESCRIPTION_BYTES: usize = 16_384;

/// With Gemini's speech, the answer's first piece goes once this many words
/// have come, if no sentence or clause ended sooner
/// ([`Engine::cutting_first_words`]; the first builder on #1712: "cut at the
/// first clause, a comma or about 6 words").
pub const FIRST_WORDS: usize = 6;
/// With the configured voice (ElevenLabs on the lamps), the first piece
/// goes once this many words have come (#1712, the first builder at 18:26:
/// a 9-word first clause waited 2.8 s before it went to the voice).
pub const CONFIGURED_FIRST_WORDS: usize = 4;
/// How many words the answer's first piece waits for.
pub fn first_words_for(gemini_speech: bool) -> usize {
    if gemini_speech {
        FIRST_WORDS
    } else {
        CONFIGURED_FIRST_WORDS
    }
}
/// What the lamp says when a turn's first
/// round has not begun within its bound, rather than nothing (the first
/// builder, 2026-10-17 02:48: the relay's chat stopped answering at 02:29
/// and the backup voice went silent). Said as a slow moment, never a fault:
/// "I can't think right now" read as broken to the tester on a 7071 lamp
/// (#3755, 27 Oct 13:53).
pub const DOWN_LINE: &str = "Sorry, my thoughts are slow just now. Ask me again in a moment.";
/// What it says when the mind's model is at its usage limit (#7346): no
/// promise of a moment, and with when it comes back if the service said
/// (`agent_reply::say_the_limit`).
pub const DOWN_LINE_LIMIT: &str = "I've hit my usage limit.";

/// The kept line is at most 8 s of speech, so the longest is never cut
/// before "ask me again": the Japanese down line is about 6 s (5.97 s in the
/// macOS voice, Reviewer-three's P2 on #4723), and the English reached the
/// old 4 s bound on lamp-c0a4 on 30 Oct (`the down line is 4000 ms`), cut.
/// Three kept lines are at most about 1.2 MB.
const DOWN_LINE_MOST_SAMPLES: usize = 8 * 24_000;

/// Microphone packets (10 ms each) held while speech-to-text connects:
/// 30 s, more than its 10 s connect bound and as much as the coordinator
/// replays at once when a line moves to this route (`coordinator/second.rs`).
const AUDIO_QUEUE: usize = 3_000;
/// Output events waiting for the worker loop; the rest wait in their task.
const OUTPUT_QUEUE: usize = 4;
/// Sentences queued ahead of the one being said.
const SENTENCES_AHEAD: usize = 2;
/// Packets of one sentence held while an earlier one is said: a whole
/// reply's worth, so a waiting download is never left unread for long.
const SENTENCE_PACKETS: usize = crate::provider_flow::MAX_REPLY_SAMPLES / PACKET_SAMPLES;

/// Runs one tool call: `(request, heard, name, arguments)` to the result the
/// model reads. `heard` is false for a request the lamp wrote itself (a
/// `Written` turn): nothing anyone said can confirm work in it, as on the
/// Live route (`tools::run_call_routed`).
pub type ToolRunner =
    Arc<dyn Fn(u64, bool, String, Value) -> BoxFuture<'static, Value> + Send + Sync>;

#[derive(Clone, Copy)]
struct SpokenTurn {
    request: u64,
    session: u64,
    privacy_generation: u64,
}

/// The system message for a turn, built when the turn's chat begins.
pub type System = Arc<dyn Fn() -> Told + Send + Sync>;

/// What a turn's chat is told: the system message, and the exchanges just
/// before it as messages (user, then assistant), oldest first. Both come
/// from the thread, so they are the person's at the lamp only and nothing
/// that was forgotten (`crate::thread::Thread::forget`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Told {
    pub text: String,
    /// What changes from one turn to the next (the memory note, the time,
    /// the room's facts and the thread), told as a system message after
    /// the exchanges, so `text` keeps only what stays. `None`: all in `text`.
    pub after: Option<String>,
    pub history: Vec<Message>,
}
impl From<String> for Told {
    /// With no exchanges before it.
    fn from(text: String) -> Self {
        Self {
            text,
            after: None,
            history: Vec::new(),
        }
    }
}
impl Told {
    /// The chat's messages before a turn's notes and words: the system
    /// message, the exchanges, then [`Self::after`]. What stays from one
    /// request to the next comes first, as a service's prompt cache holds
    /// only a prefix that is the same as before (#1712, the first builder
    /// at 18:56: DeepSeek's `prompt_cache_hit_tokens`).
    pub fn messages(self) -> Vec<Message> {
        let mut messages = vec![Message::system(self.text)];
        messages.extend(self.history);
        messages.extend(self.after.map(Message::system));
        messages
    }

    /// Without `section` wherever its system text holds it (a dated
    /// follow-up's, reviewer-two's P2 on #3059); the exchanges as they are.
    pub fn without(mut self, section: &str) -> Self {
        if section.is_empty() {
            return self;
        }
        self.text = self.text.replace(section, "");
        self.after = self.after.map(|after| after.replace(section, ""));
        self
    }
}

/// `on` exactly, off unless set (the product owner, 27 Nov 2026: "we just
/// start with a simple 'hey lamp' + 20s renewing. then we'll slowly add one
/// thing at a time and always make sure the quality is good."): whether a
/// line is the lamp's is decided by one rule, and no sensor or other rule
/// holds or lets out a line. A conversation opens only with pai-name's own
/// wake for a line (its "Hey Lamp" heard at the line's start; the words,
/// only for understanding the request, decide nothing), a tap, a computer's
/// turn, or the lamp's own turn; a line begun within
/// [`crate::follows_on::WITHIN_US`] (20 s) of the end of the lamp's last
/// words is the lamp's and is answered, and every answer renews it; any
/// other line is never answered
/// ([`worker::Heeding::taking_simple_calls`]). The model is offered no
/// decline.
pub const SIMPLE_CALL_ENVIRONMENT: &str = "PAI_SIMPLE_CALL";

/// Why a line is held with [`SIMPLE_CALL_ENVIRONMENT`] on: no call and no
/// conversation going on.
pub(crate) const SIMPLE_HELD: &str =
    "not \"Hey Lamp\", and no conversation going on (PAI_SIMPLE_CALL)";

/// Why a line is held with [`SIMPLE_CALL_ENVIRONMENT`] on: nothing was said
/// in it (a sound, a cough, room noise), and no tap.
pub(crate) const SIMPLE_NO_WORDS: &str = "no words heard in it (PAI_SIMPLE_CALL)";

/// Whether [`SIMPLE_CALL_ENVIRONMENT`] is on in this process.
pub fn simple_call_on() -> bool {
    pai_env::var(SIMPLE_CALL_ENVIRONMENT).is_ok_and(|value| value == "on")
}

/// A switch's value as read from the environment, or none when
/// [`SIMPLE_CALL_ENVIRONMENT`] is on: with the one simple rule, each switch
/// passed through here (a sensor, a rule or a note that decides or colours
/// what a line is) is off. `SPOKEN_TO`, `SAID_TO_ME` and `NAME_SECOND_SIGN`
/// never pass through it: the rule sets them aside in code.
pub(crate) fn unless_simple(value: Option<String>) -> Option<String> {
    unless_simple_with(value, simple_call_on())
}

/// [`unless_simple`] with the switch given.
pub(crate) fn unless_simple_with(value: Option<String>, simple: bool) -> Option<String> {
    value.filter(|_| !simple)
}

/// Where the worker reads whether a line that cut the one before it short
/// is asked with that one's words when the same person said both: `on`,
/// and nothing else ([`Engine::joining_cut_words`]). On lamp-4ace on 21 Oct
/// a line's words were let go when the next one cut them short 31 times,
/// most in two-person scenes, where that is right (the first builder on
/// Queue #2602 at 17:22); a person who paused mid-request lost its first
/// half the same way (Eighth's long request).
pub const JOIN_CUT_WORDS_ENVIRONMENT: &str = "PAI_JOIN_CUT_WORDS";

/// Where the worker reads whether the join of cut words reads the voice
/// prints made for the linked services (`PAI_SAME_VOICE_FOR=services`), or,
/// where none are made (the private room, no services), prints of its own:
/// `on`, and nothing else (#8003: on lamp-9adf on 19 Nov one person's 21 s
/// request said in the dark was heard as five lines, and only the last was
/// asked). Only with [`JOIN_CUT_WORDS_ENVIRONMENT`] or
/// [`NAME_CARRIES_ENVIRONMENT`].
pub const JOIN_SAME_VOICE_ENVIRONMENT: &str = "PAI_JOIN_SAME_VOICE";

/// Talks dropped by a refused forget they asked for
/// ([`refused_forget_drops`]), for the journal's count and tests.
#[cfg(not(test))]
pub static REFUSED_FORGET_TALK_DROPS: AtomicU64 = AtomicU64::new(0);

/// Whether a refused `forget` or `forget_everything` drops the talk: one
/// they `asked` for (their words on this line). A forget they asked for,
/// refused before the memory (the one-face rule, [`one_face_refused`], among
/// others), drops the conversation's thread and running notes
/// (`thread::Thread::forget_talk`, never the waiting service write) once the
/// round's calls are answered, as a forget that reaches the memory already
/// does, so what was said before it is never told to a later turn (#10166).
/// A forget held for their yes, asked about once, or called unasked drops
/// nothing.
pub(crate) fn refused_forget_drops(name: &str, asked: bool) -> bool {
    matches!(
        name,
        crate::remember::FORGET | crate::remember::FORGET_EVERYTHING
    ) && asked
}

/// A forget refused past the round's own checks (the late look in
/// `tools`, a held forget's run, the never-kept note): it ran only because
/// it was asked for, or their yes ran it. The drop waits for the round's
/// calls to be answered, or the turn's end, never mid-call.
#[cfg(not(test))]
static REFUSED_FORGET_WAITS: AtomicBool = AtomicBool::new(false);

// Every test that refuses an asked forget drops now, so tests running
// beside each other must not take or count one another's.
#[cfg(test)]
pub static REFUSED_FORGET_TALK_DROPS: PerTestThread = PerTestThread(&DROPS_HERE);
#[cfg(test)]
static REFUSED_FORGET_WAITS: PerTestThread = PerTestThread(&WAITS_HERE);
#[cfg(test)]
thread_local! {
    static DROPS_HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static WAITS_HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The two statics above in a test build: each test's own thread's value.
#[cfg(test)]
pub struct PerTestThread(&'static std::thread::LocalKey<std::cell::Cell<u64>>);

#[cfg(test)]
impl PerTestThread {
    pub fn load(&self, _: Ordering) -> u64 {
        self.0.with(std::cell::Cell::get)
    }

    fn fetch_add(&self, more: u64, _: Ordering) {
        self.0.with(|held| held.set(held.get() + more));
    }

    fn store(&self, on: bool, _: Ordering) {
        self.0.with(|held| held.set(u64::from(on)));
    }

    fn swap(&self, on: bool, _: Ordering) -> bool {
        self.0.with(|held| held.replace(u64::from(on)) != 0)
    }
}

/// [`REFUSED_FORGET_WAITS`] set for `name`'s refusal.
pub(crate) fn refused_forget_waits(name: &str) {
    if refused_forget_drops(name, true) {
        REFUSED_FORGET_WAITS.store(true, Ordering::Release);
    }
}

/// A waiting refusal taken: whether one waited.
pub(crate) fn take_refused_forget_wait() -> bool {
    REFUSED_FORGET_WAITS.swap(false, Ordering::AcqRel)
}

/// A forget they asked for, refused before the memory: the conversation's
/// thread and running notes go (`thread::Thread::forget_talk`). `why`: the
/// refusal, for the journal.
pub(crate) fn drop_refused_forget_talk(why: &str) {
    crate::thread::THREAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .forget_talk();
    REFUSED_FORGET_TALK_DROPS.fetch_add(1, Ordering::AcqRel);
    eprintln!(
        "pai-voice second: a forget they asked for was refused ({why}); the conversation's thread is dropped"
    );
}

/// Whether a spoken turn's words were said to the lamp, judged before they
/// are answered: `(request, (began_us, ended_us), heard)` to why it is not
/// answered, or nothing. The window is the microphone's read time of the
/// request's first and last packets, so a line replayed to this route keeps
/// the time it was said. The worker's is the Live route's own rule
/// (`worker::Heeding`, `crate::attention`).
/// The rule's verdict on a spoken turn: its request, when its line was said,
/// what was heard, the request it goes on from (`continues`): the one
/// begun just before it, in the same session; and how long its sound began
/// before its usual start by a soft start's lead, in microseconds, when its
/// window begins with its own first sound, else 0 (#4226).
pub type Heed =
    Arc<dyn Fn(u64, (u64, u64), &str, Option<u64>, u64) -> Option<&'static str> + Send + Sync>;
/// The rule is told a request began in a turn a computer opened
/// (`ProviderInput::TurnOpened`, `crate::control_turn`): its line is a call,
/// as a tap's (`crate::attention::Attention::turn_opened`).
pub type Opened = Arc<dyn Fn(u64) + Send + Sync>;
/// Whether the same person said a line cut short and the line that cut it
/// ([`Engine::joining_cut_words`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Joined {
    /// The same person, and why: the two lines' voices, or one face seen
    /// speaking both.
    Same(&'static str),
    /// No sign of a second person, and what was seen, in counts: at most
    /// one face in view, no other voice heard in the conversation, no two
    /// faces seen speaking. A line let out is asked with the cut words; a
    /// held one is not, since only the voices or one face tell whose its
    /// words are (owner's test on lamp-4ace on 22 Oct, 19:04-19:08: 5 of 28
    /// lines were a request's second half answered alone, with neither a
    /// voice print nor a speaking face to join them).
    NoSecond(String),
    /// A print still to come, and what is known without it, for once
    /// [`JOIN_WAIT`] is over.
    Coming(Box<Joined>),
    /// Two people, or nothing to tell, and which: the cut line's words go,
    /// as today, and the journal says why.
    Not(String),
}
/// Why [`Joined::Not`] when two faces were seen speaking the two lines.
pub const TWO_FACES_SPEAKING: &str = "two faces were seen speaking them";
/// How [`Joined::Not`]'s why opens when the two lines' voice prints are
/// two people's, the cosine after it.
pub const TWO_VOICES: &str = "two voices (cosine";
/// How the last sign in [`Joined::Not`]'s why opens when no room was kept
/// for a line (the worker's `no_second_person`), its request after it.
pub const NOTHING_KEPT_OF_THE_ROOM: &str = "nothing kept of the room at request";
/// How the last sign in [`Joined::Not`]'s why ends when at most one face
/// was in view at each line, and the room was neither busy nor known to be
/// quiet (the worker's `no_second_person`).
pub const ROOM_NOT_KNOWN_QUIET: &str = ", in a room not known to be quiet";

/// Asked of the line cut short and the line that cut it, by request.
pub type SameSpeaker = Arc<dyn Fn(u64, u64) -> Joined + Send + Sync>;
/// Where a spoken turn's verdict is said (`voice/turn`, #1155): its
/// request, and whether it is answered or its answer held back.
pub type Verdicts = Arc<dyn Fn(u64, pai_msgs::TurnVerdict) + Send + Sync>;
/// Where a turn's decision is said (`voice/decision`, #7267): names and
/// numbers only.
pub type Decisions = Arc<dyn Fn(pai_msgs::VoiceDecision) + Send + Sync>;
/// Where a turn's exchange with the model is said (`voice/exchange`,
/// #9211): the exchange, its words in it when they were kept, and whether
/// the lamp answered the turn, the only turn whose words may go anywhere.
pub type Exchanges = Arc<dyn Fn(pai_msgs::VoiceExchange, bool) + Send + Sync>;
/// A spoken line's sound as this route takes it, for the same-voice check
/// (`PAI_SAME_VOICE_MODEL`, `worker::Heeding::hear`): its start, said over
/// the lamp's voice or not, its samples, and its end.
pub enum Heard<'a> {
    Began { over_the_lamps_voice: bool },
    Samples(&'a [i16]),
    Ended,
}
/// What hears each spoken line's sound, by its request.
pub type Hearing = Arc<dyn Fn(u64, Heard<'_>) + Send + Sync>;
/// Told each line the listener opened once it ends, by its request, and
/// when it was said: from its first sound read to its last, by the lamp's
/// monotonic clock ([`Engine::telling_lines_heard`]).
pub type LineHeard = Arc<dyn Fn(u64, (u64, u64)) + Send + Sync>;
/// Told each spoken line's speech by the coordinator's detector, by its
/// request, before its End ([`Engine::telling_lines_voiced`],
/// the same caller).
pub type LineVoiced = Arc<dyn Fn(u64, same_caller::Voiced) + Send + Sync>;
/// Told each spoken line's words as soon as its speech to text has written
/// them, by its request, with when it was said, before anything waits or
/// judges it ([`Engine::telling_words_back`]).
pub type WordsBack = Arc<dyn Fn(u64, (u64, u64), &str) + Send + Sync>;
/// Told every spoken line's words by its own request, once each, as soon as
/// they are whole and before anything judges the line: the person's alone
/// ([`persons_words`]), and none for a line whose words never come
/// ([`Engine::telling_every_line`]).
pub type EveryLine = Arc<dyn Fn(u64, &str) + Send + Sync>;

/// Whether `words` say a person might harm themselves, and aren't the lamp's
/// own care line heard back (`PAI_CARE_LINE`, #7689).
fn harm_said(shared: &Shared, words: &str) -> bool {
    let care = shared.care.as_ref();
    care.is_some_and(|care| care.of_words(words, Instant::now()).harm)
}

/// A spoken line's words, owed to [`EveryLine`]: told once, and told as none
/// when its turn ends any other way (its speech to text failed, or a newer
/// line, a stop or the privacy switch dropped it), so no reader of a line
/// waits for words that will not come.
struct WordsOwed {
    request: u64,
    every: Option<EveryLine>,
}

impl Shared {
    /// [`Self::every_line`], which says first what the words are to the
    /// lamp's care, as this voice itself takes them.
    fn telling_words(&self) -> Option<EveryLine> {
        let (every, care) = (self.every_line.clone()?, self.care.clone());
        Some(Arc::new(move |request, words| {
            if let Some(care) = &care {
                crate::hearing::care(request, care.take(words, Instant::now()));
            }
            every(request, words);
        }))
    }
}

/// The second reading of a line Parakeet heard, owed to the mind, which
/// answers the line once it is over: told once, and told as none when the turn
/// ends any other way, so the mind waits for no reading that will not come.
struct ReadingOwed {
    shared: Arc<Shared>,
    request: u64,
    told: bool,
    /// The line's words are Nova's own: with any of the person's among them
    /// the mind waits for no reading.
    novas: bool,
    /// Nova took the line over as it was said, and heard no words in it.
    none_heard: bool,
}

impl Shared {
    /// What is left of a line once its turn is over, when `pai-call` has judged
    /// it: its verdict told, a stop taken, an app started, and a line for the
    /// lamp read again, which the mind waits for.
    fn once_judged(self: &Arc<Self>, line: LineOver) {
        let Some(settled) = self.settled.clone() else {
            return;
        };
        self.telling_owed.call_once(|| self.tell_the_owed());
        let shared = Arc::clone(self);
        let task = tokio::spawn(async move { judged(&shared, &settled, line).await });
        if let Ok(mut kept) = self.may_be_called.lock() {
            kept.retain(|other| !other.0.is_finished());
            kept.push_back(Ends(task));
            while kept.len() > crate::settled::KEPT {
                kept.pop_front();
            }
        }
    }

    /// Tells the newest of the lines that wait for an answer, each time that is another one. The
    /// queue may be full for a while: what is so now is told once it isn't, however many changes
    /// went by.
    fn tell_the_owed(&self) {
        let (mut owed, out) = (self.owed.subscribe(), self.out.clone());
        tokio::spawn(async move {
            let mut told = None;
            while owed.changed().await.is_ok() {
                let newest = owed.borrow_and_update().last().copied();
                if newest == told {
                    continue;
                }
                told = newest;
                let event = ProviderOutput::AnswersOwed { newest };
                if out.send(event).await.is_err() {
                    return;
                }
            }
        });
    }
}

/// A heard line whose turn is over.
struct LineOver {
    request: u64,
    /// The person's words, or none.
    words: String,
    /// The second reading the mind may wait for.
    reading: Option<ReadingOwed>,
    /// Its sound and when that began, for that reading; none for a line that is
    /// not read again.
    kept: Option<(Vec<i16>, Option<u64>)>,
    /// When it was said.
    said: Arc<Mutex<(u64, u64)>>,
    marks: Arc<Marks>,
}

/// A line that waits for the mind's answer, told until this is dropped.
struct AnswerOwed<'a> {
    shared: &'a Shared,
    request: u64,
}

impl<'a> AnswerOwed<'a> {
    fn new(shared: &'a Shared, request: u64) -> Self {
        shared.owed.send_if_modified(|owed| owed.insert(request));
        Self { shared, request }
    }
}

impl Drop for AnswerOwed<'_> {
    fn drop(&mut self) {
        (self.shared.owed).send_if_modified(|owed| owed.remove(&self.request));
    }
}

/// Until the answer to `request` has come: the lamp thinks of it, and a lost one is told, so that
/// the person is. `sure`: an answer is certain, or the word that there is none, so that a mind
/// that tells nothing of it has lost it.
async fn answer_awaited(shared: &Shared, request: u64, sure: bool) {
    let _owed = AnswerOwed::new(shared, request);
    if let Some(line) = shared.services.answer_lost(request, sure).await {
        eprintln!("pai-voice second: request {request}: its answer is lost");
        shared.emit(ProviderOutput::AnswerLost { line }).await;
    }
}

/// [`Shared::once_judged`]'s own.
async fn judged(shared: &Shared, settled: &crate::settled::Settled, line: LineOver) {
    // Words of self-harm wait for no verdict, here as in the mind: with either of the two gone
    // the person still gets an answer, and the line with a place to turn after it.
    let harm = harm_said(shared, &line.words);
    let request = line.request;
    let answer = async {
        if harm {
            answer_awaited(shared, request, true).await;
        }
    };
    tokio::join!(answer, once_settled(shared, settled, line, harm));
}

/// What waits for `pai-call`'s verdict on the line. `awaited`: its answer is waited for already.
async fn once_settled(
    shared: &Shared,
    settled: &crate::settled::Settled,
    line: LineOver,
    awaited: bool,
) {
    let LineOver {
        request,
        words,
        reading,
        kept,
        said,
        marks,
    } = line;
    let Some(verdict) = settled.of(request).await else {
        return;
    };
    let stop = verdict.kind == Some(pai_msgs::CallKind::Stop);
    let called = matches!(
        crate::settled::answered(&verdict),
        crate::attention::Verdict::Play(_)
    );
    if (called || !words.trim().is_empty())
        && let Some(told) = shared.verdicts.as_ref()
    {
        told(
            request,
            match called || stop {
                true => pai_msgs::TurnVerdict::Answered,
                false => pai_msgs::TurnVerdict::HeldBack,
            },
        );
    }
    if stop {
        eprintln!("pai-voice second: request {request}: a stop, pai-call says");
        // The conversation is over, as after the button's Stop, and so is a
        // skill's run the voice was asked for.
        crate::thread::close_now(Some(request));
        shared.stop_said();
        shared.emit(ProviderOutput::StopAnswered { request }).await;
        return;
    }
    // The stream may take it as for the lamp later on.
    if !called {
        room(|room| {
            room.unanswered(request, monotonic_us());
        });
        let last = settled.for_good(request).await;
        if !last.is_some_and(|last| last.called.open && last.kind.is_none()) {
            return;
        }
    }
    if let Some(care) = &shared.care
        && care.asked_again(&words, Instant::now())
    {
        care_marked(shared, request, true);
    }
    let again = async {
        let Some(mut reading) = reading else { return };
        let read = match &kept {
            Some((sound, from_us)) => {
                reread(shared, request, (&sound[..], *from_us), &said, &marks).await
            }
            None => reading.none_of_novas(),
        };
        if harm_said(shared, &read.words) {
            care_marked(shared, request, false);
        }
        reading.tell(read);
    };
    let app = async {
        if !words.trim().is_empty() {
            app_took_the_line(shared, request, &words).await;
        }
    };
    let answer = async {
        if !awaited {
            // A "wait" and its like get no answer, and nothing says so.
            answer_awaited(shared, request, verdict.kind.is_none()).await;
        }
    };
    tokio::join!(again, app, answer);
}

/// A task that ends when this is dropped.
struct Ends(tokio::task::JoinHandle<()>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl ReadingOwed {
    /// The mind is told the line with `words`, the person's alone.
    fn line_told(&mut self, words: &str) {
        self.told |= self.novas && !words.trim().is_empty();
    }

    /// No words, and whether Nova, which took the line over, heard none.
    fn none_of_novas(&self) -> ReadAgain {
        ReadAgain {
            words: String::new(),
            none_heard: self.none_heard,
        }
    }

    fn tell(&mut self, read: ReadAgain) {
        if std::mem::replace(&mut self.told, true) {
            return;
        }
        let care = self.shared.care.as_ref();
        let care = care.is_some_and(|care| care.take(&read.words, Instant::now()).turn);
        self.shared.services.read_again(self.request, read, care);
    }
}

impl Drop for ReadingOwed {
    fn drop(&mut self) {
        self.tell(self.none_of_novas());
    }
}

impl WordsOwed {
    fn tell(&mut self, words: &str) {
        if let Some(every) = self.every.take() {
            every(self.request, words);
        }
    }
}

impl Drop for WordsOwed {
    fn drop(&mut self) {
        self.tell("");
    }
}
/// Whether the lamp's own last line before `request` was a question, in a
/// conversation going on (`worker::lamp_just_asked`): then a checked sound
/// with a word in it is the person's answer, as on the Live route.
pub type Asked = Arc<dyn Fn(u64) -> bool + Send + Sync>;

/// The engine's clock, for the announcement's spell.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// The note a spoken request earns when the lamp's name was heard as it
/// began (`worker::Heeding::telling_the_name`, `crate::called`): asked
/// after the request is judged, with its request.
pub type NameNote = Arc<dyn Fn(u64) -> Option<&'static str> + Send + Sync>;
/// What the lamp did, for the rule for whom it answers
/// (`worker::Heeding::lamp_did`), as the Live worker tells its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// Its own turn (news, a reminder) began to be heard at this time: a
    /// reply to it is for it (`attention::news_told`).
    Spoke(u64),
    /// Its words sent so far will have been played by this time, as if the
    /// audio plays as it is sent, each packet after the one before: a
    /// conversation goes on from the end of what it said, not from when its
    /// answer began (#1712, the first builder at 19:21). The first field is
    /// the request its words answer. With
    /// `PAI_SIMPLE_CALL` a fixed line's words are told too (a stop's "Okay,
    /// I'll stop there.", `Shared::fixed_words_sent`): every time the lamp
    /// speaks, the window opens.
    Said(u64, u64),
    /// A line began right after a stop (its Start's `after_stop`): what the
    /// lamp was saying was stopped. With
    /// `PAI_SIMPLE_CALL` a stop said aloud is told too, at the stop, before
    /// its own line (`Shared::stop_said`), and the window stays: the lamp's
    /// words end where the stop cut them, by the time it is told, and only
    /// the call's carry ends.
    Stopped,
    /// With `PAI_SIMPLE_CALL`, the lamp went quiet by this time, its words
    /// cut or over: the authority holds no owner ([`Engine::stop_through`]:
    /// a hand or head stop delivered, the mute, a gap, or its turn over).
    /// Its words end here at the latest, never at a later line's start
    /// (Reviewer-three's P2 on #8892); nothing else is told by it.
    WentQuiet(u64),
    /// With `PAI_SIMPLE_CALL`, this request's answer was cut before any of
    /// it was handed to the speaker (the cutting line's `heard_of_cut`, 0
    /// samples): the words it was told as `Said` were never heard, so they
    /// move the conversation's window nothing (#9697, 494 on gd, 12 Dec).
    Unheard(u64),
    /// With `PAI_SIMPLE_CALL`, a line of the lamp's own that the coordinator
    /// played itself (`voice/say`'s, [`ProviderInput::LampSaid`]) was last
    /// heard at this time: a conversation goes on from its end, as from an
    /// answer's (the product owner, 27 Nov 2026: "any conversation has a 20s
    /// window so reminder, proactive, chatting, etc.").
    OwnLine(u64),
}
/// Where the engine says what the lamp did.
pub type LampDid = Arc<dyn Fn(Did) + Send + Sync>;
/// Whether the lamp's name was heard since a time, by this process's clock
/// ([`Engine::knowing_the_name_heard`]).
pub type NameSounded = Arc<dyn Fn(u64) -> bool + Send + Sync>;
/// Whether pai-name heard the name in a request's line, by its request
/// ([`Engine::knowing_the_name_fired`]).
pub type NameFired = Arc<dyn Fn(u64) -> bool + Send + Sync>;

/// What every turn task shares.
struct Shared {
    services: Arc<dyn Services>,
    clock: Clock,
    /// The lines that wait for the mind's answer ([`AnswerOwed`]).
    owed: tokio::sync::watch::Sender<std::collections::BTreeSet<u64>>,
    /// The task that tells them runs ([`Self::tell_the_owed`]).
    telling_owed: std::sync::Once,
    /// When the words sent so far will have been played ([`Did::Said`]).
    said_until_us: AtomicU64,
    /// The newest request answering a spoken line whose chat rounds all
    /// ended, every piece of its answer written ([`answer`]): only such an
    /// answer has a whole rest to say after a cut (#11514). One cut while
    /// it was still being made ("Let me check." before the recall's round)
    /// has none.
    words_whole: AtomicU64,
    /// The newest answer's pieces written to the voice whose saying has not
    /// begun yet (`Queue::send`, at most [`SENTENCES_AHEAD`]), its request
    /// first: the end of a rest a cut leaves (#11514).
    unstarted: Mutex<(u64, std::collections::VecDeque<String>)>,
    /// The newest answer's pieces as sent, its request first: each one's
    /// words (none for a wait sound) and samples, so a cut answer is kept
    /// as what was heard of it (`PAI_SAID_AS_HEARD`, [`Engine::said_as_heard`]).
    said: Mutex<(
        u64,
        Vec<crate::said_as_heard::Piece>,
        crate::not_speech::CallsLeftOut,
    )>,
    /// Audio packets sent by this process.
    sequence: AtomicU64,
    out: mpsc::Sender<ProviderOutput>,

    /// [`Engine::opening`]: the rule told of a computer's turn.
    opened: Option<Opened>,
    /// Where each judged turn's verdict is said, when it is.
    verdicts: Option<Verdicts>,
    /// Where each answered turn's decision is said, with its tools.
    decisions: Option<Decisions>,
    /// Where each answered or failed turn's exchange is said (#9211).
    exchanges: Option<Exchanges>,
    measure_stages: bool,
    hearing: Option<Hearing>,
    /// Told each line's span once it ends, words or none
    /// ([`Engine::telling_lines_heard`]).
    line_heard: Option<LineHeard>,
    /// Told each line's speech ([`Engine::telling_lines_voiced`]).
    line_voiced: Option<LineVoiced>,
    /// The newest line's speech by the detector, its request first
    /// ([`Self::voiced_ms`]).
    voiced: Mutex<Option<(u64, same_caller::Voiced)>>,
    /// Told each line's words once written ([`Engine::telling_words_back`]).
    words_back: Option<WordsBack>,
    /// Told every line's words ([`Engine::telling_every_line`]).
    every_line: Option<EveryLine>,
    /// Told an open line's words so far ([`Engine::telling_words_so_far`]).
    so_far: Option<EveryLine>,
    /// Told each spoken request as it begins ([`Engine::telling_each_start`]).
    each_start: Option<Arc<dyn Fn(u64) + Send + Sync>>,
    /// What each line was, as `pai-call` settled it ([`Engine::settling`]).
    settled: Option<Arc<crate::settled::Settled>>,
    asked: Option<Asked>,

    /// `PAI_SIMPLE_CALL` ([`Engine::taking_simple_calls`]).
    simple_call: bool,
    /// [`DOWN_LINE_LIMIT`] is said (always on a lamp).
    says_the_limit: bool,
    /// The language given in place of the owner's now
    /// ([`Shared::language`]): a test's.
    language_given: Option<Option<crate::language::Language>>,
    /// A stop said over the lamp's answer, or just after it, is answered
    /// with [`crate::spoken_stop::LINE`], not asked of the model
    /// (`PAI_SPOKEN_STOP_ENDS`, #3985).
    spoken_stop_ends: bool,

    /// The privacy switch closed or the microphone muted, as the worker's
    /// authority last said ([`Engine::privacy`]; so too before any): no
    /// prompt's words are journaled ([`Self::prompt_log`]).
    private_now: AtomicBool,
    /// The fixed answers' clips, rendered ahead ([`FixedClips`]).
    fixed_clips: Arc<FixedClips>,
    /// The wait before the care line's next render ahead.
    care_pause: Arc<ahead::Pause>,
    /// The words last heard, with their request: a request that goes on
    /// from one given up after an early end begins with them.
    heard_last: Mutex<Option<(u64, String)>>,
    /// The words of the latest answer sent to the voice so far, and its
    /// request: for the journal's count of a line's words that were the
    /// lamp's own ([`shared_words`]), never its words.
    lamp_said: Mutex<(u64, String)>,

    /// The note for a line let out only as the conversation going on.
    conversation_alone: Option<NameNote>,
    /// The running apps, for a spoken line that says one's trigger: started
    /// in code, before any model ([`Engine::starting_apps_by_words`]).
    apps_by_words: Option<crate::app_triggers::AppStart>,
    /// Whether a request was judged in a busy room ([`Engine::judging_busy`]):
    /// a line that may follow on from the lamp is not told so there.
    busy: Option<Busy>,
    /// Whether the lamp's name was heard since a time.
    name_sounded: Option<NameSounded>,
    /// Whether pai-name heard the name as a request's line began
    /// ([`Engine::knowing_the_name_led`]).
    name_led: Option<NameFired>,
    /// What the lamp did, told to the rule ([`Engine::telling_what_it_did`]).
    did: Option<LampDid>,
    /// The coordinator is told whether a line's words so far end unfinished
    /// ([`Engine::telling_unfinished_words`]).
    unfinished_words: bool,
    /// A listener is kept connected for the next line
    /// ([`Engine::keeping_a_listener_ready`]): the one kept, and how many
    /// have been opened, so an expiry takes only its own.
    keep_listener: bool,

    /// Lines of the room that the stream may still say were for the lamp
    /// ([`Self::read_once_called`]), newest last.
    may_be_called: Mutex<VecDeque<Ends>>,

    /// The words rule's running parts ([`Engine::ruling_by_name_words`],
    /// `PAI_NAME_WORDS`, #9697).
    name_rule: Option<Arc<name_ruler::Ruler>>,
    /// When the lamp last asked about a face added from a photo
    /// ([`crate::photo_faces::is_ask`]): a yes is held for it
    /// ([`a_yes_held`]) within [`crate::photo_faces::ANSWER_WITHIN`].
    photo_asked_at: Mutex<Option<Instant>>,

    /// A line of nothing but the lamp's own words heard back is held, and
    /// its own words at a line's start or end are taken out
    /// ([`Engine::holding_own_echo`]).
    own_echo: bool,
    /// `PAI_CARE_LINE` (#7689): words of self-harm caught on a line, and
    /// the fixed care line said after its answer ([`Engine::caring`]).
    care: Option<Arc<crate::care_line::Care>>,
    spare: Arc<Mutex<Option<Kept>>>,
    spares: AtomicU64,
    /// The write's send under way, or answered, for a turn a newer line may
    /// cut before its round is carried ([`SentWrite`], #5853).
    sent_write: Mutex<Vec<SentWrite>>,
    /// The request answering words whose own write was sent
    /// ([`sent_with_words`]), with the send's own request and what a
    /// `service_write` in its turn is told instead of running, if anything
    /// (#5853). Cleared as that turn ends.
    write_sent_in: Mutex<Option<(u64, u64, Option<&'static str>)>>,
    /// The privacy generation one was opened under before any line
    /// ([`Engine::listening`]); `None` again when listening stops.
    warmed: Mutex<Option<u64>>,
    /// The request begun last, with its session, for a look asked by a call.
    begun: Mutex<Option<(u64, u64)>>,
    /// The agent's answer to a spoken line, read on past a newer line's
    /// start, so a line with no words that cut it before it was heard says
    /// it in its place ([`kept_round::KeptAnswer`]).
    kept_answer: Mutex<Option<kept_round::KeptAnswer>>,
    /// The kept answer being said in a later line's place
    /// ([`kept_round::SaidInPlace`]).
    kept_said: Mutex<Option<kept_round::SaidInPlace>>,
    /// The newest line a kept answer was said in the place of, and the line
    /// that answer is to: numbers only, kept past the answer itself, so a
    /// stop over it is told as that answer's ([`kept_round::answer_of`]).
    kept_in_place: Mutex<Option<(u64, u64)>>,
    /// The request whose answer was cut last, and how many characters of it,
    /// spaces left out, were played: told to the mind with the next line.
    cut_heard: Mutex<Option<(u64, u32)>>,
    /// The rest of the mind's own line a newer line cut
    /// ([`crate::phrases::Phrases::rest_of`]).
    phrases: Arc<crate::phrases::Phrases>,
    /// The last request a phrase was marked in (`ProviderOutput::Marked`).
    marked: AtomicU64,
    /// The last request whose answer was heard.
    answered_request: Mutex<Option<u64>>,

    /// The answer's first piece goes once this many words have come
    /// ([`Engine::cutting_first_words`]).
    first_words: Option<usize>,
    /// Seeing someone speak (`PAI_SECOND_SPEAKING_FACE=on`,
    /// [`crate::speaking_faces`]): the eyes' looks and their known answer.
    speaking: Option<(
        Arc<crate::speaking_faces::SpeakingFaces>,
        std::path::PathBuf,
    )>,
    /// Where the eyes read speaking (`PAI_EYES_SPEAKING=on`): the eyes'
    /// looks and their known answer, and a held keep's yes counts only from
    /// the held person's face seen saying it (#2377). A held forget's yes
    /// is the line's person's: no mouth is asked of it (#10529).
    forget_sight: Option<(
        Arc<crate::speaking_faces::SpeakingFaces>,
        std::path::PathBuf,
    )>,
    /// A line is a known person's only when their own face was seen
    /// speaking it (`PAI_PERSON_SCOPE_SEEN`, [`Engine::scoping_by_sight`]).
    scope_seen: bool,
    /// With [`Self::scope_seen`], a known person's line no face was seen
    /// speaking, in their conversation going on, is carried as it, not the
    /// room's (`PAI_CONVERSATION_CARRIES`, [`Engine::carrying_conversations`]):
    /// the known person (a memory id) whose conversation is going on as
    /// request `request` is heard; none, off.
    carries: Option<GoingOnWith>,
    /// With [`Self::carries`], a skill's awaited yes is carried from the
    /// end of its say-back as played and read by the short-line rule
    /// (`PAI_SKILL_YES_CARRY`, [`Engine::carrying_skill_yes_from_question`]).
    skill_yes_carry: bool,
    /// The session person (`PAI_SESSION_PERSON`, [`Engine::keeping_session_person`]):
    /// while their face is in view, another face in view does not narrow
    /// their line to the room. None, off.
    session_person: Option<Arc<crate::session_person::SessionPerson>>,
    /// A carried line may save into the conversation's scope
    /// (`PAI_CONVERSATION_CARRIED_SAVES`, [`Engine::saving_carried`]).
    carried_saves: bool,
    /// A carried line is read and kept as its person's, forgets refused
    /// (`PAI_CONVERSATION_CARRIED_MEMORY`, [`Engine::reading_carried`]).
    carried_memory: bool,
    /// Who was seen saying a known person's line is kept for its services
    /// write (`PAI_SERVICES`, [`Engine::keeping_sight_for_services`]).
    services_sight: bool,
    /// With [`Self::carries`], a silent face doesn't count
    /// (`PAI_CONVERSATION_CARRIES_PAST_SILENT`,
    /// [`Engine::carrying_past_silent`]): whether the conversation has
    /// shown another voice; none, any other face in view keeps a line the
    /// room's.
    past_silent: Option<AnotherVoice>,

    /// With [`Self::scope_seen`], whether the conversation has shown another
    /// voice (`PAI_PERSON_SCOPE_ONE_FACE`, [`Engine::scoping_by_one_face`]):
    /// a known person's line their known face alone was in view through, no
    /// face seen speaking it, keeps for them while this reads `false`, its
    /// reads the room's. None, off.
    one_face: Option<Arc<AtomicBool>>,
    /// With [`Self::one_face`], a line the one-face rule takes is read as
    /// its person's, its forgets theirs (`PAI_PERSON_SCOPE_ONE_FACE_READS`,
    /// [`Engine::reading_by_one_face`]).
    one_face_reads: bool,
    /// With [`Self::scope_seen`], a line narrowed to the room whose known
    /// person's own face was the one face in view through it, none seen
    /// speaking it, is told their name for its reply
    /// (`PAI_SECOND_NAME_ONE_FACE`, [`Engine::naming_by_one_face`]).
    name_one_face: bool,
}

/// [`Shared::past_silent`]: whether the conversation going on has shown
/// another person by voice (the rule's `Heeding::another_person`: another
/// voice than the conversation's, a print under
/// [`crate::same_voice::DIFFERENT_BELOW`] against it, or two faces seen
/// speaking a line), read without waiting.
pub(crate) type AnotherVoice = Arc<dyn Fn() -> bool + Send + Sync>;

/// [`Shared::carries`]: the known person whose conversation is going on as a
/// request is heard, and whether it was only opened by a room's line named
/// for them, which carries a keep only ([`crate::thread::Thread::going_on_how`]).
/// With the lamp's question it answers (its request, and when that answer
/// ended as played: [`asked_for_carry`]), the 45 s count from there
/// ([`crate::thread::Thread::going_on_asked`], #7148).
pub(crate) type GoingOnWith =
    Arc<dyn Fn(u64, Option<(u64, Instant)>) -> Option<(String, bool)> + Send + Sync>;

/// Why [`Engine::carrying_past_silent_where_heard`] leaves the switch
/// inactive; none, it acts.
fn past_silent_inactive(keeps: bool, hears: bool) -> Option<&'static str> {
    match (keeps, hears) {
        (true, true) => None,
        (false, _) => Some(
            "the rule keeps no sign of another voice here (PAI_JOIN_CUT_WORDS or PAI_SECOND_NAME_CARRIES keep it)",
        ),
        (true, false) => Some(
            "no voice can show another person here (no printer started, a standby beside Live, the prints for the linked services only, or neither PAI_SPOKEN_TO nor PAI_MEMORY_FOLLOWS_FACE on)",
        ),
    }
}

/// How long after its end a line whose words end before a name waits for
/// the name (#2135, [`Engine::waiting_for_a_name`]), and
/// how soon a sound must begin after it to go on from it
/// (`coordinator::open_name`). Its own, longer than [`CARRY_AFTER_END`]: a
/// person who says "my name is" and stops is about to say it, and may think
/// a moment. On lamp-4ace at 05:53 the name came about 2.05 s after the
/// line's end, past 1.5 s, and the body's move let it go (the first
/// builder on #1722 at 06:00). The cost falls only on lines that end so.
pub const OPEN_NAME_WITHIN: Duration = Duration::from_millis(2_500);

/// At most this many lines are heard to their end for their words alone
/// ([`Engine::hear_out`]): each holds one speech-to-text stream.
const HEARD_OUT_MOST: usize = 3;

/// Words the speech to text wrote for "Lamp" at a line's start on
/// lamp-4ace in 22 Oct's played rounds that the shape in
/// [`sounds_like_the_name`] misses.
pub(crate) const HEARD_FOR_THE_NAME: [&str; 5] = ["louvre", "month", "life", "light", "length"];

/// People's names of the name's shape, that a colleague may call at a desk
/// ("Lynn, pass me that"), English and Vietnamese: never the lamp's
/// (the first builder's P3 on 3d0b34d50).
const NAMES_OF_ITS_SHAPE: [&str; 15] = [
    "lynn", "lyn", "lin", "linn", "lane", "lan", "len", "lam", "lim", "liam", "loan", "luan",
    "lien", "leanne", "lorne",
];

/// How a word sounds beside the lamp's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LikeTheName {
    /// One of [`HEARD_FOR_THE_NAME`]: the name as the speech to text wrote
    /// it on lamp-4ace, no word a colleague is called by.
    AsHeard,
    /// Only its shape: one syllable from an L to an M, P or N ("Lump",
    /// "Loom", "Leon"), a shape people's names can have too.
    Shape,
    Not,
}

/// How `word` sounds beside the lamp's name: as it was heard for it
/// ([`HEARD_FOR_THE_NAME`]), or by its shape, one syllable from an L to an
/// M, P or N ("-mb" as "Lamb" is an M), never a person's name of that
/// shape on [`NAMES_OF_ITS_SHAPE`], compared after a silent "e" is let go
/// ("Lynne", "Lane"). Never a word with an apostrophe.
fn like_the_name(word: &str) -> LikeTheName {
    if let Some(robot) = crate::call_name::robot() {
        return if robot.alone(word) {
            LikeTheName::AsHeard
        } else {
            LikeTheName::Not
        };
    }
    let word = word.to_ascii_lowercase();
    if !word.chars().all(|c| c.is_ascii_alphabetic()) || word.is_empty() {
        return LikeTheName::Not;
    }
    if HEARD_FOR_THE_NAME.contains(&word.as_str()) {
        return LikeTheName::AsHeard;
    }
    let spoken = spoken_form(&word);
    // Each name as it is spoken too, so "Leanne" is "leann" on both sides
    // (reviewer-three's P3 on 1600b0a69).
    if NAMES_OF_ITS_SHAPE
        .iter()
        .any(|name| spoken_form(name) == spoken)
    {
        return LikeTheName::Not;
    }
    let vowel = |c: char| "aeiouy".contains(c);
    let syllables = spoken
        .chars()
        .zip(std::iter::once(' ').chain(spoken.chars()))
        .filter(|(c, before)| vowel(*c) && !vowel(*before))
        .count();
    if spoken.starts_with('l') && syllables == 1 && spoken.ends_with(['m', 'p', 'n']) {
        LikeTheName::Shape
    } else {
        LikeTheName::Not
    }
}

/// A lower-case word as it is spoken, for its shape: a silent "e" after a
/// consonant let go ("line", "lane": it ends no syllable), and "-mb" as
/// an M ("Lamb").
fn spoken_form(word: &str) -> String {
    let vowel = |c: char| "aeiouy".contains(c);
    let spoken = match word.strip_suffix('e') {
        Some(stem) if stem.chars().last().is_some_and(|c| !vowel(c)) => stem,
        _ => word,
    };
    spoken
        .strip_suffix("mb")
        .map_or(spoken.to_owned(), |stem| format!("{stem}m"))
}

/// Whether a word sounds like the lamp's name at all ([`like_the_name`]):
/// with `PAI_NAME_SIGN_TIED`, a one-word line whose word doesn't is never
/// taken as the name with no look (`attention::Attention::weigh_the_name`,
/// #8092).
pub(crate) fn sounds_like_the_name(word: &str) -> bool {
    like_the_name(word) != LikeTheName::Not
}

/// Where a line's first word lies, when it is set off as a name is: past
/// a greeting at most ("Hey"), followed by a comma or a stop, or the whole
/// line, its own piece. Its byte range in `text`.
pub(crate) fn first_word_set_off(text: &str) -> Option<(usize, usize)> {
    let word_at = |from: usize| {
        let start = from + text[from..].find(|c: char| c.is_alphanumeric() || c == '\'')?;
        let len = text[start..]
            .find(|c: char| !(c.is_alphanumeric() || c == '\''))
            .unwrap_or(text.len() - start);
        Some((start, start + len))
    };
    let (mut start, mut end) = word_at(0)?;
    if ["hey", "ok", "okay", "hi"]
        .iter()
        .any(|greeting| text[start..end].eq_ignore_ascii_case(greeting))
    {
        (start, end) = word_at(end)?;
    }
    let after = text[end..].trim_start();
    (after.is_empty() || after.starts_with([',', '.', '!', '?', ';', ':'])).then_some((start, end))
}

/// Words a line often opens with, set off, that are said, not a wake heard
/// as another word ([`wake_heard_as`]): "Yes, please.", "Well, …", "Dạ, …".
pub(crate) const OPENS_SET_OFF: &[&str] = &[
    "yes",
    "yeah",
    "yep",
    "no",
    "nope",
    "so",
    "well",
    "please",
    "thanks",
    "thank",
    "sorry",
    "actually",
    "wait",
    "now",
    "and",
    "but",
    "also",
    "right",
    "sure",
    "alright",
    "fine",
    "good",
    "great",
    "cool",
    "nice",
    "hmm",
    "hm",
    "mm",
    "um",
    "umm",
    "uh",
    "oh",
    "hello",
    "listen",
    "look",
    "again",
    "then",
    "anyway",
    "v\u{e2}ng",
    "d\u{1ea1}",
    "\u{1eeb}",
    "kh\u{f4}ng",
    "nh\u{e9}",
    "\u{e0}",
    "\u{1a1}i",
];

/// #3504 finding N4: on a line pai-name heard the lamp's name in (the
/// voice's own sign, [`Engine::knowing_the_name_fired`], or its name note
/// given), the first word past a greeting, set off as a name is
/// ([`first_word_set_off`]: "Ramon. …", "Edeland, …", "Hey, mom. …"), is
/// the lamp's name as speech to text wrote it, not a person's: when it is
/// not "Lamp" itself, is none of [`OPENS_SET_OFF`], and more is said after it. Text
/// alone can't tell the misheard name from a person's (Ramon, Ilan and Elan
/// are names too), so this is read only on such a line. The word, and the
/// line after it. N4b (lamp-06c1, 28 Oct): a line may open with one
/// greeting of its own before it, set off too ("Hello. Gaswa, I changed
/// jobs."), which [`GREETINGS`] passes over.
pub(crate) fn wake_heard_as(text: &str) -> Option<(&str, &str)> {
    if crate::call_name::robot()
        .is_some_and(|robot| robot.called(text) || robot.after_name(text).is_some())
    {
        return None;
    }
    let text = past_greeting(text);
    let (start, end) = first_word_set_off(text)?;
    let word = &text[start..end];
    let lower = unicode_normalization::UnicodeNormalization::nfc(word)
        .collect::<String>()
        .to_lowercase();
    let rest = text[end..].trim_start_matches(|c: char| !c.is_alphanumeric());
    let named = lower == "lamp" || lower == "lamb";
    let common = OPENS_SET_OFF.contains(&lower.as_str()) || NOT_A_NAME.contains(&lower.as_str());
    // A line that goes on to call the lamp by its name as itself had its
    // first word heard right, a person's name: "Hello, Anna. Lamp, …"
    // (Reviewer-three's P2 on #4069), and past "Hey" or "Hi" too ("Hey,
    // Anna. Lamp, …", the Reviewer-lead's P3 on #4078). Only the name said
    // as an address counts, never the noun ("Hello. Gaswa, turn off the
    // lamp.", the Reviewer-lead's P2 on #4078).
    (!rest.is_empty() && !named && !common && !addresses_the_name(rest)).then_some((word, rest))
}

/// The line's words past the lamp's name, heard as itself ([`name_call_rest`]:
/// "Hey Lamp. Make me a skill that …", kit-8101's second ROW, lamp-52e6,
/// 20 Nov 15:54) or, on a line that names the lamp (`named`, as `answer`
/// knows it), as another word ([`wake_heard_as`]): "Hey, Lynn, make me a
/// skill that …" is "make me a skill that …". `None` on a line that opens
/// with no call of the lamp, or calls a person ("Hey, Anna, …" with no name
/// heard). The one reading the made-skill matcher and
/// `PAI_MAKE_SKILL_ASKED`'s force share (#8022), so they can't drift.
pub(crate) fn past_the_name_heard_as(said: &str, named: bool) -> Option<&str> {
    name_call_rest(said).or_else(|| {
        named
            .then(|| wake_heard_as(said))
            .flatten()
            .map(|(_, rest)| rest)
    })
}

/// Greetings a line may open with, set off by a comma or a stop, before
/// the lamp's name as heard ([`wake_heard_as`]), NFC lower case. "Hey",
/// "hi", "ok" and "okay" are passed over by [`first_word_set_off`] itself,
/// as pai-voice reads them today.
const GREETINGS: &[&str] = &[
    "hello",
    "good morning",
    "good afternoon",
    "good evening",
    "xin ch\u{e0}o",
    "ch\u{e0}o",
    "alo",
];

/// `text` past one greeting of [`GREETINGS`] set off by a comma or a stop
/// ("Hello. …", "Good morning, …"), with what follows it; `text` itself
/// when it opens with none, or the greeting is all there is. The cut is at
/// a character boundary of `text` whose NFC lower-case prefix is the
/// greeting, so a decomposed accent ("chào" written as "cha" and a
/// combining grave) is never split (the Reviewer-lead's P3 on #4069).
fn past_greeting(text: &str) -> &str {
    let lead = text.trim_start();
    for greeting in GREETINGS {
        let Some(cut) = lead
            .char_indices()
            .map(|(at, _)| at)
            .chain([lead.len()])
            .skip(1)
            .take(2 * greeting.chars().count() + 2)
            .find(|&at| {
                unicode_normalization::UnicodeNormalization::nfc(&lead[..at])
                    .collect::<String>()
                    .to_lowercase()
                    == *greeting
                    && !lead[at..]
                        .starts_with(|c: char| unicode_normalization::char::is_combining_mark(c))
            })
        else {
            continue;
        };
        if !lead[cut..].starts_with([',', '.', '!', ';', ':']) {
            continue;
        }
        let rest = lead[cut..].trim_start_matches(|c: char| !c.is_alphanumeric());
        if !rest.is_empty() {
            return rest;
        }
    }
    text
}

/// What follows a line's opening call of the lamp by its name as itself,
/// past one greeting at most ("Hey, Lamp. …", "Lamp, …", "Hello. Hey
/// Lamp, …"), set off as [`first_word_set_off`] reads it; `None` when the
/// line opens with no such call, or the call is all there is.
fn name_call_rest(text: &str) -> Option<&str> {
    if let Some(robot) = crate::call_name::robot() {
        return robot.after_call(text).filter(|rest| !rest.is_empty());
    }
    let text = past_greeting(text);
    let (start, end) = first_word_set_off(text)?;
    let word = &text[start..end];
    if !(word.eq_ignore_ascii_case("lamp") || word.eq_ignore_ascii_case("lamb")) {
        return None;
    }
    let rest = text[end..].trim_start_matches(|c: char| !c.is_alphanumeric());
    (!rest.is_empty()).then_some(rest)
}

/// Whether `text` calls the lamp by its name as itself, "Lamp" or "Lamb",
/// as an address: the word opens a sentence or clause (at the start, or
/// after a stop or a comma), or follows a greeting ("Hey Lamp", "Hey,
/// Lamp"). It needn't be set off itself, since speech to text often drops
/// that comma ("Lamp what's the weather?", "Lamp ơi, …"; both readers' P2
/// on #4274). The noun is never the call, as a word before it means it
/// opens no clause: "turn off the lamp.", "dim my lamp, please", "the lamp
/// is too bright", "lamps", "the lamp's shade". Named limit: a list
/// ("desk, lamp, and chair") reads as a call.
fn addresses_the_name(text: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.called(text);
    }
    let words: Vec<(usize, usize)> = text
        .char_indices()
        .filter(|&(at, c)| {
            (c.is_alphanumeric() || c == '\'')
                && !text[..at].ends_with(|p: char| p.is_alphanumeric() || p == '\'')
        })
        .map(|(at, _)| {
            let len = text[at..]
                .find(|c: char| !(c.is_alphanumeric() || c == '\''))
                .unwrap_or(text.len() - at);
            (at, at + len)
        })
        .collect();
    words.iter().enumerate().any(|(i, &(start, end))| {
        let word = &text[start..end];
        if !(word.eq_ignore_ascii_case("lamp") || word.eq_ignore_ascii_case("lamb")) {
            return false;
        }
        let before = text[..start].trim_end();
        let opens = before.is_empty() || before.ends_with([',', '.', '!', '?', ';', ':']);
        let greeted = i > 0 && {
            let (from, to) = words[i - 1];
            ["hey", "hi", "ok", "okay", "hello"]
                .iter()
                .any(|greeting| text[from..to].eq_ignore_ascii_case(greeting))
                && text[to..start]
                    .trim_matches(|c: char| c.is_whitespace() || c == ',')
                    .is_empty()
        };
        opens || greeted
    })
}

/// Words that open a line set off and are said, never a name heard for the
/// lamp's (the reviewer-lead's HOLD on `0990f0a27`: "Tomorrow, I see the
/// dentist at 3" must keep its day): time and day words, verbs a request
/// opens with, and discourse words, English and Vietnamese, NFC lower case.
pub(crate) const NOT_A_NAME: &[&str] = &[
    // Time and day.
    "today",
    "tomorrow",
    "tonight",
    "yesterday",
    "now",
    "later",
    "soon",
    "morning",
    "afternoon",
    "evening",
    "night",
    "noon",
    "weekend",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "mai",
    "nay",
    "s\u{e1}ng",
    "tr\u{1b0}a",
    "chi\u{1ec1}u",
    "t\u{1ed1}i",
    "\u{111}\u{00ea}m",
    "h\u{f4}m",
    // Verbs a request opens with.
    "remember",
    "remind",
    "forget",
    "delete",
    "tell",
    "set",
    "turn",
    "play",
    "stop",
    "show",
    "call",
    "add",
    "look",
    "find",
    "check",
    "make",
    "put",
    "start",
    "open",
    "close",
    "read",
    "nh\u{1edb}",
    "qu\u{ea}n",
    "nh\u{1eaf}c",
    "b\u{1ead}t",
    "t\u{1eaf}t",
    "m\u{1edf}",
    "x\u{f3}a",
    "k\u{1ec3}",
    "n\u{f3}i",
    "cho",
    // Discourse words.
    "honestly",
    "seriously",
    "really",
    "first",
    "second",
    "finally",
    "besides",
    "otherwise",
    "plus",
    "though",
    "however",
    "anyway",
    "basically",
    "luckily",
    "sadly",
    "guys",
    "everyone",
    "everybody",
    "hello",
    "hi",
    "okay",
    "ok",
    "alright",
    "listen",
    "excuse",
    "wow",
    "nh\u{01b0}ng",
    "v\u{e0}",
    "r\u{1ed3}i",
    "th\u{1ebf}",
    "\u{1eeb}",
];

/// Told how the room was, and who spoke, as a line the rule has not judged
/// ended, by its request and window (`worker::Heeding::keep_unjudged`):
/// the name's line, and the line after it before it is judged.
pub type LineKept = Arc<dyn Fn(u64, (u64, u64)) + Send + Sync>;

/// The last spoken line's sound, at most [`KEPT_SAMPLES`], for a line that
/// goes on from it in the same session: one the coordinator says continues
/// it, or one begun within [`CARRY_AFTER_END`] of its end when it was not
/// answered. Let go [`KEEP_AFTER_END`] after its end, at the next start.
struct KeptSound {
    request: u64,
    session: u64,
    samples: VecDeque<i16>,
    /// When the line's first sound was read, by this process's clock.
    said_from: u64,
    /// When it ended, by the engine's clock; `None` while it goes on.
    ended: Option<Instant>,
}

/// A fixed line, in English, and what it sounds like.
type FixedClip = (&'static str, Vec<i16>);

/// The route's fixed answers ([`crate::spoken_stop::LINE`]), each rendered once in the owner's
/// language and voice and kept in memory, so one is played at
/// once, never rendered after the cut it answers ([`render_fixed`] then).
#[derive(Default)]
struct FixedClips {
    /// The [`Services::speaks_in`] they were rendered in, and each line's
    /// clip: another language or voice begins again.
    clips: Mutex<(u64, Vec<FixedClip>)>,
    rendering: AtomicBool,
    pause: ahead::Pause,
    /// The lines that failed, the longest ago first, asked for after the
    /// rest: a line the voice never says does not keep the others from it.
    failed: Mutex<Vec<&'static str>>,
}

impl FixedClips {
    /// Each of `lines` (English) not kept yet, rendered in `language`, until
    /// one fails: the rest wait with it for the first line begun after its
    /// [`ahead::Pause`].
    fn render(
        self: &Arc<Self>,
        services: &Arc<dyn Services>,
        language: Option<crate::language::Language>,
        mut lines: Vec<&'static str>,
    ) {
        let of = services.speaks_in();
        lines.retain(|line| self.kept(of, line).is_none());
        if lines.is_empty() || self.pause.on() || self.rendering.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Ok(failed) = self.failed.lock() {
            lines.sort_by_key(|line| {
                failed
                    .iter()
                    .position(|one| one == line)
                    .map_or(0, |at| at + 1)
            });
        }
        let kept = self.clone();
        let services = services.clone();
        tokio::spawn(async move {
            let count = lines.len();
            for (at, english) in lines.into_iter().enumerate() {
                if kept.kept(of, english).is_some() {
                    continue;
                }
                let clip =
                    render_line(&services, crate::language::fixed_in(language, english)).await;
                if clip.is_empty() {
                    if let Ok(mut failed) = kept.failed.lock() {
                        failed.retain(|line| *line != english);
                        failed.push(english);
                    }
                    eprintln!(
                        "pai-voice second: the fixed line \"{english}\" could not be said ahead, {} not yet asked for; trying again at the next line after {} s",
                        count - at - 1,
                        kept.pause.failed().as_secs()
                    );
                    break;
                }
                kept.pause.end();
                kept.keep(of, english, clip);
            }
            kept.rendering.store(false, Ordering::Release);
        });
    }

    /// `english`'s clip, if rendered in the language and voice `of`.
    fn kept(&self, of: u64, english: &str) -> Option<Vec<i16>> {
        let clips = self.clips.lock().ok()?;
        (clips.0 == of)
            .then_some(&clips.1)?
            .iter()
            .find(|(line, _)| *line == english)
            .map(|(_, clip)| clip.clone())
    }

    fn keep(&self, of: u64, english: &'static str, clip: Vec<i16>) {
        if let Ok(mut clips) = self.clips.lock()
            // One rendered for what is no longer spoken is not kept.
            && clips.0 <= of
        {
            if clips.0 < of {
                *clips = (of, Vec::new());
            }
            if !clips.1.iter().any(|(line, _)| *line == english) {
                clips.1.push((english, clip));
            }
        }
    }
}

/// A fixed answer's last events: its words are over, and its turn.
async fn complete_fixed(shared: &Shared, request: u64) {
    if shared
        .emit(ProviderOutput::GenerationComplete { request })
        .await
    {
        shared
            .emit(ProviderOutput::TurnComplete {
                request,
                idle: true,
            })
            .await;
    }
}

/// [`play_fixed`]'s words `line`, which the voice is asked for as `asked`: from `kept`, its clip rendered ahead,
/// else streamed from the voice, at most `most` samples. None when the
/// turn is gone; else how many samples played, and the clip when it was
/// streamed whole (for its keeper to keep). The care line (#7689) is
/// played this way too.
async fn play_words(
    shared: &Shared,
    (request, heard_at): (u64, Instant),
    (line, asked, kept, most): (&str, &str, Option<Vec<i16>>, usize),
    why: &str,
    (kept_words, own): (bool, bool),
) -> Option<(usize, Option<Vec<i16>>)> {
    if !shared
        .emit(ProviderOutput::Transcript {
            request: Some(request),
            text: line.to_owned(),
            finished: false,
        })
        .await
    {
        return None;
    }
    shared.said_piece(request, kept_words.then_some(line));
    let ahead = kept.is_some();
    let mut first = true;
    let mut play = |samples: Vec<i16>| {
        if std::mem::replace(&mut first, false) {
            eprintln!(
                "pai-voice second: request {request} first answer audio {} ms after the words were heard: its fixed line, {} ({why})",
                heard_at.elapsed().as_millis(),
                if ahead { "rendered ahead" } else { "said now" }
            );
            if own {
                shared.own_turn_began(request);
            }
        }
        ProviderOutput::Audio {
            spoken: true,
            request,
            sequence: shared.sequence.fetch_add(1, Ordering::Relaxed) + 1,
            provider_event_at_us: monotonic_us(),
            source_frames: samples.len(),
            source_offset: 0,
            samples,
        }
    };
    let mut played = 0;
    let mut whole = None;
    if let Some(clip) = kept {
        for part in clip.chunks(PACKET_SAMPLES) {
            let audio = play(part.to_vec());
            if !shared.emit(audio).await {
                return None;
            }
            shared.said_samples(request, part.len());
            shared.fixed_words_sent(request, part.len());
            played += part.len();
        }
    } else {
        let mut clip = Vec::new();
        for _ in 0..2 {
            let mut speech = shared
                .services
                .speak_for(asked.to_owned(), net::Turn { request, heard_at });
            let mut failed = false;
            while let Some(packet) = speech.next().await {
                let Ok(packet) = packet else {
                    failed = true;
                    break;
                };
                // Only EOF proves a complete clip. At the exact limit read
                // the next event, but never play or cache an excess sample.
                let remaining = most.saturating_sub(played);
                let accepted = packet.len().min(remaining);
                for part in packet[..accepted].chunks(PACKET_SAMPLES) {
                    let audio = play(part.to_vec());
                    if !shared.emit(audio).await {
                        return None;
                    }
                    shared.said_samples(request, part.len());
                    shared.fixed_words_sent(request, part.len());
                    played += part.len();
                }
                if accepted < packet.len() {
                    failed = true;
                    break;
                }
                clip.extend(packet);
            }
            if played > 0 {
                if !failed {
                    whole = Some(clip);
                }
                break;
            }
        }
    }
    if !shared.piece_over(request).await {
        return None;
    }
    if played == 0 {
        eprintln!(
            "pai-voice second: request {request}: its fixed line could not be said: the voice gave no sound for it twice ({why})"
        );
    }
    Some((played, whole))
}

impl Shared {
    /// The first sound of a line the lamp says itself, on nobody's word: the
    /// room is told the lamp spoke, though it is no answer, and that someone
    /// may reply to it.
    fn own_turn_began(&self, request: u64) {
        if let Ok(mut last) = self.answered_request.lock() {
            *last = Some(request);
        }
        room(|room| room.spoke_unasked(request, monotonic_us()));
        if let Some(did) = &self.did {
            did(Did::Spoke(monotonic_us()));
        }
    }

    /// An answer's first sound just came from the voice: the sounds made
    /// ahead that are still missing are asked for at the next line, whatever
    /// their wait ([`ahead::Pause`]), so a usage limit raised early is found
    /// at once. Never at a chat's answer, which says nothing of the voice.
    fn asks_ahead_again(&self) {
        self.fixed_clips.pause.end();
        self.care_pause.end();
    }
}

/// `text` said by the route's voice into one clip, at most
/// `DOWN_LINE_MOST_SAMPLES`; empty if the voice failed.
async fn render_line(services: &Arc<dyn Services>, text: &str) -> Vec<i16> {
    clip_of(services.speak(text.to_owned())).await
}

/// A voice's packets in one clip, at most `DOWN_LINE_MOST_SAMPLES`; empty
/// if the voice failed.
async fn clip_of(
    speech: futures_util::stream::BoxStream<'static, net::Result<Vec<i16>>>,
) -> Vec<i16> {
    clip_up_to(speech, DOWN_LINE_MOST_SAMPLES).await
}

/// [`clip_of`], at most `most` samples.
async fn clip_up_to(
    mut speech: futures_util::stream::BoxStream<'static, net::Result<Vec<i16>>>,
    most: usize,
) -> Vec<i16> {
    let mut clip = Vec::new();
    while let Some(packet) = speech.next().await {
        match packet {
            Ok(packet) => clip.extend(packet),
            Err(_) => return Vec::new(),
        }
        if clip.len() >= most {
            clip.truncate(most);
            break;
        }
    }
    clip
}

/// What a line's task is given while the line goes on: its sound, or that
/// it has gone quiet for a moment (`ProviderInput::Paused`,
/// `PAI_SECOND_EARLY_FINALIZE`).
enum LinePart {
    /// The flag distinguishes this request's input from an older carried piece.
    Sound(Vec<i16>, bool, u64),
    Pause,
}

struct Turn {
    request: u64,
    /// Open until the request's End; `None` after it.
    audio: Option<mpsc::Sender<LinePart>>,
    /// The End came marked as a short sound let through; set before the
    /// audio queue closes, read by the turn's task after.
    sound: Arc<AtomicBool>,
    /// When its first and last packets were read from the microphone.
    said: Arc<Mutex<(u64, u64)>>,
    /// What the coordinator marked it with, told beside its words.
    marks: Arc<Marks>,
    task: JoinHandle<()>,
    memory_scope: Option<crate::memory_scope::RequestScope>,
    /// `PAI_NAME_WORDS`: the rule, told when this turn is over.
    name_rule: Option<Arc<name_ruler::Ruler>>,
}

/// Whether a request was judged in a busy room (`worker::Heeding`).
pub type Busy = Arc<dyn Fn(u64) -> bool + Send + Sync>;

#[cfg(test)]
const TEST_PENDING_VERDICT: &str = "test pending verdict";

/// Whether the lamp is asleep for the night, resting through sounds, now
/// (`expression/state` names [`RESTING_THROUGH_SOUNDS`]).
pub type NightRest = Arc<dyn Fn() -> bool + Send + Sync>;

/// What a spoken line is told beside its words from the coordinator's
/// marks, as the Live route tells them (#1712, item 4 of the first
/// builder's 20:15: the second worker dropped `Called`, and told none of
/// these). A written or reminded turn has none.
#[derive(Default)]
struct Marks {
    /// The privacy generation the line began under: a listener kept for it
    /// must be of the same one ([`Kept`]).
    privacy: u64,
    /// Only the lamp's name, its call's wait run out
    /// (`ProviderInput::Called`, [`crate::provider_worker::CALLED_NOTE`]).
    called: AtomicBool,
    /// A cut-in's stop phrase, heard by the stop words while its commit
    /// waited for them ([`ProviderInput::StopWords`], #5076).
    stop_words: Mutex<Option<String>>,
    /// Begun while the lamp's answer could be heard, not only over its wait
    /// sound (`Start`'s `over_the_lamps_voice`): judged for its echo
    /// ([`Engine::holding_own_echo`]).
    over_the_lamps_voice: bool,
    /// The request whose answer it cut as it began (`Start`'s
    /// `heard_of_cut`): its echo has no end run (#8570, S6).
    cut_of: Option<u64>,
    /// When its End came, by the runtime's clock (`PAI_SECOND_NAME_CARRIES`).
    ended_at: Mutex<Option<tokio::time::Instant>>,
    /// Whether its words are back, and, when the line after it began first
    /// and waits for them, where they go ([`NameWords::Coming`]).
    words_back: Mutex<(bool, Option<tokio::sync::oneshot::Sender<Option<NameCame>>>)>,
    /// All its sound went first in the line after it, whose words hold its
    /// own ([`Engine::hear_out`]).
    in_the_next: AtomicBool,
    /// How long its sound began before its usual start by a soft start's
    /// lead (`Start`'s `soft_lead_us`, #4226): only while its window begins
    /// with its own first sound, and 0 once it is dated from sound carried
    /// before it.
    soft_lead_us: AtomicU64,
}

impl Marks {
    /// Whether its line runs on only for its words ([`Engine::hear_out`]):
    /// nobody waits for them in the next line.
    fn heard_out(&self) -> bool {
        self.words_back
            .lock()
            .is_ok_and(|back| back.1.as_ref().is_some_and(|tell| tell.is_closed()))
    }
}

/// A line's words past a "hey" or "ok" before them, any case and
/// punctuation aside, an apostrophe kept in its word ("what's", "Lamp's")
/// (`PAI_SECOND_NAME_CARRIES`).
fn past_a_greeting(text: &str) -> Vec<&str> {
    let mut words: Vec<&str> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '\u{2019}'))
        .filter(|word| !word.is_empty())
        .collect();
    if words.first().is_some_and(|first| {
        ["hey", "ok", "okay"]
            .iter()
            .any(|greeting| first.eq_ignore_ascii_case(greeting))
    }) {
        words.remove(0);
    }
    words
}

/// Whether a line's words are only the lamp's name
/// ([`net::key_terms::NAME`]), in any case and with any punctuation, with
/// "hey" or "ok" before it at most (`PAI_SECOND_NAME_CARRIES`); or the
/// name alone as the owner's language writes it ("エイランク。", #4473).
fn name_alone(text: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.alone(text);
    }
    matches!(past_a_greeting(text)[..], [word] if word.eq_ignore_ascii_case(net::key_terms::NAME))
        || crate::attention::only_the_name_as_written(text, crate::language::now())
}

#[cfg(test)]
thread_local! {
    /// The heard words each `PAI_SHORT_LINE_TEXT` journal line carried on
    /// this thread, for tests.
    pub(crate) static SHORT_LINES_JOURNALED: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

impl Shared {
    /// The owner's language now (`None`: English): every fixed line this
    /// route says itself is said in it ([`Self::fixed`], #4473).
    fn language(&self) -> Option<crate::language::Language> {
        self.language_given.unwrap_or_else(crate::language::now)
    }

    /// `english`'s clip, if it is kept as the lamp speaks now.
    fn fixed_kept(&self, english: &str) -> Option<Vec<i16>> {
        self.fixed_clips.kept(self.services.speaks_in(), english)
    }

    /// Whether `request` was judged in a busy room: by the rule's hook, or
    /// else by this process's room now, as the Live worker reads its own.
    fn busy(&self, request: u64) -> bool {
        match &self.busy {
            Some(busy) => busy(request),
            None => crate::room_told::room()
                .lock()
                .is_ok_and(|mut room| room.at(monotonic_us()) == crate::room_told::Room::Busy),
        }
    }
}
impl Drop for Turn {
    /// A turn given up stops its chat and speech at once.
    fn drop(&mut self) {
        self.memory_scope.take();
        self.task.abort();
        // `PAI_NAME_WORDS`: a turn over, stopped or given up for the next
        // takes its second read with it. Nothing of its sound is sent after
        // (Reviewer-three's P2 on #9732).
        // A turn given up while its rule waited on its read has that rule
        // finished on its own (`Ruler::turn_dropped`, #9697).
        if let Some(rule) = &self.name_rule {
            rule.turn_dropped(self.request);
        }
    }
}

/// The second route's protocol state: at most one turn at a time.
pub struct Engine {
    shared: Arc<Shared>,
    output: mpsc::Receiver<ProviderOutput>,
    /// Events the engine itself says (`Started`, refusals); before any of
    /// the turn task's, so `Started` always precedes the turn's output.
    urgent: VecDeque<ProviderOutput>,
    turn: Option<Turn>,
    retired_through: u64,
    /// The request begun last, with its session.
    begun_last: Option<(u64, u64)>,
    /// Lines over before their words were back, heard to their end for
    /// `hearing/line` alone ([`Engine::hear_out`]): at most
    /// [`HEARD_OUT_MOST`]. Let go at a stop or a privacy close.
    heard_out: Vec<Turn>,
    /// `--sounds-checked`: a short sound is answered only when heard as a
    /// short word.
    sounds_checked: bool,
    /// An answer's hand-on to memory is held until it is known how much of
    /// it was heard (`--said-as-heard`, [`crate::said_as_heard::HeldHandOn`]).
    holds_hand_on: bool,
    /// The last spoken line's sound, for a line that goes on from it
    /// ([`KeptSound`], #1712).
    kept: Option<KeptSound>,
    /// The room kept on this route when it is the lamp's only voice
    /// ([`Engine::keeping_room`]): told on the bus and kept in its file.
    room_tick: Option<Box<dyn FnMut(u64) + Send>>,
    memory: Option<(pai_turn_owner::BootId, Arc<crate::memory_scope::FaceCache>)>,
    memory_camera_allowed: bool,
    memory_camera_generation: Option<u64>,
    /// The last request admitted as a line the lamp began itself in the
    /// owner's scope (`PAI_LAMP_LINES_OWNER`, #9373).
    lamp_line: Option<u64>,
    /// The camera's and the microphone's permission and generation last
    /// installed, and what is told when they change
    /// ([`Engine::forgetting_on_privacy`]).
    privacy: Option<(bool, u64, bool, u64)>,
    on_privacy: Option<Box<dyn FnMut() + Send>>,
    /// The count of voice makes under way in this process, forwarded as
    /// it changes (`ProviderOutput::MakesUnderWay`, #7418); none with the
    /// make's one run path off ([`Engine::telling_makes_under_way`]).
    makes_under_way: Option<tokio::sync::watch::Receiver<u32>>,
}

/// The busy room as this route hears it, in this process's one room
/// (`crate::room_told::room`), as the Live worker keeps its own: a line
/// heard and ended, the rule's verdict, the lamp speaking, doing something
/// or leaving a line unanswered. Read only when this route is the lamp's
/// only voice (`worker::Heeding::as_the_only_voice`); with Gemini's worker
/// beside it, the room is that worker's, read from the bus.
fn room(change: impl FnOnce(&mut crate::room_told::RoomTold)) {
    if let Ok(mut room) = crate::room_told::room().lock() {
        change(&mut room);
    }
}

impl Engine {
    /// `system` is asked for the system message at the start of each
    /// turn's chat (character, memory note and conversation so far).
    pub fn new(services: Arc<dyn Services>) -> Self {
        Self::with_clock(services, Arc::new(Instant::now))
    }

    pub fn with_clock(services: Arc<dyn Services>, clock: Clock) -> Self {
        let (out, output) = mpsc::channel(OUTPUT_QUEUE);
        Self {
            shared: Arc::new(Shared {
                services,
                clock,
                owed: Default::default(),
                telling_owed: std::sync::Once::new(),
                said_until_us: AtomicU64::new(0),
                words_whole: AtomicU64::new(0),
                unstarted: Mutex::new((0, std::collections::VecDeque::new())),
                said: Mutex::new((0, Vec::new(), crate::not_speech::CallsLeftOut::new())),
                sequence: AtomicU64::new(0),
                out,
                opened: None,
                verdicts: None,
                decisions: None,
                exchanges: None,
                measure_stages: false,
                hearing: None,
                line_heard: None,
                line_voiced: None,
                voiced: Mutex::new(None),
                words_back: None,
                every_line: None,
                so_far: None,
                each_start: None,
                settled: None,
                asked: None,
                simple_call: false,
                says_the_limit: false,
                language_given: None,
                spoken_stop_ends: false,
                private_now: AtomicBool::new(true),
                fixed_clips: Arc::default(),
                care_pause: Arc::default(),
                heard_last: Mutex::new(None),
                lamp_said: Mutex::new((0, String::new())),
                conversation_alone: None,
                apps_by_words: None,
                busy: None,
                name_sounded: None,
                name_led: None,
                did: None,
                unfinished_words: false,
                keep_listener: false,
                may_be_called: Mutex::default(),
                name_rule: None,
                photo_asked_at: Mutex::new(None),
                own_echo: false,
                care: None,
                spare: Arc::default(),
                sent_write: Mutex::new(Vec::new()),
                write_sent_in: Mutex::new(None),
                spares: AtomicU64::new(0),
                warmed: Mutex::new(None),
                begun: Mutex::new(None),
                kept_answer: Mutex::new(None),
                kept_said: Mutex::new(None),
                kept_in_place: Mutex::new(None),
                cut_heard: Mutex::new(None),
                phrases: crate::phrases::shared(),
                marked: AtomicU64::new(u64::MAX),
                answered_request: Mutex::new(None),
                first_words: None,
                speaking: None,
                forget_sight: None,
                scope_seen: false,
                carries: None,
                skill_yes_carry: false,
                session_person: None,
                carried_saves: false,
                carried_memory: false,
                services_sight: false,
                past_silent: None,
                one_face: None,
                one_face_reads: false,
                name_one_face: false,
            }),
            output,
            urgent: VecDeque::new(),
            turn: None,
            retired_through: 0,
            begun_last: None,
            heard_out: Vec::new(),
            sounds_checked: false,
            holds_hand_on: false,
            kept: None,
            room_tick: None,
            memory: None,
            memory_camera_allowed: false,
            memory_camera_generation: None,
            lamp_line: None,
            privacy: None,
            on_privacy: None,
            makes_under_way: None,
        }
    }

    /// `forget` is told each time the camera or the microphone is closed or
    /// opened, or its privacy generation changes (a close and reopen
    /// coalesced), as the worker installs each authority: what was seen
    /// before goes then (#2305's review). Before any turn only.
    pub fn forgetting_on_privacy(mut self, forget: Box<dyn FnMut() + Send>) -> Self {
        self.on_privacy = Some(forget);
        self
    }

    /// The camera's and the microphone's permission and generation from an
    /// installed authority; a change from the last tells
    /// [`Self::forgetting_on_privacy`]'s hook.
    pub(crate) fn privacy(&mut self, now: (bool, u64, bool, u64)) {
        // The camera or the microphone not allowed: the privacy switch
        // closed, or a mute (`PAI_CUT_IN_PROMPT_LOG` stays silent).
        self.shared
            .private_now
            .store(!(now.0 && now.2), Ordering::SeqCst);
        // Lamp private: no app's live line outlasts it (`PAI_APP_MEMORY`),
        // and the bus writer sets none while it is.
        crate::app_context::set_private(!(now.0 && now.2));
        if !(now.0 && now.2) {
            crate::app_context::clear_all();
        }
        // `PAI_NAME_WORDS`: a privacy close, a mute, or any change of the
        // permission or its generation ends every second read at once, and
        // while either is not allowed no sound is kept for one.
        if let Some(rule) = &self.shared.name_rule {
            rule.privacy(
                !(now.0 && now.2),
                self.privacy.is_some_and(|was| was != now),
            );
        }
        let changed = self.privacy.replace(now).is_some_and(|was| was != now);
        // Then the sound kept for a late call goes too. Not as a turn is over:
        // a line nobody called has none left by the time it is settled.
        if (changed || !(now.0 && now.2))
            && let Ok(mut kept) = self.shared.may_be_called.lock()
        {
            kept.clear();
        }
        if changed {
            // Nor is a line over before its words were in heard to its end.
            self.heard_out.clear();
            // A write read back and waiting for its send goes too
            // (Thirteen's P2 on #5968).
            crate::services::forget_waiting();
            if let Some(forget) = self.on_privacy.as_mut() {
                forget();
            }
        }
    }

    /// Each turn's memory scope is what the eyes saw at its admission,
    /// whatever they see later.
    pub fn with_memory_scope(
        mut self,
        boot: pai_turn_owner::BootId,
        cache: Arc<crate::memory_scope::FaceCache>,
    ) -> Self {
        self.memory = Some((boot, cache));
        self
    }

    fn memory_camera(&mut self, allowed: bool, generation: u64) {
        let changed = self
            .memory_camera_generation
            .is_some_and(|old| old != generation);
        self.memory_camera_generation = Some(generation);
        if (self.memory_camera_allowed != allowed || changed)
            && let Some((_, cache)) = &self.memory
        {
            cache.invalidate();
        }
        self.memory_camera_allowed = allowed;
        if (!allowed || changed)
            && let Some(scope) = self
                .turn
                .as_ref()
                .and_then(|turn| turn.memory_scope.as_ref())
            && scope
                .lease()
                .scope()
                .is_some_and(|scope| scope.person().is_some())
        {
            scope.revoke();
        }
    }

    /// The current request's turn ended: if the lamp spoke its answer (its
    /// own first audio went, not an announcement's or a cue's), its known
    /// person is the one the lamp is talking with now, for the face cache's
    /// held gap (the short face hold). A line left unclear, judged not for
    /// the lamp, held or given up marks no one (the reviewers' P2 and P3 on
    /// #2265), nor does a request of no words left unanswered (a sound):
    /// the gap runs on from the answer before it. Called at the
    /// turn's end, so the gap is measured from the end of the answer.
    pub(crate) fn memory_answered(&self, request: u64, at: Instant) {
        let spoken = self
            .shared
            .answered_request
            .lock()
            .is_ok_and(|last| *last == Some(request));
        // A line the lamp began itself in the owner's scope (#9373) is no
        // one talking with it: it holds no one through a gap.
        if spoken
            && self.lamp_line != Some(request)
            && let (Some((_, cache)), Some(turn)) = (&self.memory, self.turn.as_ref())
            && turn.request == request
            && let Some(lease) = turn.memory_scope.as_ref().map(|scope| scope.lease())
            && let Some(scope) = lease.scope()
        {
            cache.answered(scope, at);
        }
        // `PAI_SESSION_PERSON`: the session's quiet runs from the lamp's
        // last answer in it.
        if spoken && let Some(session) = &self.shared.session_person {
            session.answered(at);
        }
    }

    /// Authority of the current admitted request, including its immutable scope.
    pub(crate) fn memory_lease(&self) -> Option<crate::memory_scope::ScopeLease> {
        self.turn
            .as_ref()?
            .memory_scope
            .as_ref()
            .map(|scope| scope.lease())
    }

    /// The owner's memory id for a line the lamp begins itself
    /// ([`crate::lamp_lines_owner::of`], `PAI_LAMP_LINES_OWNER`, #9373),
    /// only with the camera allowed to memory, as a face's scope is: `None`,
    /// the room's as before, otherwise. The thread's note of a written turn
    /// asks the same (`worker::keep_written`), so it goes with its answer.
    pub(crate) fn lamp_line_owner(&self, input: &ProviderInput) -> Option<String> {
        if !self.memory_camera_allowed {
            return None;
        }
        crate::lamp_lines_owner::of(input)
    }

    /// The memory scope a turn is admitted with: a heard line's from the
    /// face cache; an unheard one's the room's, or `lamp_line`'s (the
    /// owner's memory id, [`Self::lamp_line_owner`]) as a sticky scope.
    fn memory_scope(
        &self,
        request: u64,
        session: u64,
        heard: bool,
        lamp_line: Option<&str>,
    ) -> Option<crate::memory_scope::RequestScope> {
        self.memory.as_ref().map(|(worker, cache)| {
            // A heard line with the camera allowed, its turn told and kept
            // by its own scope (as every turn is on a lamp): admitted as
            // the room's, its keeper is decided at its end (#2807,
            // `ScopeLease::face_at_end`), armed only if the face cache was
            // cold at its start or went cold before its end plus
            // `KEEPER_WAIT` (after a restart, a privacy change, a face
            // remembered or a change of who the eyes know, for up to `COLD_FOR` with
            // no face named), and if only during the line, only for a face
            // the eyes saw in view as it began; a warm cache with no change
            // through the line arms nothing (El's P2 on #3108).
            let late = heard && self.memory_camera_allowed;
            let scope = if heard && self.memory_camera_allowed {
                let now = std::time::Instant::now();
                let scope = cache.snapshot(now);
                // With the short face hold, why the line is or isn't
                // held: counts and ms only (c0a4's run on #2449).
                if let Some(told) = cache.gap_told(now) {
                    let whose = match (scope.held(), scope.person()) {
                        (true, _) => "held by a gap",
                        (false, Some(_)) => "a known face's",
                        (false, None) => "the room's",
                    };
                    eprintln!("pai-voice second: request {request}: memory scope {whose}: {told}");
                }
                // Why a heard line is the room's when the eyes' snapshot is
                // empty, whatever the switches (the sticky plan's T0): a
                // reason, ms and counts, never a name.
                if let Some(told) = cache.room_told(now) {
                    eprintln!(
                        "pai-voice second: request {request}: memory scope the room's: {told}"
                    );
                }
                // A line held only by a gap is never journalled, whether or
                // not its exchange is filed by its scope (as every turn is on
                // a lamp): kept out as it is admitted,
                // before any of its words or its end (the reviewer's P2 on
                // #2616).
                if scope.held() {
                    crate::remember::held_by_gap(request);
                }
                scope
            } else if let Some(owner) = lamp_line {
                eprintln!(
                    "pai-voice second: request {request}: the lamp's own line, kept in the owner's scope (PAI_LAMP_LINES_OWNER)"
                );
                crate::memory_scope::ScopeSnapshot::lamp_line_of(owner)
            } else {
                crate::memory_scope::ScopeSnapshot::room()
            };
            let key = crate::memory_scope::RequestKey {
                worker: *worker,
                session,
                request,
            };
            // A guest line (#8639, `PAI_MEMORY_GUEST_MARKED`) is judged
            // only at the line's end, when the eyes saw who spoke it
            // ([`guest_seen`], the memory owner's call of 30 Nov): none at
            // admission, and none left from an earlier line of this id.
            crate::remember::guest::mark_line(request, false);
            if late {
                crate::memory_scope::RequestScope::looking_later(key, scope, cache.clone())
            } else {
                crate::memory_scope::RequestScope::new(key, scope)
            }
        })
    }

    /// A line any face other than the known person's was seen speaking
    /// through is told and kept as the room's (`PAI_SECOND_SPEAKING_FACE=on`,
    /// [`crate::speaking_faces`]): `known` is the eyes' known answer, with its
    /// face beside it. Only after [`Self::with_memory_scope`] with a scoped
    /// builder, as every lamp's is; refused otherwise (a test's).
    pub fn seeing_who_speaks(
        mut self,
        eyes: Arc<crate::speaking_faces::SpeakingFaces>,
        known: std::path::PathBuf,
    ) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.speaking = Some((eyes, known));
        self
    }

    /// A line is in a known person's scope only when their own face was
    /// seen speaking it, else the room's, at its admission and for a late
    /// look's keeper alike (`PAI_PERSON_SCOPE_SEEN=on`,
    /// `speaking_faces::not_theirs`). Without [`Self::seeing_who_speaks`]
    /// (its reader never started) no face is seen: every line the room's.
    pub fn scoping_by_sight(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.scope_seen = on;
        self
    }

    /// With [`Self::scoping_by_sight`], a known person's line narrowed to the
    /// room is also named for its reply when no face was seen speaking it,
    /// not carried, their own known face the one face in view through it
    /// (`SpeakingFaces::one_face_in_view`, the mouth not read) and no other
    /// voice heard by the one-face rule (`PAI_SECOND_NAME_ONE_FACE=on`,
    /// the memory owner's call of 5 Nov, `speaking_faces::named_one_face`).
    /// Only `ScopeLease::named_for_reply` reads it: scope, memory, keeps,
    /// forgets and yes stay the room's. Off, only
    /// `speaking_faces::named_alone` names such a line, as before.
    pub fn naming_by_one_face(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.name_one_face = on;
        self
    }

    /// With [`Self::scoping_by_sight`], a known person's line no face was
    /// seen speaking is carried as their conversation's (#4339,
    /// `PAI_CONVERSATION_CARRIES=on`, `ScopeLease::carry_conversation`)
    /// when it goes on from their last exchange within the conversation's
    /// 45 s, and the eyes, seeing through it, saw no other face: told from
    /// that conversation as it stood, never from memory's reads, keeps,
    /// forgets or a yes. Any other face, another known face seen speaking
    /// it, a quiet past 45 s, or no look through it, and it is the room's
    /// as before.
    pub fn carrying_conversations(self, on: bool) -> Self {
        // The process's own thread, read without waiting: a busy one is no
        // conversation shown, and the line the room's.
        self.carrying_conversations_by(on.then(|| -> GoingOnWith {
            Arc::new(|request: u64, asked: Option<(u64, Instant)>| {
                crate::thread::THREAD.try_lock().ok().and_then(|thread| {
                    thread.going_on_asked(request, std::time::Instant::now(), asked)
                })
            })
        }))
    }

    /// With [`Self::carrying_conversations`], while a skill's yes is awaited
    /// after its say-back (#6749 C), the line answering it is carried for
    /// the conversation's 45 s from the end of that say-back as played, not
    /// from the exchange's start (`PAI_SKILL_YES_CARRY=on`, #7148): an
    /// agent's make and its say-back outlast 45 s, and the person's unseen
    /// "Yes." 36 to 40 s after it was dropped as the room's (lamp-9adf,
    /// 15 Nov). With no face found saying it, it is read again by the
    /// short-line rule (#7422's `short_line_speakers_with_boot`): a one-word
    /// yes spans under the three looks a line needs. Everything else of the
    /// carry stays: no other face in view, their face in view through it or
    /// within [`CARRY_UNSEEN_WITHIN`] before, and another face seen saying
    /// it narrows it.
    pub fn carrying_skill_yes_from_question(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.skill_yes_carry = on;
        self
    }

    /// `PAI_SESSION_PERSON` (the memory owner's decisions of 23 Nov,
    /// [`crate::session_person`]): one session person per conversation, whose
    /// line, their face in view, another face in view does not narrow to the
    /// room unless a face not theirs is seen speaking it. Needs the memory
    /// scope's face cache ([`Self::with_memory_scope`]) and the eyes seeing
    /// who speaks ([`Self::seeing_who_speaks`]); without them it is said
    /// once and not acted on. Off, as before.
    pub fn keeping_session_person(mut self, on: bool) -> Self {
        if !on {
            return self;
        }
        let Some(cache) = self.memory.as_ref().map(|(_, cache)| cache.clone()) else {
            eprintln!(
                "pai-voice second: PAI_SESSION_PERSON is on, but not acted on: no memory scope"
            );
            return self;
        };
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        if shared.speaking.is_none() {
            eprintln!(
                "pai-voice second: PAI_SESSION_PERSON is on, but not acted on: it needs PAI_SECOND_SPEAKING_FACE and PAI_EYES_SPEAKING"
            );
            return self;
        }
        eprintln!(
            "pai-voice second: one session person per conversation: while their face is in view, another face in view does not take their line to the room; a face not theirs seen speaking a line does (PAI_SESSION_PERSON)"
        );
        shared.session_person = Some(Arc::new(crate::session_person::SessionPerson::new(cache)));
        self
    }

    /// With [`Self::carrying_conversations`], a carried line's `remember`
    /// and its journalled exchange go to the conversation's own scope, the
    /// carried person's (`PAI_CONVERSATION_CARRIED_SAVES=on`,
    /// `ScopeLease::save_carried`). Its recall, note, hits, forgets and a
    /// yes stay refused, and a line admitted held only by a face's gap
    /// saves nothing.
    pub fn saving_carried(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.carried_saves = on;
        self
    }

    /// With [`Self::carrying_conversations`], a line carried in full is read
    /// and kept as the carried person's, as a lone known face's line is
    /// (`PAI_CONVERSATION_CARRIED_MEMORY=on`, `ScopeLease::read_carried`):
    /// its recall, hits and note read their memory, and its `remember` is
    /// written in their scope at once, not held for a yes. No forget,
    /// correction, rule or yes runs on it, and it is never journalled. A
    /// line carried for a keep only stays as before. Only with
    /// [`Self::scoping_by_one_face`]'s tracker showing no other voice, their
    /// own face the one face in view through the line, and the rule having
    /// judged its voice: otherwise a carried line stays as before. Off, as
    /// before.
    pub fn reading_carried(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.carried_memory = on;
        self
    }

    /// [`Self::reading_carried`] where no voice print is taken for every
    /// rule (`hears` false, the product's `PAI_SAME_VOICE_FOR=services`):
    /// the switch still acts (the memory owner's call, 10 Nov, after lamp-3e83
    /// held "It's correct." for a seen yes on a carried line). Another voice
    /// is then told apart only by the rule's other signs and the faces, as
    /// for a lone known face's read; said once at start. Before, it stayed
    /// inactive (Jarvis's P2 on #5842).
    pub(crate) fn reading_carried_where_heard(mut self, hears: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        if shared.carried_memory && !hears {
            eprintln!(
                "pai-voice second: PAI_CONVERSATION_CARRIED_MEMORY acts with no voice print for the rules: another voice is told apart only by the rule's other signs and the faces"
            );
        }
        self
    }

    /// With `PAI_SERVICES=on`: who the eyes saw saying a known person's
    /// line is kept as it is admitted, before the chat begins, for the
    /// line's own services write (`services::seen_saying_owner`), whatever
    /// the room speaker says.
    pub fn keeping_sight_for_services(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.services_sight = on;
        self
    }

    /// With [`Self::carrying_conversations`], a silent face doesn't count
    /// (`PAI_CONVERSATION_CARRIES_PAST_SILENT=on`, #4339): a line is
    /// carried with other faces in view, so long as no face was seen
    /// speaking it, the eyes looked through it, and `another` says the
    /// conversation has shown no other voice, both as the line is heard and
    /// again once the rule has judged it (its own print against the
    /// conversation's). The rest stands: nobody else named, their exchange
    /// within 45 s, their face in view through it or within
    /// [`CARRY_UNSEEN_WITHIN`] before it. Accepted risk (the pai-memory
    /// owner, 30 Oct): a silent guest sitting by hears the person's thread
    /// on a carried line; never their saved memory.
    pub(crate) fn carrying_past_silent(mut self, another: AnotherVoice) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.past_silent = Some(another);
        self
    }

    /// [`Self::carrying_past_silent`] only where another voice can show:
    /// `keeps`, the rule keeps its sign of another person
    /// (`Heeding::keeps_line_rooms_now`), and `hears`, the same-voice check
    /// runs for this route (its printer started, the lamp's only voice, one
    /// of its switches on). Without either, `another` would never be set by
    /// a voice, so "no other voice" would always hold and a guest whose
    /// mouth isn't read would be carried (the Reviewer-lead's P2 on #4610):
    /// the carry stays as before the switch, any other face in view keeping
    /// a line the room's, said once at start with why.
    pub(crate) fn carrying_past_silent_where_heard(
        self,
        keeps: bool,
        hears: bool,
        another: AnotherVoice,
    ) -> Self {
        match past_silent_inactive(keeps, hears) {
            None => {
                eprintln!(
                    "pai-voice second: a carried line counts no silent face: no other face seen speaking it and no other voice in the conversation is enough (PAI_CONVERSATION_CARRIES_PAST_SILENT)"
                );
                self.carrying_past_silent(another)
            }
            Some(why) => {
                eprintln!(
                    "pai-voice second: PAI_CONVERSATION_CARRIES_PAST_SILENT is inactive: {why}; any other face in view keeps a line the room's"
                );
                self
            }
        }
    }

    /// With [`Self::scoping_by_sight`], a known person's line no face was
    /// seen speaking keeps for them, its reads the room's
    /// (`PAI_PERSON_SCOPE_ONE_FACE=on`, the launch testers' item 1 on
    /// #3997; option 2 of reviewer-three's P1 on #4584), when their known
    /// face was the one face the eyes saw through it
    /// (`SpeakingFaces::one_face_in_view`) and `another_voice` (the
    /// rule's record that the conversation has shown another person: a
    /// voice printed as another's, or two faces seen speaking a line, since
    /// it began) reads `false` both as the line is admitted and once it is
    /// judged. A second face, an unknown face, another voice or no face in
    /// view, and it is as before. Never a held forget's yes
    /// ([`take_held_forget`]).
    pub fn scoping_by_one_face(mut self, another_voice: Arc<AtomicBool>) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.one_face = Some(another_voice);
        self
    }

    /// With [`Self::scoping_by_one_face`], a line its rule takes is told and
    /// read as its person's, its exchange journalled in their record, and its
    /// forgets and yeses are theirs (`PAI_PERSON_SCOPE_ONE_FACE_READS=on`,
    /// #5522, `ScopeLease::read_by_one_face`). A line whose known face the
    /// eyes named late keeps its reads the room's, as they were told, but
    /// its record is theirs too
    /// (`ScopeLease::keep_for_one_face_recorded`). Off, as before.
    pub fn reading_by_one_face(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.one_face_reads = on;
        self
    }

    /// [`Self::carrying_conversations`] with `going_on` naming whose
    /// conversation is going on; none, off.
    pub(crate) fn carrying_conversations_by(mut self, going_on: Option<GoingOnWith>) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.carries = going_on;
        self
    }

    /// A held forget's yes counts only from the held person's face seen
    /// saying it (`PAI_EYES_SPEAKING=on`, #2377): `eyes` are the eyes'
    /// looks and `known` their known answer, with its face beside it. Without
    /// it, the yes runs it while their face is the one at the lamp, as
    /// #2340 did.
    pub fn confirming_forgets_by_sight(
        mut self,
        eyes: Arc<crate::speaking_faces::SpeakingFaces>,
        known: std::path::PathBuf,
    ) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.forget_sight = Some((eyes, known));
        self
    }

    /// Short sounds let through are checked (`--sounds-checked`, #800).
    pub fn checking_sounds(mut self, on: bool) -> Self {
        self.sounds_checked = on;
        self
    }

    /// With `on` (`--said-as-heard`, `PAI_SAID_AS_HEARD=on`), the worker
    /// holds each answer's hand-on to memory until it is known how much of it
    /// was heard ([`crate::said_as_heard::HeldHandOn`]).
    pub fn holding_hand_on(mut self, on: bool) -> Self {
        self.holds_hand_on = on;
        self
    }

    /// Whether answers' hand-ons to memory are held ([`Self::holding_hand_on`]).
    pub fn holds_hand_on(&self) -> bool {
        self.holds_hand_on
    }

    /// Whether a request was judged in a busy room, so a line that may
    /// follow on from the lamp is not told so there (follows on).
    /// Without it, this process's room says, as the Live worker reads its
    /// own. Before any turn only.
    pub fn judging_busy(mut self, busy: Busy) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.busy = Some(busy);
        }
        self
    }

    /// `PAI_SIMPLE_CALL` (the product owner, 27 Nov 2026): a checked short
    /// sound with a word in it, including a hesitation, is judged by the one rule
    /// ([`worker::Heeding::taking_simple_calls`]), whose window runs from the
    /// end of the lamp's last words to the line's own start. Before any turn
    /// only.
    pub fn taking_simple_calls(mut self) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.simple_call = true;
        }
        self
    }

    /// A checked sound with a word in it is answered when `asked` says the
    /// lamp has just asked something (17 October). Before any turn only.
    pub fn answering_the_lamp(mut self, asked: Asked) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.asked = Some(asked);
        }
        self
    }

    /// Whether the microphone may be listened to, and under which privacy
    /// generation, from each authority the worker installs: a kept listener
    /// goes at once when listening stops (the privacy switch, a mute) or
    /// the generation changes, before any line's sound could reach it
    /// (#1712, the first builder at 00:31).
    ///
    /// And with [`Self::keeping_a_listener_ready`], the first line's is
    /// opened here, once a generation, when listening is allowed and none
    /// is kept: the first line after the voice starts, or after listening
    /// comes back, goes to a socket already open. Each line opened the
    /// next one's, so the first had none: on lamp-4ace the first request
    /// after a start waited 753 ms for its socket, with 1,050 ms of its
    /// sound waiting (#2135, the first builder on #1722 at 01:15). It is
    /// kept [`KEPT_FOR`], as the next line's is. Outside a runtime, nothing
    /// is opened.
    pub fn listening(&self, allowed: bool, generation: u64) {
        if let Ok(mut spare) = self.shared.spare.lock()
            && spare
                .as_ref()
                .is_some_and(|kept| !allowed || kept.generation != generation)
            && let Some(kept) = spare.take()
        {
            kept.opening.abort();
        }
        if !self.shared.keep_listener {
            return;
        }
        let Ok(mut warmed) = self.shared.warmed.lock() else {
            return;
        };
        if !allowed {
            *warmed = None;
            return;
        }
        if *warmed == Some(generation) || tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        *warmed = Some(generation);
        drop(warmed);
        // Under the speech split the first line is the room's ([`keep_novas_listener`]).
        if self.shared.services.splits() {
            return;
        }
        if self.shared.spare.lock().is_ok_and(|spare| spare.is_none()) {
            keep_a_listener(&self.shared, generation);
            eprintln!(
                "pai-voice second: speech to text's socket opened before the first line (PAI_SECOND_STT_WARM)"
            );
        }
    }

    /// Speech to text's socket for the next line is opened while this one
    /// is heard and kept with `KeepAlive`, so the next line's sound goes to
    /// it from its first block (`PAI_SECOND_STT_WARM=on`, #1712, the first
    /// builder at 00:25). Each line opened its own socket as it began, and
    /// its sound waited until the socket was open, then went at once: on
    /// lamp-4ace 8 of 12 lines' words waited 0.9 to 2.3 s for Deepgram to
    /// hear the burst. A kept socket found closed is not used, and the line
    /// opens its own as before. The first line's is opened before it, as
    /// listening is allowed ([`Self::listening`], #2135). Before any turn
    /// only.
    pub fn keeping_a_listener_ready(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.keep_listener = on;
        }
        self
    }

    /// `PAI_NAME_WORDS=on` (#9697): each turn's sound is given to `rule`
    /// for a wake segment's second read, a line's own words as written are
    /// told to it, and a line waits for its segment's read before it is
    /// judged ([`name_ruler::Ruler`]). Without it, as before. Before any
    /// turn only.
    pub fn ruling_by_name_words(mut self, rule: Arc<name_ruler::Ruler>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.name_rule = Some(rule);
        }
        self
    }

    /// `PAI_SECOND_OWN_ECHO=on` ([`own_echo`], #2997): a spoken line begun
    /// over the lamp's answer or just after it, nothing but runs of the
    /// lamp's own words in its answer's order, is held as its echo; one such
    /// run at its start or end is taken out of what the model is sent. A
    /// line adding words, or begun after its words and answering its offer
    /// or question, is never held. Before any turn only.
    /// With `PAI_CARE_LINE` (#7689): a line whose words say the person
    /// might harm themselves ([`crate::care_line::said_harm`]) is told so
    /// beside it, kept out of memory, and its answer is followed by the
    /// fixed care line for the lamp's region and language.
    pub fn caring(mut self, care: Option<Arc<crate::care_line::Care>>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.care = care;
        }
        self
    }

    pub fn holding_own_echo(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.own_echo = on;
        }
        self
    }

    /// While a spoken line is heard, the coordinator is told whenever its
    /// words so far come to end on an unfinished word, or no longer do
    /// (`PAI_SECOND_UNFINISHED_WAIT=on`, `ProviderOutput::WordsEnd`,
    /// [`crate::unfinished_words`]). Before any turn only.
    pub fn telling_unfinished_words(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.unfinished_words = on;
        }
        self
    }

    /// The chat's and the voice's connections opened as the route starts,
    /// as [`Services::warm`] opens them as each line begins: the first turn
    /// after a start, a written one above all, otherwise opens them inside
    /// its first round's [`BEGIN_WITHIN`]. On lamp-29e7 an onboarding
    /// invitation 3 s after the second route started over had not begun in
    /// 3 s and ended unanswered (`no_audio_answer`, #3754). Within a Tokio
    /// runtime; no turn waits for it.
    pub fn warm_ahead(&self) {
        tokio::spawn(self.shared.services.warm());
    }

    /// The rule `heed` judges with is told, by `opened`, of a request begun
    /// in a turn a computer opened (`ProviderInput::TurnOpened`), before its
    /// words are judged. Before any turn only.
    pub fn opening(mut self, opened: Opened) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.opened = Some(opened);
        }
        self
    }

    /// A stop said over the lamp's answer ([`crate::spoken_stop`]) is
    /// answered with its one line and kept in the thread, the model not
    /// asked (`PAI_SPOKEN_STOP_ENDS`, #3985). Before any turn only.
    pub fn ending_spoken_stops(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.spoken_stop_ends = on;
        }
        self
    }

    /// Each spoken line's sound is heard by `hearing` too, as the Live
    /// worker gives it to the same-voice check. Before any turn only.
    pub fn hearing(mut self, hearing: Hearing) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.hearing = Some(hearing);
        }
        self
    }

    /// Each line the listener opened is told to `heard` once it ends, with
    /// when it was said, whatever its words turn out to be: none, a hum or
    /// a sound included (`PAI_FIRST_SECONDS_QUIET`, the ears' stream read
    /// outside every line). Before any turn only.
    pub fn telling_lines_heard(mut self, heard: LineHeard) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.line_heard = Some(heard);
        }
        self
    }

    /// Each line's speech by the coordinator's detector
    /// (`ProviderInput::Voiced`, sent only with the one simple rule) is
    /// told to `voiced` before its End. Before any turn only.
    pub fn telling_lines_voiced(mut self, voiced: LineVoiced) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.line_voiced = Some(voiced);
        }
        self
    }

    /// Each spoken line's words are told to `back` as soon as its speech to
    /// text has written them, with when it was said, before the line waits
    /// for anything or is judged (`PAI_NAME_REPEAT_NOT_A_CALL`, #3923): a
    /// line's judging can come after the next line's, which then still
    /// reads the words before it. Before any turn only.
    pub fn telling_words_back(mut self, back: WordsBack) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.words_back = Some(back);
        }
        self
    }

    /// Every spoken line's words are told to `every` by the line's own
    /// request (Brain v3's `hearing/line`). A line whose words are not back
    /// when the next one begins is heard to its end for them, and says and
    /// asks nothing ([`Engine::hear_out`]). Before any turn only.
    pub fn telling_every_line(mut self, every: EveryLine) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.every_line = Some(every);
        }
        self
    }

    /// A line's words so far are told to `so_far` while it is still being said,
    /// each time speech to text settles more of them: they stay as they are and
    /// more may follow, until [`Self::telling_every_line`] has them whole. The
    /// person's alone, as those are. Only where `pai-call` settles the lines
    /// ([`Self::settling`]). Before any turn only.
    pub fn telling_words_so_far(mut self, so_far: EveryLine) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.so_far = Some(so_far);
        }
        self
    }

    /// Each spoken request is told to `begun` as its turn begins here, so a
    /// line that never reached the engine is known to have been dropped
    /// ([`crate::hearing::begun`]). Before any turn only.
    pub fn telling_each_start(mut self, begun: Arc<dyn Fn(u64) + Send + Sync>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.each_start = Some(begun);
        }
        self
    }

    /// Each spoken line is what `pai-call` says it was, and its turn waits
    /// for that (contract 0.114, [`crate::settled::Settled`]). Before any
    /// turn only.
    pub fn settling(mut self, settled: Arc<crate::settled::Settled>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.settled = Some(settled);
        }
        self
    }

    /// The room this route keeps, told on the bus and kept in its file by
    /// `tick` at each of the worker's ticks ([`Engine::tick_room`]), when
    /// this route is the lamp's only voice (#1712: with nothing publishing
    /// `room/state`, the route judged every line in an unknown room).
    pub fn keeping_room(mut self, tick: Box<dyn FnMut(u64) + Send>) -> Self {
        self.room_tick = Some(tick);
        self
    }

    /// At each of the worker's ticks: the room told and kept, if this route
    /// keeps it.
    pub fn tick_room(&mut self, now_us: u64) {
        if let Some(tick) = self.room_tick.as_mut() {
            tick(now_us);
        }
    }

    /// What the lamp did is told to `did`: its work asked of its parts and
    /// its own turns heard, which the rule for whom it answers takes as
    /// the Live worker's does (#1712: after a hand-over and 104 s, every line
    /// was held as no conversation, where Live took a question about the
    /// work or a reply to its news). Before any turn only.
    pub fn telling_what_it_did(mut self, did: LampDid) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.did = Some(did);
        }
        self
    }

    pub fn knowing_the_name_heard(mut self, heard: NameSounded) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.name_sounded = Some(heard);
        }
        self
    }

    /// A line the rule let out only as the conversation going on is asked
    /// with `note`'s words beside it (`worker::CONVERSATION_ALONE`): this
    /// route's model reads one line of words, not who said it to whom
    /// (#1712). Asked after the request is judged, with its request. Before
    /// any turn only.
    pub fn noting_the_conversation_alone(mut self, note: NameNote) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.conversation_alone = Some(note);
        }
        self
    }

    /// A spoken line that is a running app's trigger, word for word, also
    /// after the lamp's name, is told to that app in code and asked of no
    /// model, on either route ([`app_took_the_line`]). Before any turn only.
    pub fn starting_apps_by_words(mut self, apps: crate::app_triggers::AppStart) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.apps_by_words = Some(apps);
        }
        self
    }

    /// The answer's first piece is said once `words` words have come whole,
    /// if no sentence or clause ended sooner: for a voice asked one request
    /// a piece (`PAI_SECOND_SPEECH=gemini`), whose first sound otherwise
    /// waits for the whole first sentence (#1712: through the relay, 1.89 s
    /// from the chat's first event to the first audio). Before any turn
    /// only.
    pub fn cutting_first_words(mut self, words: usize) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.first_words = Some(words);
        }
        self
    }

    /// Each judged turn's verdict is said with `told` (#1155): held back,
    /// or answered when it was judged and let out. Before any turn only.
    pub fn telling_verdicts(mut self, told: Verdicts) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.verdicts = Some(told);
        }
        self
    }

    /// Each answered turn's decision is said with `told` (`voice/decision`,
    /// #7267), with the names of the functions it called. Before any turn
    /// only.
    pub fn telling_decisions(mut self, told: Decisions) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.decisions = Some(told);
        }
        self
    }

    /// Each answered or failed turn's exchange with the model is said with
    /// `told` (`voice/exchange`, #9211): its calls in order and its stages'
    /// times; its words (the line sent, the reply, each call's arguments
    /// and result) only when pai-peek said monitor mode on as the
    /// turn's rounds were asked (`pai_ipc::monitor`). Before any turn
    /// only.
    pub fn telling_exchanges(mut self, told: Exchanges) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.exchanges = Some(told);
        }
        self
    }

    /// A line its model's usage limit left unanswered says
    /// [`DOWN_LINE_LIMIT`] (always on a lamp). Before any turn only.
    pub fn saying_the_limit(mut self) -> Self {
        let shared = Arc::get_mut(&mut self.shared);
        debug_assert!(shared.is_some(), "the limit's line is set before any turn");
        if let Some(shared) = shared {
            shared.says_the_limit = true;
        }
        self
    }

    /// The owner's language in place of the one kept now (`None`:
    /// English), for its fixed lines: a test's.
    #[cfg(test)]
    pub(crate) fn in_language(mut self, language: Option<crate::language::Language>) -> Self {
        let shared = Arc::get_mut(&mut self.shared);
        debug_assert!(shared.is_some(), "the language is set before any turn");
        if let Some(shared) = shared {
            shared.language_given = Some(language);
        }
        self
    }

    /// A loop test's own phrases, in place of the process's.
    #[cfg(test)]
    pub(crate) fn phrasing(mut self, phrases: Arc<crate::phrases::Phrases>) -> Self {
        Arc::get_mut(&mut self.shared).unwrap().phrases = phrases;
        self
    }

    /// Take one input. Must run inside a tokio runtime: a turn is a task.
    /// Input for a retired request, or for a request other than the
    /// current one, is dropped; the worker loop has checked authority.
    /// The fixed lines rendered now, as the worker starts, so the speech
    /// connection is warm (#3755). Each renders once; one that
    /// fails is tried again at the next line. In a runtime only.
    pub fn render_lines(&self) {
        self.render_fixed_answers();
    }

    /// The fixed answers switched on, rendered ahead in the owner's
    /// language, so none waits on the voice after a cut ([`FixedClips`]).
    fn render_fixed_answers(&self) {
        let shared = &self.shared;
        let lines: Vec<&'static str> = [
            (shared.spoken_stop_ends, crate::spoken_stop::LINE),
            (
                shared.spoken_stop_ends,
                crate::make_skill_local::WONT_MAKE_LINE,
            ),
            // The one-face forget's "Okay, I'll keep it." (#8185), the same
            // way: in the owner's language only from its clip.
            (
                shared.one_face_reads && shared.language().is_some(),
                crate::remember::KEPT_IT_LINE,
            ),
            (shared.says_the_limit, DOWN_LINE_LIMIT),
        ]
        .into_iter()
        .filter_map(|(on, line)| on.then_some(line))
        .collect();
        shared
            .fixed_clips
            .render(&shared.services, shared.language(), lines);
        // The care line (`PAI_CARE_LINE`), rendered ahead for the lamp's
        // region and language now, so a voice down later still says it (the
        // first builder's P2 on #7752). Rendered again the next time if not.
        if let Some(care) = &shared.care {
            let line = care.line();
            let speaks_in = shared.services.speaks_in();
            if care.clip(speaks_in, &line).is_none() && !shared.care_pause.on() {
                let (care, services) = (care.clone(), shared.services.clone());
                let pause = shared.care_pause.clone();
                tokio::spawn(async move {
                    let clip =
                        clip_up_to(services.speak(line.clone()), crate::care_line::MOST_SAMPLES)
                            .await;
                    if clip.is_empty() {
                        eprintln!(
                            "pai-voice second: the care line could not be rendered ahead; trying again at the next line after {} s",
                            pause.failed().as_secs()
                        );
                    } else {
                        care.keep_clip(speaks_in, &line, clip);
                    }
                });
            }
        }
    }

    pub fn submit(&mut self, input: ProviderInput) {
        // A line the lamp begins itself, the owner's with
        // `PAI_LAMP_LINES_OWNER` (#9373): asked before the input is taken
        // apart; `None` for every other input.
        let lamp_line = self.lamp_line_owner(&input);
        if lamp_line.is_some()
            && let ProviderInput::Written { request, .. } = &input
        {
            self.lamp_line = Some(*request);
        }
        match input {
            ProviderInput::Start {
                request,
                session,
                privacy_generation,
                continues,
                continues_cut_off,
                after_stop,
                over_the_lamps_voice,
                soft_lead_us,
                heard_of_cut,
                ..
            } => {
                // Token acquisition is the Start-processing observation boundary,
                // before other callbacks or locks can span a forget.
                // Events still queued upstream have no cache token yet.
                // An offer of seen activity is answered only in the line
                // right after it (#6543).
                crate::seen_yes::turn_began(request);
                // `PAI_SIMPLE_CALL`: an answer this line cut before any of
                // it reached the speaker was never heard. Its words count
                // for nothing: the route's own end of them comes back to
                // now, and the rule is told (#9697, 494 on gd, 12 Dec).
                if let Some(cut) = heard_of_cut.as_ref().filter(|cut| cut.samples == 0) {
                    self.shared.unheard(cut.request);
                }
                // `PAI_NAME_WORDS`: every turn before this one is over for
                // its second read, kept for a coming name or not; but a line
                // whose rule waits on its read keeps it, for its rule to
                // finish if its turn is dropped (`Ruler::turn_dropped`).
                if let Some(rule) = &self.shared.name_rule {
                    rule.retire_for_a_newer_line(request.saturating_sub(1));
                }
                if !self.begin(request, session) {
                    return;
                }
                kept_round::answer_counted(
                    &self.shared,
                    request,
                    heard_of_cut,
                    over_the_lamps_voice && !after_stop,
                );
                // The first line after a stop: what was stopped is never
                // asked again, in its place or joined to it.
                if after_stop {
                    kept_round::let_go(&self.shared);
                    // `PAI_SIMPLE_CALL`: the lamp's words ended at the stop,
                    // by now at the latest; what it says next counts from here.
                    self.shared.words_end_at_the_cut();
                    // The rule hears of it before this line is judged.
                    if let Some(did) = &self.shared.did {
                        did(Did::Stopped);
                    }
                }
                // `PAI_SIMPLE_CALL`: a line begun over the lamp's voice cut
                // it, as the coordinator cut the answer to take the line: its
                // words end here too, as at a stop.
                if over_the_lamps_voice {
                    self.shared.words_end_at_the_cut();
                }
                room(|room| {
                    room.heard(request, monotonic_us());
                    if over_the_lamps_voice {
                        room.began_over_the_lamp(request);
                    }
                });
                if let Some(hearing) = &self.shared.hearing {
                    hearing(
                        request,
                        Heard::Began {
                            over_the_lamps_voice,
                        },
                    );
                }
                // The voice's connection opened while the person speaks, not
                // by the answer's first sentence (#1712).
                tokio::spawn(self.shared.services.warm());
                // The fixed answers rendered by a person's first line too: a
                // lamp started while the relay is down has them for that
                // line (lamp-52e6, #1195's run of 21 Oct), and one that
                // failed at the start is tried again.
                self.render_fixed_answers();
                // The line before's words, when they are back.
                let last = self
                    .shared
                    .heard_last
                    .lock()
                    .ok()
                    .and_then(|mut last| last.take());
                // The last line's sound, when this one goes on from it: the
                // coordinator ends a line at a short pause, so "Lamp, …
                // what's the weather?" came as pieces of about 1.3 s, each a
                // speech-to-text stream of its own, and the piece with the
                // name got no words (#1712, the owner on lamp-4ace on 19 Oct
                // at 16:37). Its sound goes into this line's stream first, so
                // the words are heard whole; its words then are not put
                // before this one's as well.
                let now = (self.shared.clock)();
                // The piece's words, when they came back before this line
                // began.
                let words_back = |kept: &KeptSound| {
                    last.as_ref()
                        .filter(|(of, _)| *of == kept.request)
                        .map(|(_, words)| words.trim())
                };
                let carried = self.kept.take().filter(|kept| {
                    let since = kept.ended.map(|end| now.saturating_duration_since(end));
                    // Only the name cut off on its own: a piece that came
                    // back with no words, or with the lamp's name alone. One
                    // whose other words came back carries nothing (#1712,
                    // 18:56). With the next line's socket kept ready
                    // (`PAI_SECOND_STT_WARM`) the name's piece comes back as
                    // "Lamp", where a socket opened for it heard nothing
                    // (#2002's P1, the first builder at 01:23).
                    let carries = words_back(kept).is_none_or(|words| {
                        words.is_empty() || crate::attention::only_the_name(words)
                    });
                    kept.session == session
                        && kept.request < request
                        && !kept.samples.is_empty()
                        && carries
                        && since.is_none_or(|since| since <= KEEP_AFTER_END)
                        && (continues || since.is_some_and(|since| since <= CARRY_AFTER_END))
                });
                // Its words came back, and there were none: its sound has no
                // more to give than the name heard in it.
                let wordless = carried
                    .as_ref()
                    .and_then(words_back)
                    .is_some_and(str::is_empty);
                // Going on from the line before's sound or its name: an
                // agent's answer that line cut, never heard, is said by this
                // one in its place, as that line would have said it.
                if let Some(from) = &carried {
                    kept_round::answer_goes_on(&self.shared, from.request, request);
                }
                // All of that line's sound goes first in this one: its words
                // come with this one's, not on their own as well.
                if let Some(from) = &carried
                    && from.samples.len() < kept_most()
                {
                    for turn in &self.heard_out {
                        if turn.request == from.request {
                            turn.marks.in_the_next.store(true, Ordering::Release);
                        }
                    }
                }
                // What this line, or a pause or a stop before it, cut.
                if let Some(cut) = heard_of_cut.filter(|cut| cut.samples > 0)
                    && let Some(heard) = self.shared.said.lock().ok().and_then(|said| {
                        (said.0 == cut.request)
                            .then(|| crate::said_as_heard::heard_to_the_cut(&said.1, cut.samples))
                    })
                    && let Ok(mut told) = self.shared.cut_heard.lock()
                {
                    // An answer said in another line's place is told as its
                    // own line's.
                    let of = kept_round::answer_of(&self.shared, cut.request);
                    *told = Some((of, u32::try_from(heard).unwrap_or(u32::MAX)));
                }
                let (audio, heard) = mpsc::channel(AUDIO_QUEUE);
                let sound = Arc::new(AtomicBool::new(false));
                let marks = Arc::new(Marks {
                    called: AtomicBool::new(false),
                    privacy: privacy_generation,
                    stop_words: Mutex::new(None),
                    over_the_lamps_voice,
                    cut_of: heard_of_cut.map(|cut| cut.request),
                    ended_at: Mutex::new(None),
                    words_back: Mutex::default(),
                    in_the_next: AtomicBool::new(false),
                    soft_lead_us: AtomicU64::new(soft_lead_us),
                });
                let said = Arc::new(Mutex::new((0, 0)));
                self.kept = Some(match carried {
                    Some(kept) => {
                        // The name heard in the piece counts by its time. Its
                        // sound goes again unless it came back with no words:
                        // cut at a pause, "Hey Lamp, what" has more than the
                        // name in it, and its words may not be back yet.
                        let name_heard = self
                            .shared
                            .name_sounded
                            .as_ref()
                            .is_some_and(|heard| heard(kept.said_from));
                        if name_heard && wordless {
                            eprintln!(
                                "pai-voice second: request {request} goes on from request {}: the name heard in it counts; its sound is not sent again",
                                kept.request
                            );
                        } else {
                            eprintln!(
                                "pai-voice second: request {request} goes on from request {}: its {} ms of sound go first{}",
                                kept.request,
                                kept.samples.len() / 16,
                                if name_heard {
                                    ", and the name heard in it counts"
                                } else {
                                    ""
                                }
                            );
                            let _ = audio.try_send(LinePart::Sound(
                                kept.samples.iter().copied().collect(),
                                false,
                                0,
                            ));
                        }
                        // The line began with the sound carried when the
                        // name was in it: the name heard there is this
                        // line's. Sound carried with no name heard in it
                        // leaves the line dated from its own first sound,
                        // or a name said at its start reads as said seconds
                        // into it, `said_from` being when the held line
                        // began, not its last 1.5 s (#4226). A name in that
                        // sound still calls the lamp by the words it gives,
                        // and its hearing, come late, counts from up to
                        // `attention::NAME_BEFORE_US` before the line.
                        if name_heard && let Ok(mut said) = said.lock() {
                            *said = (kept.said_from, kept.said_from);
                            // Dated from the carried sound, not its own
                            // first: its soft lead no longer says where its
                            // usual start is (#4226).
                            marks.soft_lead_us.store(0, Ordering::Release);
                        }
                        KeptSound {
                            request,
                            ended: None,
                            ..kept
                        }
                    }
                    None => KeptSound {
                        request,
                        session,
                        samples: VecDeque::new(),
                        said_from: 0,
                        ended: None,
                    },
                });
                let memory_scope = self.memory_scope(request, session, true, None);
                if let Some(begun) = &self.shared.each_start {
                    begun(request);
                }
                let task = tokio::spawn(spoken(
                    self.shared.clone(),
                    (
                        SpokenTurn {
                            request,
                            session,
                            privacy_generation,
                        },
                        marks.clone(),
                        WordsOwed {
                            request,
                            every: self.shared.telling_words(),
                        },
                    ),
                    heard,
                    said.clone(),
                ));
                self.turn = Some(Turn {
                    request,
                    audio: Some(audio),
                    sound,
                    said,
                    marks,
                    task,
                    memory_scope,
                    name_rule: self.shared.name_rule.clone(),
                });
            }
            ProviderInput::Audio {
                request,
                samples,
                read_completed_at_us,
                ..
            } => {
                // No age check: replayed audio is older than live audio.
                let Some(turn) = self.turn.as_mut().filter(|turn| turn.request == request) else {
                    return;
                };
                let Some(audio) = turn.audio.as_ref() else {
                    return;
                };
                room(|room| room.hearing(monotonic_us()));
                if let Some(hearing) = &self.shared.hearing {
                    hearing(request, Heard::Samples(&samples));
                }
                // `PAI_NAME_WORDS`: the turn's sound, for a wake segment's
                // second read.
                if let Some(rule) = &self.shared.name_rule {
                    rule.sound(
                        &self.shared.services,
                        request,
                        &samples,
                        read_completed_at_us,
                    );
                }
                if let Ok(mut said) = turn.said.lock() {
                    if said.0 == 0 {
                        said.0 = read_completed_at_us;
                    }
                    said.1 = read_completed_at_us;
                }
                if let Some(kept) = self.kept.as_mut().filter(|kept| kept.request == request) {
                    if kept.said_from == 0 {
                        kept.said_from = read_completed_at_us;
                    }
                    keep_sound(&mut kept.samples, &samples, kept_most());
                }
                match audio.try_send(LinePart::Sound(samples, true, read_completed_at_us)) {
                    Ok(()) => {}
                    // The task already failed the turn itself.
                    Err(mpsc::error::TrySendError::Closed(_)) => turn.audio = None,
                    Err(mpsc::error::TrySendError::Full(_)) => {
                        crate::hearing::words_unknown(request);
                        self.turn = None;
                        self.urgent.push_back(ProviderOutput::TurnFailed {
                            request,
                            stage: FailedStage::InputOpen,
                            reason: Fault::Local,
                        });
                    }
                }
            }
            // A cut-in committed before its yield's words came, and they
            // came a stop phrase (`PAI_STOP_WORDS_COMMIT_WAITS`, #5076):
            // read by the turn's task once its own words are in, before its
            // End, which the coordinator held for them.
            ProviderInput::StopWords { request, words, .. } => {
                if self.shared.spoken_stop_ends
                    && let Some(turn) = self.turn.as_ref().filter(|turn| turn.request == request)
                    && let Ok(mut stop_words) = turn.marks.stop_words.lock()
                {
                    *stop_words = Some(words);
                }
            }
            // The line has gone quiet for a moment: its words so far are
            // asked for, the stream kept open (`PAI_SECOND_EARLY_FINALIZE`).
            // A pause that can't be queued only loses the time it saves.
            ProviderInput::Paused { request, .. } => {
                if let Some(audio) = self
                    .turn
                    .as_ref()
                    .filter(|turn| turn.request == request)
                    .and_then(|turn| turn.audio.as_ref())
                {
                    let _ = audio.try_send(LinePart::Pause);
                }
            }
            // Only the lamp's name: told with the line's words, as Gemini's
            // model is told with its End (#1712).
            ProviderInput::Called { request, .. } => {
                if let Some(turn) = self.turn.as_ref().filter(|turn| turn.request == request) {
                    turn.marks.called.store(true, Ordering::Release);
                }
            }
            // The line's speech (the same caller), before its End and
            // so before the rule judges it.
            ProviderInput::Voiced {
                request,
                blocks,
                span_ms,
                median,
                upper_tenth,
                ..
            } => {
                let line = same_caller::Voiced {
                    blocks,
                    span_ms,
                    median,
                    upper_tenth,
                };
                if let Ok(mut voiced) = self.shared.voiced.lock() {
                    *voiced = Some((request, line));
                }
                if let Some(voiced) = &self.shared.line_voiced {
                    voiced(request, line);
                }
            }
            // Begun in a computer's turn: the rule takes its line as a call,
            // as a tap's, whenever its words are judged.
            // Said by the coordinator, so no answer's words told the rule:
            // both ends of the lamp's words move on to it, never back.
            ProviderInput::LampSaid { until_us, .. } => {
                if self.shared.simple_call {
                    self.shared
                        .said_until_us
                        .fetch_max(until_us, Ordering::Relaxed);
                    if let Some(did) = &self.shared.did {
                        did(Did::OwnLine(until_us));
                    }
                }
            }
            ProviderInput::TurnOpened { request, .. } => {
                crate::hearing::opened_by_a_computer(request);
                if let Some(opened) = self.shared.opened.as_ref() {
                    opened(request);
                }
            }
            ProviderInput::End { request, sound, .. } => {
                if let Some(kept) = self.kept.as_mut().filter(|kept| kept.request == request) {
                    kept.ended = Some((self.shared.clock)());
                }
                if let Some(turn) = self.turn.as_mut().filter(|turn| turn.request == request) {
                    room(|room| {
                        if sound {
                            room.ended_as_sound(request, monotonic_us());
                        } else {
                            room.ended(request, monotonic_us());
                        }
                    });
                    turn.sound.store(sound, Ordering::Release);
                    if let Ok(mut at) = turn.marks.ended_at.lock() {
                        *at = Some(tokio::time::Instant::now());
                    }
                    // Closing the queue is the end of input for the task.
                    turn.audio = None;
                    if let Some(hearing) = &self.shared.hearing {
                        hearing(request, Heard::Ended);
                    }
                    if let Some(heard) = &self.shared.line_heard
                        && let Ok(said) = turn.said.lock()
                        && said.0 != 0
                    {
                        heard(request, *said);
                    }
                }
            }
            ProviderInput::Written {
                request,
                session,
                text,
                quoted,
                news,
                moment,
                ..
            } => {
                if !self.begin(request, session) {
                    return;
                }
                // An add-on's quoted line is never the person's: no one's
                // memory is read or written with it (#2530 part 2).
                let memory_scope = if quoted {
                    eprintln!(
                        "pai-voice second: request {request} is an add-on's quoted line: asked with no functions, kept out of memory"
                    );
                    // Its exchange never reaches the memory's journal either.
                    crate::remember::keep_out(request);
                    None
                } else {
                    self.memory_scope(request, session, false, lamp_line.as_deref())
                };
                let lease = memory_scope.as_ref().map(|scope| scope.lease());
                let shared = self.shared.clone();
                let begun = Instant::now();
                // The photo face's ask (`photo_faces::turn`), the coordinator's:
                // a yes is held for it from now ([`a_yes_held`]), known from the
                // turn alone.
                if !quoted
                    && crate::photo_faces::is_ask(&text)
                    && let Ok(mut asked) = shared.photo_asked_at.lock()
                {
                    *asked = Some(Instant::now());
                }
                let task = tokio::spawn(async move {
                    // Quoted data is said as written and never reaches the mind.
                    // Keep it out of look enrichment and resumable speech too.
                    if quoted {
                        return agent_reply::say_quote(&shared, request, &text).await;
                    }
                    // So too a line the lamp says itself (`own_line::own_line`):
                    // no person said it.
                    if let Some(words) = crate::own_line::own_words(&text) {
                        return agent_reply::say_own(&shared, request, words).await;
                    }
                    answer(
                        &shared,
                        (request, lease),
                        text,
                        Asker::Written {
                            quoted,
                            news,
                            moment,
                        },
                        Times::new(begun, shared.measure_stages),
                    )
                    .await
                });
                self.turn = Some(Turn {
                    request,
                    audio: None,
                    sound: Arc::default(),
                    said: Arc::default(),
                    marks: Arc::default(),
                    task,
                    memory_scope,
                    name_rule: self.shared.name_rule.clone(),
                });
            }
            ProviderInput::Talk {
                request,
                session,
                name,
                answers,
                ..
            } => {
                if !self.begin(request, session) {
                    return;
                }
                // The mind keeps its own talk: none of it is a line of a
                // person's for the memory here.
                crate::remember::keep_out(request);
                let shared = self.shared.clone();
                let times = Times::new(Instant::now(), shared.measure_stages);
                let task = tokio::spawn(async move {
                    agent_reply::talk(&shared, request, (name, answers), times).await;
                });
                self.turn = Some(Turn {
                    request,
                    audio: None,
                    sound: Arc::default(),
                    said: Arc::default(),
                    marks: Arc::default(),
                    task,
                    memory_scope: None,
                    name_rule: self.shared.name_rule.clone(),
                });
            }
        }
    }

    /// `led` says whether pai-name heard the name as a request's line began.
    /// Before any turn only.
    pub fn knowing_the_name_led(mut self, led: NameFired) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.name_led = Some(led);
        }
        self
    }

    /// A new turn replaces any older one. False for a retired request.
    fn begin(&mut self, request: u64, session: u64) -> bool {
        if request <= self.retired_through {
            return false;
        }
        self.cut_short(request - 1);
        self.hear_out();
        // The relay's routes this turn's chat and speech keep to its end are
        // settled now, for every turn begun, spoken, written or a reminder,
        // before it is warmed or asked (#2882, reviewer-two's P2 on #2919).
        self.shared.services.turn_begins();
        self.begun_last = Some((request, session));
        if let Ok(mut begun) = self.shared.begun.lock() {
            *begun = Some((request, session));
        }
        self.urgent.push_back(ProviderOutput::Started {
            request,
            session,
            waiting_for_barrier: false,
        });
        true
    }

    /// With `PAI_SAID_AS_HEARD=on`, the words of `cut.request`'s answer
    /// played before a line or a Stop cut it ([`crate::said_as_heard::heard`]),
    /// and how many words it sent in all. `None` when this route sent no
    /// answer for it, or a newer one since.
    pub fn said_as_heard(&self, cut: crate::said_as_heard::HeardOfCut) -> Option<(String, usize)> {
        let said = self.shared.said.lock().ok()?;
        (said.0 == cut.request && !said.1.is_empty()).then(|| {
            (
                crate::said_as_heard::heard(&said.1, cut.samples),
                crate::said_as_heard::words_in(&said.1),
            )
        })
    }

    /// Requests up to `through` are over (spoken over, completed or
    /// abandoned): their task stops and their unsent output is dropped.
    pub fn retire_through(&mut self, through: u64) {
        self.retired_through = self.retired_through.max(through);
        // `PAI_NAME_WORDS`: the retired turns' second reads end here, at
        // the retirement itself and not only when the turn is dropped: a
        // turn kept running for its coming name (`keep_a_coming_name`) is
        // never dropped here (Reviewer-three's P2 on #9732).
        // A line whose rule waits on its read keeps it, as at a newer
        // line's start; a stop retired it already (`stop_through`).
        if let Some(rule) = &self.shared.name_rule {
            rule.retire_for_a_newer_line(self.retired_through);
        }
        self.cut_short(self.retired_through);
        if self
            .turn
            .as_ref()
            .is_some_and(|turn| turn.request <= self.retired_through)
        {
            self.hear_out();
        }
        let retired = self.retired_through;
        // A retired line's output goes.
        self.urgent
            .retain(|event| output_request(event).is_none_or(|r| r > retired));
    }

    /// Requests up to `through` were stopped, not cut by a newer line: the
    /// authority holds no owner (a hand or head stop, a spoken stop, the
    /// mute, a gap, or their turn over). As [`Self::retire_through`], but
    /// the words of one still being answered are let go, not kept for the
    /// next line, and so are words cut short before and not yet taken:
    /// stopped words never come back in a later line's place or joined to
    /// it (a reviewer's P2 on the join, 22 Oct: "Lamp, play some jazz", a
    /// hand stop, then "what time is it?" was asked as one line).
    pub fn stop_through(&mut self, through: u64) {
        // `PAI_SIMPLE_CALL`: with no owner the lamp is quiet. A hand or head
        // stop, the mute or a gap cut its words now, and a turn over ended
        // them already: they end here at the latest, in the route and the
        // rule, so a later line, told of the stop or not, never starts a
        // fresh 20 s (Reviewer-three's P2 on #8892).
        self.shared.went_quiet();
        // `PAI_NAME_WORDS`: a stopped turn's second read ends here.
        if let Some(rule) = &self.shared.name_rule {
            rule.retire(through);
        }
        kept_round::let_go(&self.shared);
        // A stopped line's sound never begins the next one's.
        if let Ok(mut last) = self.shared.heard_last.lock() {
            last.take_if(|(of, _)| *of <= through);
        }
        if self
            .turn
            .as_ref()
            .is_some_and(|turn| turn.request <= through)
        {
            self.turn = None;
        }
        self.retire_through(through);
        self.heard_out.clear();
    }

    /// The turn in hand is over for the lamp: a newer one takes its place.
    /// Ended, with its words not back yet, it is kept running for those
    /// alone ([`Self::telling_every_line`]); else it is dropped.
    fn hear_out(&mut self) {
        let Some(turn) = self.turn.take() else {
            return;
        };
        if !turn.task.is_finished() {
            kept_round::rest_goes_on(&self.shared, turn.request);
        }
        // Its words go nowhere but there: nobody waits at this end.
        let (nobody, _) = tokio::sync::oneshot::channel();
        let ended = turn.marks.ended_at.lock().is_ok_and(|at| at.is_some());
        let out = ended
            && self.shared.every_line.is_some()
            && turn.marks.words_back.lock().is_ok_and(|mut back| {
                let out = !back.0;
                if out {
                    back.1 = Some(nobody);
                    // Under this lock, so before its task can be over.
                    if self.shared.settled.is_some() {
                        self.shared.overtaken.heard_out(turn.request);
                    }
                }
                out
            });
        if out {
            self.hear_out_turn(turn);
            return;
        }
        // Its words are in and it is not asked yet: awaited apart from its
        // turn, for the newer line's to ask it ([`overtaken`]). Onboarding's
        // sentence is only counted.
        if let Some(settled) = self.shared.settled.clone()
            && let Some(line) = self.shared.overtaken.apart(turn.request)
        {
            let (request, overtaken) = (turn.request, self.shared.overtaken.clone());
            if !line.words.trim().is_empty() {
                kept_round::rest_is_over(&self.shared, request);
            }
            let every = line.owed.lock().ok().and_then(|mut every| every.take());
            if let Some(every) = every {
                every(request, &line.words);
            }
            let looks = self.shared.only_looks_at(&line.words);
            tokio::spawn(async move {
                tokio::select! {
                    line = overtook(&settled, request, (line.words, line.harm), looks) => {
                        overtaken.settled(request, line);
                    }
                    () = overtaken.gone(request) => {}
                }
            });
        }
    }

    /// `turn`, whose words were still out as it was superseded, runs on for
    /// them. Its rule is finished now, as at its drop, and it holds no
    /// memory of its own.
    fn hear_out_turn(&mut self, mut turn: Turn) {
        if self.shared.every_line.is_none() || turn.task.is_finished() {
            return;
        }
        turn.memory_scope.take();
        if let Some(rule) = turn.name_rule.take() {
            rule.turn_dropped(turn.request);
        }
        self.heard_out.retain(|turn| !turn.task.is_finished());
        if self.heard_out.len() >= HEARD_OUT_MOST {
            self.heard_out.remove(0);
        }
        self.heard_out.push(turn);
    }

    /// The answers up to `through` are over: a newer line began, or their turns
    /// ended.
    fn cut_short(&self, through: u64) {
        // The agent's answer, asked already, is read on past the turn's end:
        // its words are no longer in flight, so this comes first.
        kept_round::answer_cut(&self.shared, through);
    }

    /// `PAI_MAKE_AGENT_ONE_PATH=on` (#7418): the count of voice makes
    /// under way ([`crate::make_skill_local::MakeUnderWay`]) is sent as it
    /// changes, with the bound [`crate::make_skill_agent::MAKE_WITHIN`].
    /// Off: never.
    pub fn telling_makes_under_way(mut self, on: bool) -> Self {
        self.makes_under_way = on.then(crate::make_skill_local::under_way);
        self
    }

    /// The makes under way, when their count changed since last told.
    fn makes_changed(&mut self) -> Option<ProviderOutput> {
        let makes = self.makes_under_way.as_mut()?;
        if !makes.has_changed().unwrap_or(false) {
            return None;
        }
        let count = *makes.borrow_and_update();
        Some(ProviderOutput::MakesUnderWay {
            count,
            within_ms: crate::make_skill_agent::MAKE_WITHIN.as_millis() as u64,
        })
    }

    /// The next output ready now, if any.
    pub fn try_output(&mut self) -> Option<ProviderOutput> {
        loop {
            let event = match self.urgent.pop_front() {
                Some(event) => event,
                None => match self.output.try_recv() {
                    Ok(event) => event,
                    // Nothing of a turn's waits: the makes' count, if it
                    // changed (#7418).
                    Err(_) => return self.makes_changed(),
                },
            };
            if self.current_output(&event) {
                return Some(event);
            }
        }
    }

    /// `event`, as if the engine had made it, for a test of what the worker
    /// does with its output.
    #[cfg(test)]
    pub(crate) fn queue_for_test(&mut self, event: ProviderOutput) {
        self.urgent.push_back(event);
    }

    /// The next output, waiting for it.
    #[cfg(test)]
    async fn next(&mut self) -> ProviderOutput {
        loop {
            let event = match self.urgent.pop_front() {
                Some(event) => event,
                None => self.output.recv().await.expect("the engine holds a sender"),
            };
            if self.current_output(&event) {
                return event;
            }
        }
    }

    fn current_output(&self, event: &ProviderOutput) -> bool {
        output_request(event).is_none_or(|r| r > self.retired_through)
            && match event {
                ProviderOutput::RequestedAudio {
                    request,
                    session,
                    offer,
                } => {
                    self.begun_last == Some((*request, *session))
                        && self
                            .turn
                            .as_ref()
                            .and_then(|turn| turn.memory_scope.as_ref())
                            .is_some_and(|scope| {
                                audio_scope_current(&scope.lease(), &offer.context)
                            })
                }
                _ => true,
            }
    }
}

fn audio_scope_current(
    scope: &crate::memory_scope::ScopeLease,
    context: &pai_msgs::RequestedAudioContext,
) -> bool {
    scope.is_current()
        && scope.key().request == context.request
        && scope.key().session == context.provider_session
        && crate::process::boot_text(scope.key().worker) == context.worker_boot
}

/// The request an output belongs to, as the fixture has it: failures and
/// refusals are owed even for a retired request.
pub(crate) fn output_request(event: &ProviderOutput) -> Option<u64> {
    match event {
        // Owed even for a retired request, as a failure is: an A/B scores
        // every request (#1686's follow-up).
        ProviderOutput::Ready { .. }
        | ProviderOutput::TurnFailed { .. }
        | ProviderOutput::Stages { .. }
        | ProviderOutput::InputDiscarded { .. }
        | ProviderOutput::OwnershipAssumed { .. }
        | ProviderOutput::MadeRunNow { .. }
        // The makes under way, tied to no request (#7418).
        | ProviderOutput::MakesUnderWay { .. }
        // What a line was is judged after its turn is over.
        | ProviderOutput::StopAnswered { .. }
        | ProviderOutput::AnswersOwed { .. }
        | ProviderOutput::AnswerLost { .. }
        | ProviderOutput::Ended { .. } => None,
        ProviderOutput::Started { request, .. }
        | ProviderOutput::Audio { request, .. }
        | ProviderOutput::GenerationComplete { request }
        | ProviderOutput::Interrupted { request }
        | ProviderOutput::TurnComplete { request, .. }
        | ProviderOutput::Cases { request, .. }
        | ProviderOutput::RequestedAudio { request, .. }
        | ProviderOutput::Unclear { request, .. }
        | ProviderOutput::WordsEnd { request, .. }
        | ProviderOutput::AnswerReady { request, .. }
        | ProviderOutput::NewsAnswered { request, .. }
        | ProviderOutput::OwnWordsSaid { request }
        | ProviderOutput::DownLineSaid { request }
        | ProviderOutput::Marked { request, .. }
        | ProviderOutput::Answering { request, .. }
        | ProviderOutput::OwnLine { request, .. }
        | ProviderOutput::PieceOver { request }
        | ProviderOutput::StayedQuiet { request } => Some(*request),
        ProviderOutput::Transcript { request, .. } => *request,
    }
}

pub fn fault(error: &net::Error) -> Fault {
    match error {
        net::Error::Url => Fault::Local,
        net::Error::Transport(_) => Fault::Transport,
        net::Error::Timeout(step) if step.contains("connect") => Fault::ConnectTimeout,
        net::Error::Timeout(_) => Fault::ResponseTimeout,
        net::Error::Status(401 | 403) | net::Error::KeyInvalid => Fault::Authentication,
        net::Error::Status(402) => Fault::QuotaExceeded,
        net::Error::Status(429) | net::Error::UsageLimit(_) => Fault::RateLimited,
        net::Error::Status(500..) => Fault::ServerUnavailable,
        net::Error::Status(_) => Fault::ServerRejected,
        net::Error::Protocol(_) => Fault::Protocol,
    }
}

impl Shared {
    /// False once the engine is gone; the task then just ends.
    async fn emit(&self, event: ProviderOutput) -> bool {
        // The calls of the request that failed in this process go to the
        // coordinator, which makes the turn's record, just before the
        // request's end (#8726).
        if let ProviderOutput::TurnComplete { request, .. } = &event {
            let (failed, proofs) = crate::turn_ledger::take(*request);
            if (!failed.is_empty() || !proofs.is_empty())
                && self
                    .out
                    .send(ProviderOutput::Cases {
                        request: *request,
                        failed,
                        proofs,
                    })
                    .await
                    .is_err()
            {
                return false;
            }
        }
        if let ProviderOutput::Marked { request, .. } = &event {
            self.marked.store(*request, Ordering::Relaxed);
        }
        self.out.send(event).await.is_ok()
    }

    /// The newest piece of `request`'s answer has all its sound sent, told
    /// where a phrase waits on it. False when the turn is gone.
    async fn piece_over(&self, request: u64) -> bool {
        self.marked.load(Ordering::Relaxed) != request
            || self.emit(ProviderOutput::PieceOver { request }).await
    }

    async fn fail(&self, request: u64, stage: FailedStage, error: &net::Error) {
        self.emit(ProviderOutput::TurnFailed {
            request,
            stage,
            reason: fault(error),
        })
        .await;
    }

    /// Whether a line begun at `began_us` is in the reply window: the lamp's
    /// words are still playing, or finished at most
    /// [`crate::follows_on::WITHIN_US`] before.
    fn in_the_reply_window(&self, began_us: u64) -> bool {
        let until_us = self.said_until_us.load(Ordering::Relaxed);
        until_us > 0 && began_us.saturating_sub(until_us) <= crate::follows_on::WITHIN_US
    }

    /// When `samples` more of the lamp's words sent at `now_us` will have
    /// been played, after those sent before them ([`Did::Said`]).
    fn said_through(&self, samples: usize, now_us: u64) -> u64 {
        let length_us = samples as u64 * 1_000_000 / u64::from(net::TTS_SAMPLE_RATE);
        let mut until = 0;
        let _ = self
            .said_until_us
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |before| {
                until = before.max(now_us) + length_us;
                Some(until)
            });
        until
    }

    /// A piece of `request`'s answer begins: its words. The first of a newer request's starts its record afresh.
    fn said_piece(&self, request: u64, words: Option<&str>) {
        if let Ok(mut said) = self.said.lock() {
            if said.0 != request {
                *said = (request, Vec::new(), crate::not_speech::CallsLeftOut::new());
            }
            // A call written in the answer is left out of the thread
            // (`Thread::lamp_for`), so its words are left out here too, on
            // the same text: its sound still counts (the reviewer's P3 on
            // #2145).
            let words =
                words.filter(|words| said.2.keeps(request, &format!("{} ", words.trim_start())));
            said.1.push(crate::said_as_heard::Piece {
                words: words.map(str::to_owned),
                samples: 0,
            });
        }
    }

    /// `samples` more of `request`'s newest piece sent.
    fn said_samples(&self, request: u64, samples: usize) {
        if let Ok(mut said) = self.said.lock()
            && said.0 == request
            && let Some(piece) = said.1.last_mut()
        {
            piece.samples += samples as u64;
        }
    }

    /// With `PAI_SIMPLE_CALL` ([`Engine::taking_simple_calls`]), `samples`
    /// more of a fixed line's words sent for `request` ([`play_words`]: a
    /// stop's "Okay, I'll stop there.", the care line): told to the rule as
    /// an answer's are ([`Did::Said`], when they will have been played), and
    /// kept as the end of the lamp's words here, for every time the lamp
    /// speaks the window opens (the product owner, 27 Nov 2026: "any
    /// conversation has a 20s window so reminder, proactive, chatting,
    /// etc."). Without the switch a fixed line tells the rule nothing, as
    /// before: a stop's line keeps no conversation going.
    fn fixed_words_sent(&self, request: u64, samples: usize) {
        if !self.simple_call {
            return;
        }
        let until = self.said_through(samples, monotonic_us());
        if let Some(did) = &self.did {
            did(Did::Said(request, until));
        }
    }

    /// With `PAI_SIMPLE_CALL`, a cut: a stop, or a line begun over the
    /// lamp's voice (the coordinator cuts the answer to take it). The lamp's
    /// words end here, by now at the latest, so the route's own end of them
    /// (`said_until_us`, from which [`Self::said_through`] counts the next
    /// words) is brought back to now, never moved on. What was sent ahead
    /// and never played counts for nothing, and what the lamp says next, a
    /// spoken stop's own line first, counts from the cut, never from after
    /// the cut answer's unplayed rest (the Reviewer-lead's P2 on #8892).
    /// Without the switch, as before.
    fn words_end_at_the_cut(&self) {
        if self.simple_call {
            self.said_until_us
                .fetch_min(monotonic_us(), Ordering::Relaxed);
        }
    }

    /// With `PAI_SIMPLE_CALL`, `request`'s answer cut before any of it was
    /// handed to the speaker: the route's end of the lamp's words comes back
    /// to now ([`Self::words_end_at_the_cut`]), so what is said next counts
    /// from now, not from the unplayed words' end, and the rule is told
    /// ([`Did::Unheard`]). Without the switch, as before.
    fn unheard(&self, request: u64) {
        if !self.simple_call {
            return;
        }
        self.words_end_at_the_cut();
        if let Some(did) = &self.did {
            did(Did::Unheard(request));
        }
    }
    /// With `PAI_SIMPLE_CALL`, the lamp quiet now, the authority holding no
    /// owner ([`Engine::stop_through`]): the route's end of its words comes
    /// back to now, never moved on, and the rule is told
    /// ([`Did::WentQuiet`]). Without the switch, as before.
    fn went_quiet(&self) {
        if !self.simple_call {
            return;
        }
        let now_us = monotonic_us();
        self.said_until_us.fetch_min(now_us, Ordering::Relaxed);
        if let Some(did) = &self.did {
            did(Did::WentQuiet(now_us));
        }
    }

    /// With `PAI_SIMPLE_CALL`, a stop said aloud ("never mind", "stop",
    /// "enough", [`crate::spoken_stop`]), at the stop, before its own line:
    /// the lamp's words end here ([`Self::words_end_at_the_cut`]), and the rule
    /// is told the lamp stopped ([`Did::Stopped`]), as it is told of a hand's
    /// Stop when the next line begins. Without the switch, as before: the
    /// rule hears of no stop said aloud.
    fn stop_said(&self) {
        if !self.simple_call {
            return;
        }
        self.words_end_at_the_cut();
        if let Some(did) = &self.did {
            did(Did::Stopped);
        }
    }
}

async fn say_owed_care_line(shared: &Shared, request: u64, heard_at: Instant) {
    // `PAI_CARE_LINE` (#7689): the care line owed, after whatever the
    // model said or failed to say: this care turn's, or one an earlier
    // turn owed when a cut, a stop or a newer line ended it (the P1s on
    // #7752). Not when a newer line took this turn: its answer says it.
    // Never the model's words: the line for the lamp's region and language,
    // from its clip rendered ahead when there is one.
    if let Some(care) = &shared.care
        && let Some(line) = care.owed_line(Instant::now())
        && {
            // The answer it follows is held from memory and the summary
            // too: the line says what the talk was about (the safety read's
            // P2 on #7752).
            crate::remember::keep_out(request);
            crate::care_line::hold_from_summary(request);
            true
        }
        && let Some((played, whole)) = play_words(
            shared,
            (request, heard_at),
            (
                &line,
                &line,
                care.clip(shared.services.speaks_in(), &line),
                crate::care_line::MOST_SAMPLES,
            ),
            "the care line, PAI_CARE_LINE",
            (true, false),
        )
        .await
    {
        if let Some(clip) = whole {
            care.keep_clip(shared.services.speaks_in(), &line, clip);
        }
        if played == 0 {
            eprintln!(
                "pai-voice second: request {request}: the care line could not be said: still owed to the next answer"
            );
        } else {
            care.said(&line, Instant::now());
            eprintln!("pai-voice second: request {request}: the care line followed its answer");
            let own = pai_msgs::OwnLine::Care;
            shared.emit(ProviderOutput::OwnLine { request, own }).await;
            // Its words are over again, as the answer's were: what reads
            // the lamp's words line by line ends this one too.
            let _ = shared
                .emit(ProviderOutput::Transcript {
                    request: Some(request),
                    text: String::new(),
                    finished: true,
                })
                .await;
        }
    }
}

/// The most of a line's sound kept for its re-read: 12 s at 16 kHz, a long line and its start.
pub const REREAD_MOST_SAMPLES: usize = 12 * 16_000;
/// The split's other model, for a line the one chosen couldn't open.
fn split_other(model: crate::second_config::SttModel) -> crate::second_config::SttModel {
    use crate::second_config::SttModel;
    match model {
        SttModel::Parakeet => SttModel::Nova,
        _ => SttModel::Parakeet,
    }
}

/// The model `model` as `hearing/line` names it: the split hears by these two alone.
fn heard_by_of(model: crate::second_config::SttModel) -> pai_msgs::HeardBy {
    match model {
        crate::second_config::SttModel::Parakeet => pai_msgs::HeardBy::Parakeet,
        crate::second_config::SttModel::Nova | crate::second_config::SttModel::Split => {
            pai_msgs::HeardBy::Nova
        }
    }
}

/// The longest a re-read is waited for; past it, the line's own words answer.
pub const REREAD_WITHIN: Duration = Duration::from_millis(2_500);

/// The speech split's re-read (the PM's 15:26 on #12464): a line Parakeet heard that is about
/// to be answered, so was called, read again whole by Nova from its kept `sound` (which starts
/// with the line's pre-roll). Its words without the lamp's own ([`persons_words`]), or none, and
/// then the line's own words answer: Nova
/// down, late or hearing nothing never holds the answer up past [`REREAD_WITHIN`]. Whether it
/// heard nothing or wasn't there to say is told apart ([`ReadAgain::none_heard`]).
async fn reread(
    shared: &Shared,
    request: u64,
    (sound, from_us): (&[i16], Option<u64>),
    said: &Mutex<(u64, u64)>,
    marks: &Marks,
) -> ReadAgain {
    // Kept to its limit, its end is missing: its own words are the whole line.
    if sound.is_empty() || sound.len() >= REREAD_MOST_SAMPLES {
        return ReadAgain::default();
    }
    let started = Instant::now();
    let read = async {
        // Told on `voice/stt` from here to its end, a wait run out included.
        let mut open = crate::hearing::SttOpen::reread(request, from_us);
        let read = shared.services.read_whole(request, sound.to_vec());
        let read = match read.await {
            Ok(words) => ReadAgain {
                words: persons_words(shared, request, &words, said, marks),
                none_heard: words.trim().is_empty(),
            },
            Err(error) => {
                eprintln!("pai-voice second: request {request}: not re-read by nova: {error}");
                return ReadAgain::default();
            }
        };
        if read.found() {
            open.used();
        }
        read
    };
    let read = tokio::time::timeout(REREAD_WITHIN, read)
        .await
        .unwrap_or_default();
    eprintln!(
        "pai-voice second: request {request}: re-read by nova: {} in {} ms",
        match read.found() {
            true => format!("{} words", read.words.split_whitespace().count()),
            false if read.none_heard => "no words in it, its own words answer".to_owned(),
            false => "none, its own words answer".to_owned(),
        },
        started.elapsed().as_millis()
    );
    read
}

/// Nova taking over a line that Parakeet began to hear, once the lamp is
/// called by it.
enum TakesOver {
    /// Not called, or Nova could not.
    No,
    Opening(BoxFuture<'static, net::Result<Box<dyn Listener>>>),
    Hears(Box<dyn Listener>, crate::hearing::SttOpen),
    Failed,
}

impl TakesOver {
    /// Its listener, once open; never while none is opening.
    async fn opened(&mut self) -> net::Result<Box<dyn Listener>> {
        match self {
            Self::Opening(opening) => opening.await,
            _ => std::future::pending().await,
        }
    }

    /// The listener just `opened` for `request`, sent the line `so_far`.
    fn hearing(opened: net::Result<Box<dyn Listener>>, request: u64, so_far: &[i16]) -> Self {
        let sent = opened.and_then(|listener| {
            for frame in so_far.chunks(320) {
                listener.send(frame)?;
            }
            Ok(listener)
        });
        match sent {
            Ok(listener) => {
                eprintln!(
                    "pai-voice second: request {request}: called as it is said: nova hears it, with its {} ms so far",
                    so_far.len() * 1_000 / pai_audio::CAPTURE_RATE as usize
                );
                let nova = crate::hearing::SttOpen::line(request, pai_msgs::HeardBy::Nova);
                Self::Hears(listener, nova)
            }
            Err(error) => {
                eprintln!(
                    "pai-voice second: request {request}: called as it is said, and nova could not take it over: {error}"
                );
                Self::Failed
            }
        }
    }

    /// More of the line. While Nova opens it is only kept, for as long as
    /// there is `room`: past that Nova would miss some, so it isn't Nova's.
    fn send(&mut self, samples: &[i16], room: usize) {
        let missed = match self {
            Self::Hears(listener, _) => listener.send(samples).is_err(),
            Self::Opening(_) => samples.len() > room,
            Self::No | Self::Failed => false,
        };
        if missed {
            *self = Self::Failed;
        }
    }

    /// When it took the line over: Nova's words of the whole of it, or none
    /// if it is down, late or heard nothing, waited for as a re-read is.
    /// `kept` is the line's sound, for a listener that is open only now.
    async fn finish(self, request: u64, kept: &[i16]) -> Option<ReadAgain> {
        if matches!(self, Self::No | Self::Failed) {
            return None;
        }
        let words = async {
            let hears = match self {
                Self::Opening(opening) => Self::hearing(opening.await, request, kept),
                other => other,
            };
            let Self::Hears(listener, _nova) = hears else {
                return None;
            };
            listener.finish(request).await.ok()
        };
        let words = tokio::time::timeout(REREAD_WITHIN, words).await;
        let words = words.ok().flatten();
        Some(ReadAgain {
            none_heard: words.as_ref().is_some_and(|words| words.trim().is_empty()),
            words: words.unwrap_or_default(),
        })
    }
}

/// A spoken line's turn: listen until the queue closes, then tell its words.
/// What the line was is `pai-call`'s to say.
async fn spoken(
    shared: Arc<Shared>,
    context: (SpokenTurn, Arc<Marks>, WordsOwed),
    mut heard: mpsc::Receiver<LinePart>,
    said: Arc<Mutex<(u64, u64)>>,
) {
    let (turn, marks, mut owed) = context;
    // Captured at Start-arm entry, before begin or any other callbacks:
    // neither a delayed callback nor a task first polled after forgetting
    // may adopt the new generation for this already-processing line.
    let request = turn.request;
    let begun = Instant::now();
    let conversation = shared.in_the_reply_window(monotonic_us()) || marks.over_the_lamps_voice;
    // The listener kept ready for this line, if one is, of this privacy
    // generation and in the language now, and still open; otherwise its own, opened now. One found
    // closed is dropped without a word.
    // Under the speech split the one kept is Nova's: a conversation's line takes it, and any other
    // leaves it for the next.
    let kept = (!shared.services.splits() || conversation)
        .then(|| shared.spare.lock().ok().and_then(|mut spare| spare.take()))
        .flatten();
    let kept = match kept {
        Some(kept)
            if kept.generation == marks.privacy && kept.setting == shared.services.setting() =>
        {
            match kept.opening.await {
                Ok(Ok(listener)) if listener.open() => Some(listener),
                _ => None,
            }
        }
        Some(kept) => {
            kept.opening.abort();
            None
        }
        None => None,
    };
    let from = if kept.is_some() {
        "kept ready"
    } else {
        "opened"
    };
    // The speech split (`SttModel::Split`, the PM's 15:26 on #12464): a line in a conversation
    // (begun within the reply window of the lamp's words, cutting in or over its voice) is
    // Nova's from its first sound; any other line is Parakeet's, re-read by Nova from its kept
    // sound if it is answered ([`reread`]).
    let heard_by = (shared.services.splits()).then_some(if conversation {
        crate::second_config::SttModel::Nova
    } else {
        crate::second_config::SttModel::Parakeet
    });
    let mut heard_by = heard_by;
    let connected = match (kept, heard_by) {
        (Some(listener), _) => Ok(listener),
        (None, Some(model)) => match shared.services.listen_as(model).await {
            Ok(listener) => Ok(listener),
            // One model down (rows 10 and 11 of the split's table): the line is heard by the
            // other, and nothing waits on the one missing. A line Nova couldn't open is
            // Parakeet's, re-read if answered; one Parakeet couldn't is Nova's from its start.
            Err(error) => {
                let other = split_other(model);
                eprintln!(
                    "pai-voice second: request {request}: {} could not open ({}): {} hears it",
                    model.name(),
                    error,
                    other.name()
                );
                heard_by = Some(other);
                shared.services.listen_as(other).await.map_err(|_| error)
            }
        },
        (None, None) => shared.services.listen().await,
    };
    // A Parakeet line's sound, kept for its re-read, at most `REREAD_MOST_SAMPLES`.
    let mut kept_sound: Vec<i16> = Vec::new();
    // When it began, on the microphone's clock.
    let mut kept_from_us: Option<u64> = None;
    let keep_sound = heard_by == Some(crate::second_config::SttModel::Parakeet);
    // Nova's own too, for a call no words come of.
    let split = heard_by.is_some();
    let mut reading = split.then(|| ReadingOwed {
        shared: shared.clone(),
        request,
        told: false,
        novas: false,
        none_heard: false,
    });
    let mut listener = match connected {
        Ok(listener) => listener,
        Err(error) => {
            shared
                .stages(request, &Times::new(begun, shared.measure_stages))
                .await;
            crate::hearing::words_unknown(request);
            if marks.heard_out() {
                return;
            }
            return shared.fail(request, FailedStage::InputOpen, &error).await;
        }
    };
    // Which model hears it, on its final `hearing/line` (`sound.heard_by`).
    // And on `voice/stt`, while it is open.
    let stt_open = heard_by.map(|model| {
        let model = heard_by_of(model);
        crate::hearing::heard_by(request, model);
        crate::hearing::SttOpen::line(request, model)
    });
    // How long the line's sound waited for it, in its 10 ms blocks.
    eprintln!(
        "pai-voice second: request {request}: speech to text {from} in {} ms, {} ms of the line's sound waiting",
        begun.elapsed().as_millis(),
        heard.len() * 10
    );
    // And the next line's, opened while this one is heard.
    if shared.keep_listener && (heard_by.is_none() || conversation) {
        keep_a_listener(&shared, marks.privacy);
    }
    // Whether the words so far end unfinished, told to the coordinator as
    // it changes, while the line is heard (`PAI_SECOND_UNFINISHED_WAIT`).
    // Also taken for a cut-in's words on the way (`interim`), with
    // `PAI_SPOKEN_STOP_ENDS`.
    let mut words_said =
        if shared.unfinished_words || (marks.over_the_lamps_voice && shared.spoken_stop_ends) {
            listener.said()
        } else {
            None
        };
    let mut told_unfinished = None;
    // Every result's words for this line, in order, a result that only
    // grows the one before it standing in its place ([`add_line_words`]):
    // speech to text sends each result's own words, one segment at a time,
    // so a line whose finals all come back empty is judged on all of them,
    // never its last segment alone ([`answer_on_the_way`], Heron's P2 on
    // #6992). Like `interim`, only while `words_said` is taken: for a line in
    // the clear, with `PAI_SECOND_UNFINISHED_WAIT` alone.
    let mut line_words: Vec<String> = Vec::new();
    // The line's words as the say-trigger rule reads them (#10046): like
    // `line_words`, but a result after one that was not final stands in its
    // place, since each of a segment's results gives the whole segment so
    // far and may change its first words ("Win I", then "When I say
    // ocean,"). Whether each was final comes beside it (`said_finals`); a
    // listener that does not tell is taken as final.
    let mut said_finals = if shared.unfinished_words && words_said.is_some() {
        listener.said_finals()
    } else {
        None
    };
    let mut say_words: Vec<String> = Vec::new();
    let mut say_open = false;
    let mut words_heard = OwnWords::default();
    // What speech to text has settled of the line so far, a segment each.
    let mut settled_words: Vec<String> = Vec::new();
    // Whether a line is `pai-call`'s to judge, so an older one may wait.
    let settles_here = shared.settled.is_some();
    let mut listened = if settles_here {
        listener.listened()
    } else {
        None
    };
    // An answer waits to be said, or was cut by this sound.
    let mut answer_waits = false;
    let mut told_ready = None;
    let ahead = async {
        if kept_round::cut_in_part(&shared, request).is_none() {
            shared.services.answer_waits().await;
        }
    };
    let mut ahead = Box::pin(ahead);
    // Called while it is still being said, a line of Parakeet's is Nova's from
    // there: with all of it so far, and the rest as it comes.
    let settled = shared.settled.clone().filter(|_| keep_sound);
    let mut called = Box::pin(async move {
        match settled {
            Some(settled) => settled.called(request).await,
            None => std::future::pending().await,
        }
    });
    let mut takes_over = TakesOver::No;
    loop {
        // This sound has no words of its own: the coordinator ends it, and the
        // answer is said, or the mind says what comes now.
        // Speech to text listens behind the person, so it is told how far:
        // while they speak on, the sound goes on, and it is told again.
        if answer_waits
            && let Some(listened_us) = words_heard.none_through()
            && told_ready.is_none_or(|told| listened_us > told)
        {
            if told_ready.is_none() {
                eprintln!(
                    "pai-voice second: request {request}: a sound with no words so far, and an answer waits or was cut by it: the sound ends once all its speech is listened to"
                );
            }
            told_ready = Some(listened_us);
            shared
                .emit(ProviderOutput::AnswerReady {
                    request,
                    ready: true,
                    listened_us,
                })
                .await;
        }
        tokio::select! {
            () = &mut ahead, if !answer_waits => answer_waits = true,
            // Not one whose start is no longer kept: Nova would miss it.
            () = &mut called, if matches!(takes_over, TakesOver::No)
                && kept_sound.len() < REREAD_MOST_SAMPLES =>
            {
                takes_over = TakesOver::Opening(
                    shared.services.listen_as(crate::second_config::SttModel::Nova),
                );
            }
            opened = takes_over.opened() => {
                takes_over = TakesOver::hearing(opened, request, &kept_sound);
            }
            Some(mut result) = next_listened(&mut listened) => {
                let settled = result.settled.take();
                words_heard.listened(result);
                if let Some(words) = settled {
                    settled_words.push(words);
                    // The end of the request before it, sent again as this
                    // one's beginning, is not words of its own.
                    if let Some(so_far) = &shared.so_far
                        && !words_heard.only_carried()
                    {
                        // As the whole words are made below.
                        let words = settled_words.join(" ");
                        let words = if shared.unfinished_words {
                            crate::unfinished_words::without_fillers(&words)
                        } else {
                            words
                        };
                        let words = persons_words(&shared, request, &words, &said, &marks);
                        if !words.trim().is_empty() {
                            so_far(request, &words);
                        }
                    }
                }
            }
            Some(words) = next_said(&mut words_said) => {
                if !words.trim().is_empty() {
                    add_line_words(&mut line_words, &words);
                }
                if shared.unfinished_words {
                    // The line's words so far, not this segment's alone: a
                    // pause of 300 ms or more starts a new segment, and the
                    // say-trigger rule reads the line's start (#10046,
                    // Reviewer-lead's P2-1 on #10316). The last word is
                    // this result's either way.
                    let finished = said_finals
                        .as_mut()
                        .and_then(|finals| finals.try_recv().ok())
                        .is_none_or(|(finished, _)| finished);
                    add_result(&mut say_words, &mut say_open, &words, finished);
                    let unfinished = crate::unfinished_words::trailing(&say_words.join(" "));
                    if unfinished != told_unfinished {
                        told_unfinished = unfinished;
                        shared.emit(ProviderOutput::WordsEnd { request, unfinished }).await;
                    }
                }
            }
            part = heard.recv() => match part {
                None => break,
                Some(LinePart::Sound(samples, fresh, read_completed_at_us)) => {
                    if fresh {
                        words_heard.sent(samples.len(), read_completed_at_us);
                    } else {
                        words_heard.carried(samples.len());
                    }
                    if let Err(error) = listener.send(&samples) {
                        shared.stages(request, &Times::new(begun, shared.measure_stages)).await;
                        crate::hearing::words_unknown(request);
                        if marks.heard_out() {
                            return;
                        }
                        return shared.fail(request, FailedStage::InputOpen, &error).await;
                    }
                    if split {
                        if kept_sound.is_empty() && read_completed_at_us != 0 {
                            let length_us = samples.len() as u64 * 1_000_000
                                / u64::from(pai_audio::CAPTURE_RATE);
                            kept_from_us = read_completed_at_us.checked_sub(length_us);
                        }
                        let room = REREAD_MOST_SAMPLES.saturating_sub(kept_sound.len());
                        kept_sound.extend_from_slice(&samples[..samples.len().min(room)]);
                        takes_over.send(&samples, room);
                    }
                }
                // Only time is lost if it can't go: the End asks anyway.
                Some(LinePart::Pause) => {
                    if listener.flush().is_ok() {
                        eprintln!("pai-voice second: request {request}: a pause: its words so far are asked for");
                    }
                }
            },
        }
    }
    drop(ahead);
    let finishing = Instant::now();
    let times = Times::new(finishing, shared.measure_stages);
    let finish = async move {
        let finished = listener.finish(request).await;
        drop(stt_open);
        finished
    };
    let (finished, novas) = tokio::join!(finish, takes_over.finish(request, &kept_sound));
    // Called as it was said, its words are Nova's: nothing is left to read
    // again. With none of Nova's, Parakeet's stand, and it isn't asked twice.
    let novas_own = heard_by == Some(crate::second_config::SttModel::Nova)
        && finished
            .as_ref()
            .is_ok_and(|words| !words.trim().is_empty());
    let keep_sound = keep_sound && novas.is_none();
    let none_heard = novas.as_ref().is_some_and(|novas| novas.none_heard);
    let novas = novas.filter(ReadAgain::found).map(|novas| novas.words);
    if let Some(reading) = &mut reading {
        reading.novas = novas_own || novas.is_some();
        reading.none_heard = none_heard;
    }
    let finished = match novas {
        Some(words) => {
            crate::hearing::heard_by(request, pai_msgs::HeardBy::Nova);
            Ok(words)
        }
        None => finished,
    };
    if shared.measure_stages
        && finished.is_ok()
        && let Ok(mut marks) = times.lock()
    {
        marks.stt_final_ready_us = Some(monotonic_us());
    }
    // The service's fillers were asked for the end's judgement alone
    // (`PAI_SECOND_UNFINISHED_WAIT`, #3126): nothing after it reads them.
    let finished = if shared.unfinished_words {
        finished.map(|words| crate::unfinished_words::without_fillers(&words))
    } else {
        finished
    };
    // The words that came while the final ones were asked for.
    while let Some(words) = words_said.as_mut().and_then(|said| said.try_recv().ok()) {
        if shared.unfinished_words {
            let finished = said_finals
                .as_mut()
                .and_then(|finals| finals.try_recv().ok())
                .is_none_or(|(finished, _)| finished);
            add_result(&mut say_words, &mut say_open, &words, finished);
        }
        if !words.trim().is_empty() {
            add_line_words(&mut line_words, &words);
        }
    }
    while let Some(result) = listened.as_mut().and_then(|all| all.try_recv().ok()) {
        words_heard.listened(result);
    }
    // The end of the request before it, sent again as this one's beginning, is
    // not words of its own: that request has been asked.
    let finished = if words_heard.only_carried()
        && finished
            .as_ref()
            .is_ok_and(|words| !words.trim().is_empty() || !line_words.is_empty())
    {
        eprintln!(
            "pai-voice second: request {request}: its only words are the end of the request before it, which is asked already: taken as no words"
        );
        line_words.clear();
        say_words.clear();
        Ok(String::new())
    } else {
        finished
    };
    // Its final words came back empty, though speech to text had words for it
    // on the way: those are what was heard, whoever they were for, which is
    // `pai-call`'s to say (contract 0.114). Judged here by the name alone, 13
    // lines it had said were for the lamp lost their words (hear-m2 on #12831,
    // 24 Dec).
    let finished = match finished {
        Ok(words) if settles_here && words.trim().is_empty() => {
            let on_the_way = if say_words.is_empty() {
                line_words.join(" ")
            } else {
                say_words.join(" ")
            };
            let on_the_way = crate::unfinished_words::without_fillers(&on_the_way);
            if !on_the_way.trim().is_empty() {
                crate::hearing::early(request);
                eprintln!(
                    "pai-voice second: request {request}: its final words came back empty; its {} words on the way are told as its own",
                    on_the_way.split_whitespace().count()
                );
            }
            Ok(on_the_way)
        }
        finished => finished,
    };
    // A line that cuts in is Nova's; where Nova couldn't open, Parakeet heard it, which misses a
    // faint "stop". So none found by it alone is not known to be none.
    if keep_sound
        && finished.as_ref().is_ok_and(|words| words.trim().is_empty())
        && kept_round::cut_in_part(&shared, request).is_some()
    {
        crate::hearing::words_unknown(request);
    }
    // Told as none when the turn is over ([`WordsOwed`]): not a line with none.
    if finished.is_err() {
        crate::hearing::words_unknown(request);
    }
    if let Some(listened_us) = told_ready
        && !finished.as_ref().is_ok_and(|words| words.trim().is_empty())
    {
        shared
            .emit(ProviderOutput::AnswerReady {
                request,
                ready: false,
                listened_us,
            })
            .await;
    }
    // A newer line may have begun by now: the turn is that one's, and this one
    // only tells what was heard.
    let heard_out = marks.words_back.lock().ok().is_some_and(|mut back| {
        back.0 = true;
        back.1.take().is_some()
    });
    let text = match finished {
        Ok(text) => {
            reached(&times, |times| &mut times.words);
            eprintln!(
                "pai-voice second: request {request} heard {} words, the last {} ms after the line ended",
                text.split_whitespace().count(),
                finishing.elapsed().as_millis()
            );
            text
        }
        Err(error) => {
            eprintln!("pai-voice second: request {request} speech to text failed: {error}");
            crate::turn_ledger::failed_by(
                request,
                pai_msgs::doctor::CallKind::Stt,
                &error,
                finishing.elapsed(),
            );
            if heard_out {
                return;
            }
            shared.stages(request, &times).await;
            return shared
                .fail(request, FailedStage::AwaitingResponse, &error)
                .await;
        }
    };
    // All its sound went first in the line after it, whose words hold its own:
    // told with that line's, and never twice.
    if heard_out && marks.in_the_next.load(Ordering::Acquire) {
        eprintln!(
            "pai-voice second: request {request}: its words are the next line's, which began with its sound"
        );
        return;
    }
    // A cut-in's words that were there as it took the turn, its final ones
    // empty.
    let stop_words = marks
        .stop_words
        .lock()
        .ok()
        .and_then(|mut words| words.take());
    let words = stop_words
        .as_deref()
        .filter(|_| text.trim().is_empty())
        .unwrap_or(&text);
    let told = persons_words(&shared, request, words, &said, &marks);
    let none = told.trim().is_empty();
    // Known before it is told, so that the mind says what comes now for the
    // sound that cut its answer, and for no other.
    if none && kept_round::cut_in_part(&shared, request).is_some() {
        crate::hearing::cut_answer(request);
    } else if !none {
        kept_round::rest_is_over(&shared, request);
    }
    // For the line after it, which may go on from this one's sound.
    if let Ok(mut last) = shared.heard_last.lock()
        && last.as_ref().is_none_or(|(of, _)| *of < request)
    {
        *last = Some((request, told.clone()));
    }
    if !none && let Ok(mut thread) = crate::thread::THREAD.lock() {
        thread.line_heard(request, std::time::Instant::now());
    }
    if harm_said(&shared, &told) {
        care_marked(&shared, request, false);
    }
    owed.tell(&told);
    if let Some(reading) = &mut reading {
        reading.line_told(&told);
    }
    // Its words are out, and the turn is over: it answers nothing and holds
    // nothing. What the line was is `pai-call`'s to say, and what is said to it
    // has a turn of its own.
    let kept = (keep_sound || (split && none)).then_some((kept_sound, kept_from_us));
    shared.once_judged(LineOver {
        request,
        words: told,
        reading,
        kept,
        said,
        marks: marks.clone(),
    });
    if heard_out {
        return;
    }
    if none {
        room(|room| room.ended_as_sound(request, monotonic_us()));
    }
    let transcript = ProviderOutput::Transcript {
        request: None,
        text,
        finished: true,
    };
    if shared.emit(transcript).await && shared.stages(request, &times).await {
        shared
            .emit(ProviderOutput::TurnComplete {
                request,
                idle: true,
            })
            .await;
    }
}

/// `request`'s words are a care turn's: they are kept from memory and from the
/// conversation's summary. `asks`: a person asks for the care line again.
fn care_marked(shared: &Shared, request: u64, asks: bool) {
    if let Some(care) = &shared.care {
        care.mark(Instant::now(), asks);
        care.turn(request);
        crate::remember::keep_out(request);
        crate::care_line::hold_from_summary(request);
    }
}

/// How long a listener kept for the next line is kept: a conversation's
/// lines come seconds apart, and after this the lamp keeps nothing open
/// (#1712, the first builder at 00:31: "at most a few minutes").
pub const KEPT_FOR: Duration = Duration::from_secs(180);

/// A write's send under way in `request`'s turn (#5853): its call, when it
/// began, its attempt id ([`send_attempt_in_context`]) and the route's answer once it
/// came. Every try of a request is kept, up to a batch's
/// [`net::MOST_CALLS`], refusals let go first, so a later try (the gate's
/// refusal of a write already sent) never hides the one that went (Third's
/// and Second's HOLDs on #5863); the newest [`SENDS_KEPT`] requests'. Kept
/// by [`sending`] until
/// the turn carries the round ([`carry_round`]), a turn given it ends
/// ([`sent_given_over`]) or its words are let go, so every newer line that
/// cuts the words while the send is still awaited finds what it did: the
/// cut turn never finished the round that would have carried it.
struct SentWrite {
    request: u64,
}

/// The sends kept in [`Shared::sent_write`] dropped: `request`'s only, or
/// any with `None`.
fn drop_sent_write(shared: &Shared, request: Option<u64>) {
    if let Ok(mut sent) = shared.sent_write.lock() {
        sent.retain(|sent| request.is_some_and(|request| sent.request != request));
    }
}

/// Whether the lamp waits now on a person's answer that this line may be:
/// a task read back for its yes, a write's read-back, or a skill's say-back. Such a line is the lamp's to read as the
/// answer it is, never an app's trigger (#7736).
fn lamp_awaits_an_answer(request: u64) -> bool {
    let now = Instant::now();
    crate::agent_tasks::awaits_yes(now)
        || crate::services::awaits_an_answer()
        || crate::skill_write_yes::answer_awaited(request, now)
}

/// Whether no app may be started by `request`'s line: one let in only as the
/// conversation going on (another person's or the TV's words must not start
/// the owner's app), one said while the lamp waits on an answer, or a care
/// turn (#7689 part 2).
fn no_app_may_take(shared: &Shared, request: u64) -> bool {
    shared
        .conversation_alone
        .as_ref()
        .and_then(|note| note(request))
        == Some(worker::CONVERSATION_ALONE)
        || lamp_awaits_an_answer(request)
        || shared
            .care
            .as_ref()
            .is_some_and(|care| care.is_turn(request))
}

/// Whether `request`'s spoken line, `said`, is a running app's trigger
/// ([`crate::app_triggers::said`]) and that app took it: it speaks for
/// itself, so nothing else answers. An app that doesn't take it within
/// [`crate::app_triggers::HOLD`] leaves the line to be answered as any other.
async fn app_took_the_line(shared: &Shared, request: u64, said: &str) -> bool {
    let Some(apps) = shared.apps_by_words.clone() else {
        return false;
    };
    let named = shared.name_led.as_ref().is_some_and(|led| led(request));
    let line = past_the_name_heard_as(said, named).unwrap_or(said);
    let Some((app, trigger)) = crate::app_triggers::said(line, &apps.0.running()) else {
        return false;
    };
    if no_app_may_take(shared, request) {
        eprintln!(
            "pai-voice second: request {request}: says {app}'s trigger, not told to it: the line is not plainly for the lamp, an answer is awaited, or it is a care turn"
        );
        return false;
    }
    let told = app.clone();
    // Blocking up to the hold, so off the runtime's thread.
    let took = tokio::task::spawn_blocking(move || apps.0.take(request, &told, &trigger))
        .await
        .unwrap_or(false);
    eprintln!(
        "pai-voice second: request {request}: says {app}'s trigger: {}",
        if took {
            "the app took the line and speaks for itself"
        } else {
            "the app did not take it, so the line is answered"
        }
    );
    took
}

fn sent_given_over(shared: &Shared, request: u64) {
    let given = shared
        .write_sent_in
        .lock()
        .ok()
        .and_then(|mut sent_in| sent_in.take_if(|(of, _, _)| *of == request));
    if let Some((_, origin, _)) = given {
        drop_sent_write(shared, Some(origin));
    }
}

/// Opens a listener for the next line under privacy `generation` and keeps
/// it, in place of any kept before, at most [`KEPT_FOR`]: a lamp nobody
/// talks to keeps nothing open ([`Engine::keeping_a_listener_ready`]). Under
/// the speech split it is Nova's, for a line in the conversation going on.
fn keep_a_listener(shared: &Shared, generation: u64) {
    let setting = shared.services.setting();
    let opening = if shared.services.splits() {
        (shared.services).listen_as(crate::second_config::SttModel::Nova)
    } else {
        shared.services.listen()
    };
    let number = shared.spares.fetch_add(1, Ordering::Relaxed) + 1;
    if let Ok(mut spare) = shared.spare.lock()
        && let Some(old) = spare.replace(Kept {
            number,
            generation,
            setting,
            opening: tokio::spawn(opening),
        })
    {
        old.opening.abort();
    }
    let expiring = Arc::downgrade(&shared.spare);
    tokio::spawn(async move {
        tokio::time::sleep(KEPT_FOR).await;
        if let Some(spare) = expiring.upgrade()
            && let Ok(mut spare) = spare.lock()
            && spare.as_ref().is_some_and(|kept| kept.number == number)
            && let Some(kept) = spare.take()
        {
            kept.opening.abort();
        }
    });
}

/// Under the speech split the lamp has begun to speak, so a line begun from now until its reply
/// window ends is Nova's ([`Shared::in_the_reply_window`]): its listener is opened now. Opened as the
/// line begins, the line's first second goes out in one burst, and one of 1 to 2.5 s waited 0.9 s for
/// its last words where it waits 0.3 s in real time (hear-m2 on #12831, 25 Dec 2026).
fn keep_novas_listener(shared: &Shared) {
    if !shared.keep_listener || !shared.services.splits() {
        return;
    }
    let listening = shared.warmed.lock().ok().and_then(|warmed| *warmed);
    if let Some(generation) = listening
        && shared.spare.lock().is_ok_and(|spare| spare.is_none())
    {
        keep_a_listener(shared, generation);
    }
}

/// A listener opening, or open, for the next line
/// ([`Engine::keeping_a_listener_ready`]): which one it is, the privacy
/// generation and the language ([`Services::setting`]) it was opened under,
/// and its connection.
struct Kept {
    number: u64,
    generation: u64,
    setting: u64,
    opening: JoinHandle<net::Result<Box<dyn Listener>>>,
}

/// Where the worker reads [`Engine::carrying_the_name`]: `on`, and nothing
/// else.
pub const NAME_CARRIES_ENVIRONMENT: &str = "PAI_SECOND_NAME_CARRIES";

/// Where the worker reads [`Engine::journaling_short_lines`]: `on`, and
/// nothing else.
pub const SHORT_LINE_TEXT_ENVIRONMENT: &str = "PAI_SHORT_LINE_TEXT";

/// Where the worker reads whether, right after a start, a line's room not
/// yet known only for want of history is taken as quiet for a join when the
/// ears show it is ([`worker::Heeding::showing_the_first_seconds_quiet`]):
/// `on`, and nothing else.
pub const FIRST_SECONDS_QUIET_ENVIRONMENT: &str = "PAI_FIRST_SECONDS_QUIET";

/// Where the worker reads [`Engine::holding_own_echo`] (#2997): `on`, and
/// nothing else.
pub const OWN_ECHO_ENVIRONMENT: &str = "PAI_SECOND_OWN_ECHO";

/// A word as [`shared_words`] matches it: its letters and digits, lower case.
fn word_key(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// [`own_echo::judge`] for `request`'s words `heard`: when its line began
/// (`said`, the microphone's read time of its first packet), over the lamp's
/// voice or not, and the lamp's latest answer so far, as
/// [`tell_whose_words`] counts it, with when its words sent would have
/// played to their end.
fn own_echo_of(
    shared: &Shared,
    request: u64,
    heard: &str,
    said: &Mutex<(u64, u64)>,
    marks: &Marks,
) -> own_echo::Echo {
    against_the_lamps_answer(shared, request, heard, said, marks, own_echo::judge)
}

/// `request`'s words `heard` without the lamp's own among them, for the
/// hearing ([`EveryLine`]): none when they are only its own heard back. As
/// the turn itself judges them later, on the line's own words alone: those
/// joined from another line are that line's.
fn persons_words(
    shared: &Shared,
    request: u64,
    heard: &str,
    said: &Mutex<(u64, u64)>,
    marks: &Marks,
) -> String {
    let now = std::time::Instant::now();
    // Both asked, so an expired clash is let go here.
    let yes = crate::skill_write_yes::awaited(now);
    if (crate::made_clash::awaited(now) || yes)
        && own_yes_echo_of(shared, request, heard, said, marks).is_some()
    {
        return String::new();
    }
    if !shared.own_echo {
        return heard.to_owned();
    }
    match own_echo_of(shared, request, heard, said, marks) {
        own_echo::Echo::Held(_) => String::new(),
        own_echo::Echo::Stripped(kept, _) => kept,
        _ => heard.to_owned(),
    }
}

/// `judge` on `request`'s line `heard` and the lamp's latest answer so far,
/// with when its words sent would have played to their end.
fn against_the_lamps_answer<R>(
    shared: &Shared,
    request: u64,
    heard: &str,
    said: &Mutex<(u64, u64)>,
    marks: &Marks,
    judge: impl FnOnce(&own_echo::Line<'_>, Option<&own_echo::Said<'_>>) -> R,
) -> R {
    let began_us = said.lock().map_or(0, |said| said.0);
    let answer = shared.lamp_said.lock().ok().map(|said| said.clone());
    let until_us = shared.said_until_us.load(Ordering::Relaxed);
    let cut_it = answer
        .as_ref()
        .is_some_and(|(of, _)| marks.cut_of == Some(*of));
    judge(
        &own_echo::Line {
            request,
            heard,
            began_us,
            over_the_lamps_voice: marks.over_the_lamps_voice,
            called: marks.called.load(Ordering::Acquire),
            cut_it,
        },
        answer
            .as_ref()
            .map(|(of, words)| own_echo::Said {
                request: *of,
                words,
                until_us,
                read_back: crate::services::reads_back_in(*of),
            })
            .as_ref(),
    )
}

/// [`own_echo::yes_echo`] for `request`'s words `heard`, as
/// [`own_echo_of`] judges them: the journal's line when held.
fn own_yes_echo_of(
    shared: &Shared,
    request: u64,
    heard: &str,
    said: &Mutex<(u64, u64)>,
    marks: &Marks,
) -> Option<String> {
    let began_us = said.lock().map_or(0, |said| said.0);
    let answer = shared.lamp_said.lock().ok().map(|said| said.clone());
    let until_us = shared.said_until_us.load(Ordering::Relaxed);
    own_echo::yes_echo(
        &own_echo::Line {
            request,
            heard,
            began_us,
            over_the_lamps_voice: marks.over_the_lamps_voice,
            called: marks.called.load(Ordering::Acquire),
            // `yes_echo` holds by its own rules, never by an end run.
            cut_it: false,
        },
        answer
            .as_ref()
            .map(|(of, words)| own_echo::Said {
                request: *of,
                words,
                until_us,
                // `yes_echo` judges a made skill's say-back by its own
                // rules; a service read-back's hold is `judge`'s alone.
                read_back: false,
            })
            .as_ref(),
    )
}

fn plain_words(words: &str) -> String {
    words
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Adds one result's `words` to the line's (`line`), in order, in the place of
/// the one before it when that was not final (`open`): each of a segment's
/// results gives the whole segment so far.
fn add_result(line: &mut Vec<String>, open: &mut bool, words: &str, finished: bool) {
    if words.trim().is_empty() {
        return;
    }
    if *open {
        line.pop();
    }
    add_line_words(line, words);
    *open = !finished;
}

/// Adds one result's `words` to the line's (`line`), in order. A result
/// whose words begin with all of the last one's (an interim growing, or its
/// final) stands in its place, so a segment is kept once; any other result
/// is its own segment, added after. A revision that changes earlier words
/// is kept beside them: more words, never fewer, so never more of an answer
/// than was said (#6840, Heron's P2 on #6992).
fn add_line_words(line: &mut Vec<String>, words: &str) {
    if words.trim().is_empty() {
        return;
    }
    let grows = line.last().is_some_and(|last| {
        let last = plain_words(last);
        let words = plain_words(words);
        let last: Vec<&str> = last.split_whitespace().collect();
        let words: Vec<&str> = words.split_whitespace().collect();
        words.starts_with(&last)
    });
    if grows {
        line.pop();
    }
    line.push(words.to_owned());
}

/// The next result's words while the line is heard; pending once there are
/// none to come.
async fn next_said(said: &mut Option<mpsc::UnboundedReceiver<String>>) -> Option<String> {
    let Some(receiver) = said.as_mut() else {
        return std::future::pending().await;
    };
    match receiver.recv().await {
        Some(words) => Some(words),
        None => {
            *said = None;
            std::future::pending().await
        }
    }
}

/// Whether an open line has words of its own, by where in its sound speech to
/// text hears them. A line may begin with sound of the line before it, sent
/// again: words there are that line's.
#[derive(Default)]
struct OwnWords {
    /// The sound sent again at its beginning, in samples.
    carried: usize,
    /// Its own sound sent so far: where each piece ends, in samples from its
    /// beginning, and when that was read from the microphone.
    sent: Vec<(usize, u64)>,
    /// How far speech to text has listened, in seconds.
    through: Option<f64>,
    /// Whether a word began in its own sound.
    any: bool,
    /// Whether a word began in the sound sent again.
    before: bool,
}

impl OwnWords {
    fn carried(&mut self, samples: usize) {
        self.carried += samples;
    }

    fn sent(&mut self, samples: usize, read_us: u64) {
        let before = self.sent.last().map_or(0, |(end, _)| *end);
        self.sent.push((before + samples, read_us));
    }

    fn own_from(&self) -> f64 {
        self.carried as f64 / f64::from(pai_audio::CAPTURE_RATE)
    }

    fn listened(&mut self, result: net::Listened) {
        self.through = Some(self.through.unwrap_or(0.0).max(result.through));
        if let Some(at) = result.word_at {
            if at < self.own_from() {
                self.before = true;
            } else {
                self.any = true;
            }
        }
    }

    /// Its own sound has been listened to, and has no word so far.
    fn none_so_far(&self) -> bool {
        !self.any
            && self
                .through
                .is_some_and(|through| through > self.own_from())
    }

    /// With no word so far in its own sound, when the newest of it that was
    /// listened to was read: of what came after, nothing is known yet.
    fn none_through(&self) -> Option<u64> {
        if !self.none_so_far() {
            return None;
        }
        let through = (self.through? * f64::from(pai_audio::CAPTURE_RATE)).round() as usize;
        let own = through.saturating_sub(self.carried);
        let whole = self.sent.partition_point(|(end, _)| *end <= own);
        let (_, read_us) = self.sent.get(whole.checked_sub(1)?)?;
        Some(*read_us)
    }

    /// Every word heard in it is of the sound sent again.
    fn only_carried(&self) -> bool {
        self.before && !self.any
    }
}

async fn next_listened(
    listened: &mut Option<mpsc::UnboundedReceiver<net::Listened>>,
) -> Option<net::Listened> {
    let Some(receiver) = listened.as_mut() else {
        return std::future::pending().await;
    };
    match receiver.recv().await {
        Some(result) => Some(result),
        None => {
            *listened = None;
            std::future::pending().await
        }
    }
}

/// Who asked the turn's chat, which sets what it may do.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asker {
    /// A person spoke: the wait's sound and the down line may be heard, and
    /// a tool runs as heard.
    Spoken,
    /// The lamp wrote it (a hello, a "Sorry?", a skill's say); with `quoted`, an add-on's
    /// line, asked with no functions and running none (#2530 part 2); with
    /// `news`, a finished task's news (`ProviderInput::Written`'s `news`),
    /// whose first round waits [`WRITTEN_NEWS_BEGIN_WITHIN`] (#10162); with
    /// `moment`, a skill's own note marked so (#10683), framed as a moment
    /// and offered `stay_quiet`.
    Written {
        quoted: bool,
        news: bool,
        moment: bool,
    },
}

/// A request's times for [`ProviderOutput::Stages`], from `from` (a spoken
/// request's line end as this route got it, a written one's start).
struct Times {
    from: Instant,
    stt_final_ready_us: Option<u64>,
    wire: Option<stage_clocks::Wire>,
    words: Option<u64>,
    chat: Option<u64>,
    audio: Option<u64>,
}

impl Times {
    fn new(from: Instant, measure: bool) -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self {
            from,
            stt_final_ready_us: None,
            wire: measure.then(stage_clocks::Wire::default),
            words: None,
            chat: None,
            audio: None,
        }))
    }
}

/// Mark the stage `pick` chooses as reached now, if it was not yet.
fn reached(times: &Mutex<Times>, pick: impl FnOnce(&mut Times) -> &mut Option<u64>) {
    if let Ok(mut times) = times.lock() {
        let ms = u64::try_from(times.from.elapsed().as_millis()).unwrap_or(u64::MAX);
        pick(&mut times).get_or_insert(ms);
    }
}

impl Shared {
    /// The request's times, before its last event.
    async fn stages(&self, request: u64, times: &Mutex<Times>) -> bool {
        let Some(stages) = times.lock().ok().map(|times| ProviderOutput::Stages {
            request,
            words_ms: times.words,
            cue_ms: None,
            chat_ms: times.chat,
            audio_ms: times.audio,
            provider_clocks: times
                .wire
                .as_ref()
                .and_then(stage_clocks::Wire::snapshot)
                .map(|mut wire| {
                    wire.stt_final_ready_us = times.stt_final_ready_us;
                    wire
                }),
        }) else {
            return true;
        };
        self.emit(stages).await
    }
}

/// A fault's category as a decision's error code (`voice/decision`,
/// #7267): `rate_limited`, `transport`, …; never server text.
fn fault_code(fault: &Fault) -> String {
    serde_json::to_value(fault)
        .ok()
        .and_then(|value| value["category"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "fault".to_owned())
}

/// What such a call is told instead of running ([`ONE_FACE_REFUSED`]).
pub(crate) const ONE_FACE_FORGET: &str =
    "Nothing was forgotten or changed. Say it again when only you are in front of me.";

/// How an answer stopped short.
enum Stop {
    /// The Policy held one of the turn's calls (#1984): nothing more is
    /// said. It ends as a silent turn; the Policy, which held it, is told
    /// no other verdict.
    Held,
    Failed(Fault),
    /// The engine is gone.
    Gone,
}

/// A spoken piece's journal line once all its audio went to the speaker
/// (#8615 item 3): its place in the answer and its audio's length, so a
/// row tells the reply's gaps from its pieces.
fn piece_audio_line(request: u64, piece: usize, samples: usize) -> String {
    format!(
        "pai-voice second: request {request} piece {piece} handed to the speaker: {} ms of audio",
        samples as u64 * 1_000 / u64::from(net::TTS_SAMPLE_RATE)
    )
}

/// The mind's answer to `said`, spoken, and the turn's last events.
async fn answer(
    shared: &Shared,
    context: (u64, Option<crate::memory_scope::ScopeLease>),
    said: String,
    asked: Asker,
    times: Arc<Mutex<Times>>,
) {
    // An app's own trigger, said word for word, is the app's: the mind isn't
    // asked. Never on a line whose lease was taken back since: the mind's
    // answer drops such a line, so it starts nothing either.
    let may_act = context.1.as_ref().is_none_or(|lease| lease.is_current());
    if asked == Asker::Spoken && may_act && app_took_the_line(shared, context.0, &said).await {
        let (request, _) = context;
        if shared.stages(request, &times).await {
            shared
                .emit(ProviderOutput::TurnComplete {
                    request,
                    idle: true,
                })
                .await;
        }
        return;
    }
    agent_reply::answer(shared, context, said, asked, times).await;
}

/// An answer's bounded audio queue, delivery accounting,
/// privacy-aware monitoring and end-of-turn events.
struct Playback<'a> {
    shared: &'a Shared,
    request: u64,
    asked: Asker,
    heard_at: Instant,
    began: Instant,
    times: &'a Mutex<Times>,
    spoke: &'a AtomicBool,
    answered: &'a AtomicBool,
    first_reply_ms: &'a Mutex<Option<u32>>,
}

impl Playback<'_> {
    async fn say(&self, mut queued: mpsc::Receiver<(String, Packets)>) -> Result<String, Stop> {
        let Self {
            shared,
            request,
            asked,
            heard_at,
            began,
            times,
            spoke,
            answered,
            first_reply_ms,
        } = *self;
        let mut after = false;
        // The answer's words, for a holding answer's check.
        let mut whole = String::new();
        // A piece the voice could not start (`services::UNSAID`,
        // #4338): said with the next piece, as one, so no sentence of the
        // answer is silently dropped.
        let mut carried: Option<String> = None;
        // The answer's pieces handed to the speaker, for their journal line.
        let mut pieces_said = 0;
        while let Some((text, packets)) = queued.recv().await {
            if let Ok(mut unstarted) = shared.unstarted.lock()
                && unstarted.0 == request
            {
                unstarted.1.pop_front();
            }
            // Its words, kept for a piece said with the next (#4338).
            let own = text.clone();
            shared.said_piece(request, Some(text.as_str()));
            whole.push_str(&text);
            after = true;
            let words = ProviderOutput::Transcript {
                request: Some(request),
                text,
                finished: false,
            };
            if !shared.emit(words).await {
                return Err(Stop::Gone);
            }
            // After a piece not said, this one is said with it, in order
            // (#4338): its own speech, already started, is let go. The two
            // go to the voice as the lamp's words, without the speech tags
            // (`PAI_SECOND_SPEECH_TAGS`) the pieces were given apart.
            let (piece, mut packets) = match carried.take() {
                Some(unsaid) => {
                    let joined = format!("{unsaid}{own}");
                    eprintln!(
                        "pai-voice second: request {request}: the piece not said goes with the next one, as one piece ({} words)",
                        joined.split_whitespace().count()
                    );
                    let speech = shared
                        .services
                        .speak_for(joined.clone(), net::Turn { request, heard_at });
                    (joined, speech)
                }
                None => (
                    own,
                    futures_util::stream::unfold(packets, |mut packets| async move {
                        packets.recv().await.map(|packet| (packet, packets))
                    })
                    .boxed(),
                ),
            };
            let mut played = false;
            let mut piece_samples = 0;
            while let Some(packet) = packets.next().await {
                let samples = match packet {
                    // Not started, and none of it played: kept for the
                    // next piece (#4338).
                    Err(error) if services::unsaid(&error) && !played => {
                        eprintln!(
                            "pai-voice second: request {request}: a piece of the answer could not be started; it is said with the next piece"
                        );
                        carried = Some(piece);
                        break;
                    }
                    packet => packet.map_err(|error| Stop::Failed(fault(&error)))?,
                };
                played = true;
                piece_samples += samples.len();
                for part in samples.chunks(PACKET_SAMPLES) {
                    let audio = ProviderOutput::Audio {
                        spoken: true,
                        request,
                        sequence: shared.sequence.fetch_add(1, Ordering::Relaxed) + 1,
                        provider_event_at_us: monotonic_us(),
                        source_frames: part.len(),
                        source_offset: 0,
                        samples: part.to_vec(),
                    };
                    if !shared.emit(audio).await {
                        return Err(Stop::Gone);
                    }
                    shared.said_samples(request, part.len());
                    spoke.store(true, Ordering::Relaxed);
                    if !answered.swap(true, Ordering::Relaxed) {
                        if let Ok(mut last) = shared.answered_request.lock() {
                            *last = Some(request);
                        }
                        // An answer to someone, or the lamp's own turn or a
                        // reminder, which is no answer.
                        room(|room| {
                            if asked == Asker::Spoken {
                                room.spoke(request, monotonic_us());
                            } else {
                                room.spoke_unasked(request, monotonic_us());
                            }
                        });
                        // Its own turn heard: news someone may reply to.
                        if asked != Asker::Spoken
                            && let Some(did) = &shared.did
                        {
                            did(Did::Spoke(monotonic_us()));
                        }
                        shared.asks_ahead_again();
                        keep_novas_listener(shared);
                        reached(times, |times| &mut times.audio);
                        let first_ms = began.elapsed().as_millis();
                        eprintln!(
                            "pai-voice second: request {request} first answer audio {first_ms} ms after the words were heard"
                        );
                        if let Ok(mut first) = first_reply_ms.lock() {
                            *first = Some(u32::try_from(first_ms).unwrap_or(u32::MAX));
                        }
                        if asked == Asker::Spoken {
                            worker::name_sounded(request);
                        }
                    }
                }
                // Each packet's words, as long as it plays, after the one
                // before it or from now.
                // Also kept for the echo's tail (`PAI_SECOND_OWN_ECHO`).
                // And for a stop said just after it (`PAI_SPOKEN_STOP_ENDS`).
                if shared.did.is_some() || shared.own_echo || shared.spoken_stop_ends {
                    let until = shared.said_through(samples.len(), monotonic_us());
                    if let Some(did) = &shared.did {
                        did(Did::Said(request, until));
                    }
                    // Where a skill's yes is carried from (#7148).
                    if shared.skill_yes_carry {
                        crate::skill_write_yes::played_until(request, until);
                    }
                }
            }
            if !shared.piece_over(request).await {
                return Err(Stop::Gone);
            }
            if played {
                pieces_said += 1;
                eprintln!("{}", piece_audio_line(request, pieces_said, piece_samples));
            }
        }
        // The answer's last piece could not be started: nothing came
        // after it to say it with (#4338).
        if carried.is_some() {
            eprintln!(
                "pai-voice second: request {request}: the answer's last piece could not be started and was not said"
            );
        }
        // The lamp's words for the turn are over, said as the Live route
        // says its own are over: a last piece, empty and finished. Without
        // it, what reads the lamp's words line by line (the session's
        // records, `voice/said`) never had a line from this route (the
        // first builder, 19 Oct, lamp-4ace).
        if after {
            let done = ProviderOutput::Transcript {
                request: Some(request),
                text: String::new(),
                finished: true,
            };
            if !shared.emit(done).await {
                return Err(Stop::Gone);
            }
        }
        Ok(whole)
    }
}

async fn report_reply(
    playback: &Playback<'_>,
    ended: &Result<((), String), Stop>,
    sent: Option<pai_msgs::ExchangeWords>,
) {
    let Playback {
        shared,
        request,
        heard_at,
        times,
        first_reply_ms,
        ..
    } = *playback;
    if !matches!(ended, Err(Stop::Gone)) {
        say_owed_care_line(shared, request, heard_at).await;
    }
    // The turn's decision (`voice/decision`, #7267): answered, once the mind
    // finished; or failed, with the fault's category. With its first answer audio's time and the line
    // it goes on from, when known.
    if let Some(told) = shared.decisions.as_ref() {
        let decision = match ended {
            Err(Stop::Failed(fault)) => {
                Some(pai_msgs::VoiceDecision::failed(request, &fault_code(fault)))
            }
            Ok(_) => Some(pai_msgs::VoiceDecision::answered(request, [])),
            _ => None,
        };
        if let Some(mut decision) = decision {
            decision.first_reply_ms = first_reply_ms.lock().ok().and_then(|first| *first);
            told(decision);
        }
    }
    // The turn's exchange with the model (`voice/exchange`, #9211), once a
    // turn the lamp answered or that failed on its way, as its decision
    // is: its stages' times, its words if they were kept. A line
    // held has none, so its words go nowhere; only an answered
    // turn's words may (the first builder's condition 3 on #9211).
    if let Some(told) = shared.exchanges.as_ref() {
        let answered_here = ended.is_ok();
        let failed = matches!(ended, Err(Stop::Failed(_)));
        if answered_here || failed {
            let (words_ms, chat_first_ms, first_answer_audio_ms) = times
                .lock()
                .ok()
                .map(|times| (times.words, times.chat, times.audio))
                .unwrap_or_default();
            // Its words only with the line's own kept: pai-peek was in
            // monitor mode when the turn began.
            let reply = ended
                .as_ref()
                .ok()
                .filter(|_| sent.is_some())
                .map(|(_, whole)| pai_msgs::ExchangeWords::of(whole));
            told(
                pai_msgs::VoiceExchange {
                    request,
                    calls: Vec::new(),
                    words_ms,
                    cue_ms: None,
                    chat_first_ms,
                    first_answer_audio_ms,
                    sent,
                    reply,
                },
                answered_here,
            );
        }
    }
}

async fn finish_reply(playback: &Playback<'_>, ended: Result<((), String), Stop>) {
    let Playback {
        shared,
        request,
        asked,
        times,
        spoke,
        answered,
        ..
    } = *playback;
    // The voice's line on the turn's pieces (#1712).
    shared.services.spoken(request);
    let last = match ended {
        Ok(_) => {
            if !shared
                .emit(ProviderOutput::GenerationComplete { request })
                .await
            {
                return;
            }
            ProviderOutput::TurnComplete {
                request,
                idle: true,
            }
        }
        Err(Stop::Held) => ProviderOutput::TurnComplete {
            request,
            idle: true,
        },
        Err(Stop::Failed(reason)) => ProviderOutput::TurnFailed {
            request,
            stage: if spoke.load(Ordering::Relaxed) {
                FailedStage::Responding
            } else {
                FailedStage::AwaitingResponse
            },
            reason,
        },
        Err(Stop::Gone) => return,
    };
    sent_given_over(shared, request);
    // A spoken line the turn ended without answering: the mind left it alone.
    if asked == Asker::Spoken
        && matches!(last, ProviderOutput::TurnComplete { .. })
        && !answered.load(Ordering::Relaxed)
    {
        room(|room| {
            room.unanswered(request, monotonic_us());
        });
    }
    if !shared.stages(request, times).await {
        return;
    }
    shared.emit(last).await;
}
type Packets = mpsc::Receiver<net::Result<Vec<i16>>>;

/// Speech of `text` downloading into its own queue, in the turn's set so
/// that it stops with the turn.
fn start_speech(
    shared: &Shared,
    speech: &mut JoinSet<()>,
    text: String,
    turn: net::Turn,
) -> Packets {
    let (packets, queued) = mpsc::channel(SENTENCE_PACKETS);
    let mut stream = shared.services.speak_for(text, turn);
    speech.spawn(async move {
        while let Some(packet) = stream.next().await {
            let failed = packet.is_err();
            if packets.send(packet).await.is_err() || failed {
                break;
            }
        }
    });
    queued
}
