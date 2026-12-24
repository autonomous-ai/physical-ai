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
//! is asked; words it holds end the turn unanswered (#1014). With
//! [`Engine::doing_though_held`] (`PAI_REPORTS=on`), a held line whose
//! words name reports ([`crate::attention::HELD_ASKED_WORDS`]) is still
//! asked once, told only the functions done though a line's answer is held
//! ([`crate::attention::DONE_THOUGH_HELD`]), as the Live route's model
//! hears every line: those calls are done, and nothing of it is said.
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
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc,
    task::{JoinHandle, JoinSet},
};

mod after_forget;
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

/// Tests: the status a turn keeps of a `make_skill` call answered as queued
/// (`PAI_MAKE_QUEUE`, #7679), as `after_forget::status` keeps it.
#[cfg(test)]
pub(crate) fn queued_make_status_for_test() -> serde_json::Value {
    after_forget::status(
        crate::made_skill::MAKE,
        &crate::make_queue::queued_told(1, "q1", "gold price"),
    )
}

mod kept_round;
pub mod limit_local;
pub mod link;
mod mind_ask;
pub mod name_rule;
pub mod name_ruler;
pub mod name_words;
pub mod net;
mod overtaken;
mod own_echo;
pub mod probe;
pub mod same_caller;
mod services;
pub mod speech_tags;
mod stage_clocks;
mod usage_limit;
pub mod wordless_call;
pub mod worker;

pub use mind_ask::AgentLine;
pub use services::{Listener, Net, Services};

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::whole_turn_engine;

/// Said once before the first answer after a quiet spell, so the person
/// knows the different voice is the lamp's. Never said when this route is
/// the lamp's only voice ([`Engine::announcing`]).
pub const ANNOUNCEMENT: &str = "My voice sounds a little different just now.";
/// What the lamp says when that round has no words either: never silence
/// after the person waited through every round.
pub(crate) const UNFINISHED_LINE: &str = "Sorry, I couldn't finish that. Could you ask me again?";
/// A turn's first chat round that has not begun (no word, no call) this
/// long after it was asked, which is as soon as speech to text gave the
/// words, is given up and the turn ends unanswered: an answer said 12 s
/// after the question is worse than none (lamp-4ace on 2026-10-16: first
/// events 1.6 to 20.5 s). A round after a tool ran is not bounded: what was
/// done has to be said, or the person asks again and it is done twice
/// (Second on #1049).
pub const BEGIN_WITHIN: Duration = Duration::from_secs(3);
/// With the wait's sound (#8615 item 2, a customer: "speech
/// pauses at random"): a spoken turn that has said a lead-in and asked a
/// further chat round (its calls running, or a round asked), and whose
/// next audio has not begun this long after the lead-in's audio ended,
/// makes the wait sound once, whether or not that round's words came
/// (row-8646: words in time, first audio 1.3 s late): never twice in a
/// reply, never over a newer line, never right after another wait sound.
/// On 70 journals of 24-25 Nov, 113 of
/// 122 sentence boundaries had no gap; those of 300 ms or more were nearly
/// all such a round (7 cases, p50 1.4 s, p90 4.0 s), each of its waits
/// under [`CUE_AFTER`].
pub const GAP_CUE_AFTER: Duration = Duration::from_secs(1);
/// A spoken turn with a wait clip allows 7 s after the scheduled cue
/// (#10046), or 8.5 s from the words with [`CUE_AFTER`], in every region.
pub const BEGIN_WITHIN_AFTER_CUE: Duration = Duration::from_secs(7);
/// Mainland China allows a slower first event when no cue is available (#6414).
pub const CN_BEGIN_WITHIN: Duration = Duration::from_secs(5);
/// Where the voice reads the region the backend places the lamp in (#6414):
/// the file pai-cloud keeps in its state folder from the ping's reply,
/// `CN` or empty. Unset: [`REGION_FILE`].
pub const REGION_FILE_ENVIRONMENT: &str = "PAI_REGION_FILE";
pub const REGION_FILE: &str = "/var/lib/pai-cloud/region";

/// Whether the region file's text (`None`: missing or unreadable) places
/// the lamp in mainland China.
pub fn in_china(region: Option<&str>) -> bool {
    region.is_some_and(|region| region.trim() == "CN")
}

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

/// First-round timeouts without a cue and after a scheduled cue.
pub fn begin_limits(in_china: bool) -> (Duration, Duration) {
    let without_cue = if in_china {
        CN_BEGIN_WITHIN
    } else {
        BEGIN_WITHIN
    };
    (without_cue, BEGIN_WITHIN_AFTER_CUE)
}
/// What the lamp says when a look's first round has not begun within
/// [`LOOK_BEGIN_WITHIN`]: after "Let me look.", silence reads as broken.
pub const COULD_NOT_LOOK: &str = "I couldn't get a good look.";
/// What the lamp says once, at [`LOOK_BEGIN_WITHIN`], when a first round
/// that carries a picture has not begun (`PAI_LOOK_WAITS_LONGER`): it is
/// still on it, never "Let me look." again.
pub const STILL_LOOKING: &str = "Still looking.";
/// A spoken request's words cut short before any of its answer was heard
/// are answered in the next line's place when that line is held, within
/// this ([`Shared::cut`], #1712).
pub const CARRY_WITHIN: Duration = Duration::from_secs(30);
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

/// How soon before a line began the conversation's person's face must have
/// been in view for a line no face was seen speaking to be carried as
/// theirs (#4339, `PAI_CONVERSATION_CARRIES`): their face in view through
/// the line carries it; gone longer, or an empty view from the start, and
/// the line is the room's, as before #4339 (the Reviewer-lead's P2 on #4479,
/// decided by pai-memory's owner).
pub const CARRY_UNSEEN_WITHIN: Duration = Duration::from_secs(5);
/// The last line's sound is let go this long after it ended, whatever comes.
pub const KEEP_AFTER_END: Duration = Duration::from_secs(2);

/// How long a line that may go on from the one it cut short waits for a
/// voice print still to come ([`Joined::Coming`]): the same-voice child's
/// prints came 181–311 ms after they were asked on lamp-52e6 on 21 Oct
/// (Seventh on Queue #2602, 17:3x). Only such a line pays it.
pub const JOIN_WAIT: Duration = Duration::from_millis(300);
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
/// How often it asks again meanwhile.
const JOIN_POLL: Duration = Duration::from_millis(25);
/// How soon after the cut line's end a line must begin to be joined with
/// its words ([`Engine::joining_cut_words`]): its own, longer than
/// [`CARRY_AFTER_END`], as [`OPEN_NAME_WITHIN`] is, since a join needs one
/// person's sign as well. On lamp-4ace on 21 Oct at 18:36 a played request
/// with a 1.2 s pause in it began its second half 1635 ms after the first
/// half's end, past 1.5 s. 3 s, not 2.5: in the owner's test on lamp-4ace
/// on 22 Oct (19:04-19:08), request 36 began about 2.6 s after request 35,
/// which it cut short, ended (at least 2.14 s by the journal; 35's wait
/// sound came 1.79 s after its end and was cut 0.81 s in), and the
/// others 1.45 to 2.45 s after.
pub const JOIN_WITHIN: Duration = Duration::from_millis(3_000);
/// The function the model looks with on this route ([`Engine::looking_by_call`]).
pub const LOOK_CALL: &str = "take_a_look";
/// What the lamp says as it looks by a call the model made with no words.
pub const LOOKING: &str = "Let me look.";
/// What the lamp says itself as a round with no words of its own begins a
/// search (`web_search` or `fetch_page`), with [`CHECKING_LINE_ENVIRONMENT`]
/// on: the search, our page's price read and the next round can take 4.5 s
/// with nothing said (lamp-4ace on 31 Oct, #4684's run, line 1).
pub const CHECKING: &str = "Let me check.";
/// The other line a slow read may be waited over with ([`RECALL_LINES`]).
pub const THINKING: &str = "Let me think.";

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
/// What it says instead when the last of these was [`DOWN_LINE`], less than
/// [`DOWN_LINE_EVERY`] ago: shorter, and never the same line twice in a row
/// (#3755). After this one, the next is [`DOWN_LINE`] again.
pub const DOWN_LINE_AGAIN: &str = "Still slow, sorry.";
/// What it says when the chat refuses before any word for a reason asking
/// again won't mend (401, 402, 403, any other 4xx but 429: a wrong or
/// expired key, no credit): no promise of a moment (the Reviewer-lead's P3
/// on #3771). Each new spoken request gets its own notice.
pub const DOWN_LINE_CANNOT: &str = "Sorry, I can't answer just now.";
/// What it says when the chat has refused with 429 for [`LIMIT_AFTER`],
/// with no answer between: a usage limit, not a burst, so no promise of a
/// moment (#7346: lamp-74ff's relay answered 429 for over an hour on
/// 16 Nov and the lamp kept saying its thoughts were slow). V1's
/// `PhraseLLMLimit`. Once a run of 429s: said again only after a chat round
/// begins or another status ends the run (V2's ruling on #7362's row).
pub const DOWN_LINE_LIMIT: &str = "I've hit my usage limit.";
/// A due timer's line at the usage limit, in
/// place of the chat turn the limit refuses (#7642, V2's ruling A).
pub const LIMIT_TIMER_DONE: &str = "Your timer is done.";
/// [`LIMIT_TIMER_DONE`] for a reminder, its words being the chat's to say.
pub const LIMIT_REMINDER_DUE: &str = "You have a reminder.";

/// The down lines, in the order [`DownLine`] renders them at the start.
pub(crate) const DOWN_LINES: [&str; 4] = [
    DOWN_LINE,
    DOWN_LINE_AGAIN,
    DOWN_LINE_CANNOT,
    DOWN_LINE_LIMIT,
];

/// The kept line is at most 8 s of speech, so the longest is never cut
/// before "ask me again": the Japanese down line is about 6 s (5.97 s in the
/// macOS voice, Reviewer-three's P2 on #4723), and the English reached the
/// old 4 s bound on lamp-c0a4 on 30 Oct (`the down line is 4000 ms`), cut.
/// Three kept lines are at most about 1.2 MB.
const DOWN_LINE_MOST_SAMPLES: usize = 8 * 24_000;
/// The sounds, said by this route's own voice, so at the reply's level.
pub const CUE_WORDS: [&str; 3] = ["Hmm.", "Mm.", "Hm."];
/// A sound is at most 0.6 s, its last 30 ms faded out.
const CUE_MOST_SAMPLES: usize = net::TTS_SAMPLE_RATE as usize * 6 / 10;
const CUE_FADE_SAMPLES: usize = net::TTS_SAMPLE_RATE as usize * 3 / 100;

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

/// [`OwnKeepUndone`] for a test of the scope's mark itself.
#[cfg(test)]
pub(crate) fn own_keep_undone_for_test() -> OwnKeepUndone {
    OwnKeepUndone(())
}

/// [`EverythingShown`] for a test of the face step itself.
#[cfg(test)]
pub(crate) fn everything_shown_for_test() -> EverythingShown {
    EverythingShown(())
}

#[derive(Clone, Copy)]
struct SpokenTurn {
    request: u64,
    session: u64,
    privacy_generation: u64,
    captured: bool,
    setup_words: Option<[u8; 32]>,
    enrollment_generation: crate::remember_speaker::Generation,
}

fn setup_words_digest(words: &str) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(words.as_bytes()).into()
}

fn setup_authorized(shared: &Shared, turn: SpokenTurn) -> bool {
    crate::onboarding::walk_v2::on()
        && !shared.private_now.load(Ordering::SeqCst)
        && shared
            .setup_authority
            .lock()
            .is_ok_and(|authority| *authority == Some((turn.request, turn.privacy_generation)))
        && shared
            .begun
            .lock()
            .is_ok_and(|begun| *begun == Some((turn.request, turn.session)))
}

// The background room-speaker publish must use the request's existing proof;
// the room reading itself supplies no enrollment evidence.
fn publish_room_line(
    mut seen: crate::speaking_faces::LineSeen,
    remember_speaker: bool,
    lease: Option<&crate::memory_scope::ScopeLease>,
) {
    if remember_speaker {
        if let Some(lease) = lease {
            crate::speaking_faces::saw_line_scoped(seen, lease);
        }
    } else {
        // The off path keeps room-speaker attribution without enrollment.
        seen.enrollment = None;
        crate::speaking_faces::saw_line(seen);
    }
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

/// What the lamp says when the model's second answer to a line said to it
/// by name has no words either (retry after an empty reply): never
/// silence after its name.
pub(crate) const NO_WORDS_LINE: &str = "Sorry, I lost my words there. Could you ask me again?";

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
/// Why [`Joined::Not`] when no one-speaker check is set
/// ([`Engine::telling_one_speaker`]).
pub const NOTHING_TELLS_ONE_SPEAKER: &str = "nothing here tells whether one person said both";
/// How the last sign in [`Joined::Not`]'s why opens when no room was kept
/// for a line (the worker's `no_second_person`), its request after it.
pub const NOTHING_KEPT_OF_THE_ROOM: &str = "nothing kept of the room at request";
/// How the last sign in [`Joined::Not`]'s why ends when at most one face
/// was in view at each line, and the room was neither busy nor known to be
/// quiet (the worker's `no_second_person`).
pub const ROOM_NOT_KNOWN_QUIET: &str = ", in a room not known to be quiet";

impl Joined {
    /// Whether the verdict is "not one person" for want of evidence alone
    /// (`PAI_CALLED_NAME_JOINS`, #10108): its last sign is that nothing
    /// tells one speaker, that no room was kept, or that the room, with at
    /// most one face in view at each line, was not known to be quiet. Any
    /// other sign is evidence of a second person (two faces or two voices
    /// telling the lines apart, another voice or two faces speaking in the
    /// conversation, more than one face in view, a busy room) or a reason
    /// not known here: false.
    pub fn for_want_of_a_sign(&self) -> bool {
        let Joined::Not(why) = self else {
            return false;
        };
        let sign = why.rsplit("; ").next().unwrap_or(why);
        sign == NOTHING_TELLS_ONE_SPEAKER
            || sign.starts_with(NOTHING_KEPT_OF_THE_ROOM)
            || sign.ends_with(ROOM_NOT_KNOWN_QUIET)
    }
}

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
    Began {
        over_the_lamps_voice: bool,
    },
    /// Begun over nothing of the lamp's but the last request's wait sound:
    /// in the clear, but not printed for the same-voice check.
    BeganOverTheWaitSound,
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

/// `words` are asked of the mind in `context`'s turn, with the lines waiting
/// beside them ([`overtaken`]). `harm`: they say a person might harm
/// themselves.
async fn ask_mind(
    shared: &Shared,
    context: (u64, Option<crate::memory_scope::ScopeLease>),
    words: String,
    times: Arc<Mutex<Times>>,
    harm: bool,
) {
    let request = context.0;
    // Care and the exclusion from memory apply to every mind, and to every
    // line this turn asks. The regional line is delivered separately from the
    // reply.
    if let Some(care) = &shared.care {
        let now = Instant::now();
        let beside = shared.overtaken.beside(request);
        let asks = care.holds(now)
            && (crate::care_line::asks_who_to_call(&words)
                || beside
                    .iter()
                    .any(|line| crate::care_line::asks_who_to_call(&line.words)));
        if harm || asks || beside.iter().any(|line| line.harm) {
            care.mark(now, asks);
            care.turn(request);
            crate::remember::keep_out(request);
            crate::care_line::hold_from_summary(request);
        }
    }
    shared.let_out_by_the_rule(request);
    if let Some(heard) = &shared.words_heard {
        heard(request, &words);
    }
    answer(shared, context, words, Asker::Spoken, times).await;
}

/// What `request`'s turn asks when it has no words of its own to ask: the
/// newest line called before it and never asked ([`overtaken`]), as that line,
/// with any older ones beside it.
async fn asked_in_its_place(shared: &Shared, request: u64) -> Option<overtaken::Overtook> {
    let mut older = shared.overtaken.take(request).await;
    let line = older.pop()?;
    eprintln!(
        "pai-voice second: request {request}: request {} was called, its words or verdict in only after this line began: asked now",
        line.request
    );
    crate::hearing::asked_for(request, line.request);
    shared.overtaken.ask_beside(request, older);
    Some(line)
}

/// Whether `words` say a person might harm themselves, and aren't the lamp's
/// own care line heard back (`PAI_CARE_LINE`, #7689).
fn harm_said(shared: &Shared, words: &str) -> bool {
    shared.care.as_ref().is_some_and(|care| {
        crate::care_line::said_harm(words) && !care.own_line_heard(words, Instant::now())
    })
}

/// The overtaken line `request` to ask, once settled, if its verdict is one
/// the voice asks. Words of self-harm are asked whatever it is, so they wait
/// for none, as in a turn of their own.
async fn overtook(
    settled: &crate::settled::Settled,
    request: u64,
    words: String,
    harm: bool,
) -> Option<overtaken::Overtook> {
    if harm {
        let why = if crate::attention::called_by_name_on(&words, true) {
            pai_msgs::CalledWhy::Name
        } else {
            pai_msgs::CalledWhy::Window
        };
        return Some(overtaken::Overtook {
            request,
            words,
            why,
            harm,
        });
    }
    let verdict = settled.of(request).await?;
    let verdict = &verdict;
    let asks = matches!(
        crate::settled::answered(verdict),
        crate::attention::Verdict::Play(_)
    );
    let why = verdict.called.why.filter(|_| asks)?;
    Some(overtaken::Overtook {
        request,
        words,
        why,
        harm,
    })
}

/// Who a line's words are still owed to; none once told. Shared with
/// [`overtaken`], which tells them for a turn dropped with its words in.
type Owed = Arc<Mutex<Option<EveryLine>>>;

/// A spoken line's words, owed to [`EveryLine`]: told once, and told as none
/// when its turn ends any other way (its speech to text failed, or a newer
/// line, a stop or the privacy switch dropped it), so no reader of a line
/// waits for words that will not come.
struct WordsOwed {
    request: u64,
    every: Owed,
    /// Told as the turn is over, however it ends.
    overtaken: Arc<overtaken::Overtaken>,
}

impl WordsOwed {
    fn tell(&mut self, words: &str) {
        let every = self.every.lock().ok().and_then(|mut every| every.take());
        if let Some(every) = every {
            every(self.request, words);
        }
    }
}

impl Drop for WordsOwed {
    fn drop(&mut self) {
        self.tell("");
        self.overtaken.turn_over(self.request);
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
/// Told a spoken request's words once they are heard and it is to be
/// answered, before its chat begins ([`Engine::hearing_words`]).
pub type WordsHeard = Arc<dyn Fn(u64, &str) + Send + Sync>;

mod moment;
/// What every turn task shares.
struct Shared {
    services: Arc<dyn Services>,
    clock: Clock,
    /// When answer audio was last sent.
    answered_at: Mutex<Option<Instant>>,
    /// When the words sent so far will have been played ([`Did::Said`]).
    said_until_us: AtomicU64,
    /// [`Self::said_until_us`] as a spoken stop left it, silent since: a stop
    /// said again before the lamp says anything more is no new line
    /// ([`crate::spoken_stop::said_again`]). 0 for none.
    stopped_until_us: AtomicU64,
    /// The newest request whose answer is the rest of an answer a line with
    /// no words cut ([`say_rest_of_cut`]): a line with no words that cuts it
    /// in turn leaves it cut, so it is said again at most once (#11514).
    rest_said_by: AtomicU64,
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
    heed: Option<Heed>,
    /// [`Engine::opening`]: the rule told of a computer's turn.
    opened: Option<Opened>,
    /// Where each judged turn's verdict is said, when it is.
    verdicts: Option<Verdicts>,
    /// Where each answered turn's decision is said, with its tools.
    decisions: Option<Decisions>,
    /// Where each answered or failed turn's exchange is said (#9211).
    exchanges: Option<Exchanges>,
    /// The newest line that goes on from an earlier one, folded into it or
    /// chained after it, and that earlier request: `(request, host)`, for
    /// its decision's `host_request`.
    hosted: Mutex<Option<(u64, u64)>>,
    /// A first round's bounds, without and with the wait's sound
    /// ([`begin_limits`], [`Engine::in_china`]).
    begin: (Duration, Duration),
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
    /// Told each spoken request as it begins ([`Engine::telling_each_start`]).
    each_start: Option<Arc<dyn Fn(u64) + Send + Sync>>,
    /// What each line was, as `pai-call` settled it ([`Engine::settling`]).
    settled: Option<Arc<crate::settled::Settled>>,
    /// The lines a newer one began over, still to be asked ([`overtaken`]).
    overtaken: Arc<overtaken::Overtaken>,
    asked: Option<Asked>,
    /// `PAI_SHORT_REPLIES_CARRY` (#8772): whether a conversation is going on
    /// for a checked sound ([`Engine::carrying_short_sounds_in_conversation`]).
    sound_carries: Option<Asked>,
    /// `PAI_SIMPLE_CALL` ([`Engine::taking_simple_calls`]).
    simple_call: bool,
    /// The sounds made while a first round is awaited, when switched on.
    cues: Option<Arc<Cues>>,
    /// With it, the request whose tool calls made their round's sound.
    tool_cued: Mutex<Option<u64>>,
    /// [`DOWN_LINE`], when switched on.
    down: Option<Arc<DownLine>>,
    /// At the usage limit, a plain light or volume ask is done without the
    /// model (#7346, [`Engine::for_limit_language`]).
    limit_local: bool,
    /// The owner's language, read at start (`None`: English): every fixed
    /// line this route says itself is said in it ([`Shared::fixed`], #4473).
    language: Option<crate::language::Language>,
    /// A stop said over the lamp's answer, or just after it, is answered
    /// with [`crate::spoken_stop::LINE`], not asked of the model
    /// (`PAI_SPOKEN_STOP_ENDS`, #3985).
    spoken_stop_ends: bool,
    /// The model is offered `stop_agent_task` (`PAI_TASKS_STOP` or
    /// `PAI_TASKS_NOW`, the tasks part's `place.stops()`,
    /// [`Engine::offering_task_stops`]): only then may
    /// a stop that names the agent's work skip [`Self::spoken_stop_ends`]'s
    /// line, and only while work handed over may be going.
    task_stops: bool,
    /// A cut-in that ended the lamp's answer with no words is answered
    /// [`crate::cut_in_wordless::LINE`] (`PAI_CUT_IN_WORDLESS_ASKS`).
    wordless_asks: bool,
    /// The privacy switch closed or the microphone muted, as the worker's
    /// authority last said ([`Engine::privacy`]; so too before any): no
    /// prompt's words are journaled ([`Self::prompt_log`]).
    private_now: AtomicBool,
    setup_authority: Mutex<Option<(u64, u64)>>,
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
    /// The stop to be told (`after_stop`), with the request it is for.
    stop_untold: Mutex<Option<StopToTell>>,
    /// Words cut short are not answered in a held line's place when either
    /// opens with a word said to a person ([`Engine::letting_go_cut_words_said_to_a_person`]).
    cut_to_a_person: bool,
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
    /// Told a spoken request's words before its chat ([`Engine::hearing_words`]).
    words_heard: Option<WordsHeard>,
    /// The coordinator is told whether a line's words so far end unfinished
    /// ([`Engine::telling_unfinished_words`]).
    unfinished_words: bool,
    /// A test's copy of each such line ([`Shared::turn_tools_said`]).
    #[cfg(test)]
    tools_journal: Option<Arc<Mutex<Vec<String>>>>,
    /// A listener is kept connected for the next line
    /// ([`Engine::keeping_a_listener_ready`]): the one kept, and how many
    /// have been opened, so an expiry takes only its own.
    keep_listener: bool,
    /// A line whose words end before a name waits for it
    /// ([`Engine::waiting_for_a_name`]).
    open_name: bool,
    /// A line that was only the lamp's name waits for the line after it,
    /// which is then said by it ([`Engine::carrying_the_name`]).
    name_carries: bool,
    /// `PAI_CALLED_NAME_JOINS` (#9784): under `PAI_SIMPLE_CALL`, a line
    /// begun in a called name's wait that nothing tells apart from it is
    /// said by it ([`Engine::joining_a_called_names_line`]).
    called_name_joins: bool,
    /// A line the coordinator ended as only the lamp's name (`Called`) is
    /// a call only while its heard words are none or only the name
    /// ([`call_stands`], `PAI_CALL_WORDS_OVER_WAIT`, #8073,
    /// [`Engine::judging_call_words`]).
    call_words_over_wait: bool,
    /// Whether the lamp is asleep for the night and resting through sounds
    /// (`PAI_REST_THROUGH_SOUNDS=on`, [`Engine::resting_through_sounds`]):
    /// its answer to its name alone is then held back.
    night_rest: Option<NightRest>,
    /// By day too, the lamp's name alone is held back: the lamp looks and
    /// says nothing ([`Engine::looking_at_its_name`]).
    name_alone_looks: bool,
    /// The name after any greeting is the name alone, as a call
    /// ([`Engine::greeting_its_name`]).
    name_alone_greeted: bool,
    /// A short line's heard words are journaled ([`Engine::journaling_short_lines`]).
    short_line_text: bool,
    /// That line, while its answer waits ([`NameWait`]).
    name_waits: Mutex<Option<NameWait>>,
    /// With `PAI_NAME_ALONE_LOOKS` and `PAI_SIMPLE_CALL`: when a called
    /// name held with the look ended its wait. The line after it within the
    /// call's carry (`worker::CALL_CARRIES_FOR`) is the call's, as it would
    /// be had the name been answered and let out as a call.
    held_call: Mutex<Option<(tokio::time::Instant, u64)>>,
    /// The name whose words wait as words cut short because the line after
    /// it was not shown to be its person's ([`said_by_the_name`]): they are
    /// never joined to that line ([`name_refused`]).
    name_refused: Mutex<Option<u64>>,
    /// Whether one person said the name and the line after it, and where
    /// a line not judged yet is kept for that ([`Engine::telling_one_speaker`]).
    one_speaker: Option<(SameSpeaker, LineKept)>,
    /// The words rule's running parts ([`Engine::ruling_by_name_words`],
    /// `PAI_NAME_WORDS`, #9697).
    name_rule: Option<Arc<name_ruler::Ruler>>,
    /// A line marked as only the name whose words came back empty is judged
    /// by its own (empty) words, not by the call word put in for it
    /// ([`Engine::judging_a_wordless_call_by_its_words`], #8114; always on in
    /// the worker).
    wordless_by_own_words: bool,
    /// pai-name's best hearing in a line, for a short sound heard in it
    /// at its bar ([`Engine::knowing_the_name_in_a_line`], #7891).
    name_in_line: Option<wordless_call::BestHeard>,
    /// A line of nothing but the lamp's own words heard back is held, and
    /// its own words at a line's start or end are taken out
    /// ([`Engine::holding_own_echo`]).
    own_echo: bool,
    /// `PAI_CARE_LINE` (#7689): words of self-harm caught on a line, and
    /// the fixed care line said after its answer ([`Engine::caring`]).
    care: Option<Arc<crate::care_line::Care>>,
    spare: Mutex<Option<Kept>>,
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
    /// The request whose only sound so far is its wait sound
    /// ([`CUE_AFTER`]): a line begun over it is begun in the clear
    /// ([`Shared::only_its_wait_sound`]).
    wait_sound_only: Mutex<Option<u64>>,
    /// The spoken request being answered and its words, until any of its
    /// answer is heard or its turn ends.
    in_flight: Mutex<Option<Carried>>,
    /// The spoken line's round 1, kept past a cut so a line answering its
    /// words in their place takes it, not a round of its own (#9697,
    /// [`kept_round`]).
    kept_round: Mutex<Option<kept_round::KeptRound>>,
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
    /// A spoken request's words whose turn ended before any of its answer
    /// was heard (a newer line began): answered in the next line's place
    /// if that line is held ([`CARRY_WITHIN`], #1712).
    cut: Mutex<Option<Carried>>,
    /// With `PAI_SIMPLE_CALL`, the newest lines the one rule let out, by
    /// request ([`Shared::let_out_by_the_rule`]): only their words are
    /// answered in a held line's place ([`Shared::words_let_out`]).
    ///
    /// Kept by request number alone, since within one worker the numbers
    /// never start again (the Reviewer-lead's P3 on #8892): one provider
    /// worker runs per service cycle (`coordinator::spawn_rig`, called by
    /// `run_cycle`), and that cycle's turn owner numbers every turn, spoken,
    /// written, a reminder or a computer's, by its own counter, never reset
    /// (`turn_owner::Controller::admit`). A cycle numbering from 1 again (a
    /// mute, a head sleep, a privacy switch: `coordinator::cycle_controller`)
    /// spawns a new worker, with a `Shared` of its own.
    let_out: Mutex<VecDeque<u64>>,
    /// The request last held, its words not answered: never chained into a
    /// later line's ([`Engine::chain_heard`]).
    held_last: Mutex<Option<u64>>,
    /// The newest request whose words were put in flight: asked once, so
    /// never chained again from what was heard ([`Engine::chain_heard`]).
    asked_last: Mutex<Option<u64>>,
    /// Whether one person said a line cut short and the line that cut it
    /// ([`Engine::joining_cut_words`]).
    same_speaker: Option<SameSpeaker>,
    /// Takes a request whose answer was never played out of the thread, when
    /// its words are joined into a later line or answered in a held line's
    /// place ([`Engine::unsaying_joined`]).
    unsay_joined: Option<Arc<dyn Fn(u64) + Send + Sync>>,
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
    remember_speaker: bool,
    enrollment_sight: Option<Arc<crate::speaking_faces::SpeakingFaces>>,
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

/// The lamp's question a line in `request` answers, for the carry
/// (`PAI_SKILL_YES_CARRY`, #7148): with `on`, while a skill's yes is
/// awaited after its say-back (#6749 C), that answer's request and when it
/// ended as played, `played_us` read at `now_us` and `now`; a say-back
/// still playing ends no sooner than `now`. None off, or with no yes
/// awaited: the carry counts from the exchange, as before.
fn asked_for_carry(
    on: bool,
    asked: impl FnOnce() -> Option<(u64, u64)>,
    now_us: u64,
    now: Instant,
) -> Option<(u64, Instant)> {
    let (request, played_us) = on.then(asked).flatten()?;
    let ago = Duration::from_micros(now_us.saturating_sub(played_us));
    Some((request, now.checked_sub(ago).unwrap_or(now)))
}

/// A carry's sign that nobody else is in the talk, beside no face seen
/// speaking the line (#4339): with [`Shared::past_silent`]
/// (`PAI_CONVERSATION_CARRIES_PAST_SILENT`), the eyes looked through it and
/// the conversation has shown no other voice, whatever silent faces were in
/// view; without it, no face but `face` in any look through it
/// ([`crate::speaking_faces::SpeakingFaces::no_other_face_in_view`]).
fn no_other_shown(
    shared: &Shared,
    eyes: &crate::speaking_faces::SpeakingFaces,
    face: Option<&str>,
    begun: Instant,
    finishing: Instant,
) -> bool {
    match &shared.past_silent {
        Some(another) => eyes.looked_between(begun, finishing) && !another(),
        None => eyes.no_other_face_in_view(face, begun, finishing),
    }
}

/// A known person's line read for the carry (#4339): no face found saying
/// it, nobody else shown ([`no_other_shown`]), their own face in view
/// through it or within [`CARRY_UNSEEN_WITHIN`] before it, and `going_on`
/// (whose conversation the thread says is going on, asked only then) theirs.
/// Whether that conversation carries a keep only; none, not carried.
fn unseen_carry(
    shared: &Shared,
    eyes: &crate::speaking_faces::SpeakingFaces,
    speakers: &crate::speaking_faces::Speakers,
    own_face: Option<&str>,
    (begun, finishing): (Instant, Instant),
    person: &str,
    going_on: impl FnOnce() -> Option<(String, bool)>,
) -> Option<bool> {
    let sighted = speakers.is_empty()
        && no_other_shown(shared, eyes, own_face, begun, finishing)
        && eyes.face_seen_between(
            own_face,
            begun.checked_sub(CARRY_UNSEEN_WITHIN).unwrap_or(begun),
            finishing,
        );
    if !sighted {
        return None;
    }
    going_on()
        .filter(|(going_on, _)| going_on == person)
        .map(|(_, keep_only)| keep_only)
}

/// Who was seen saying a line answering a skill's say-back
/// (`PAI_SKILL_YES_CARRY`, #7148): `speakers` as read; with `yes_awaited`
/// and nobody found, the line read again by the short-line rule
/// ([`crate::speaking_faces::SpeakingFaces::short_line_speakers_with_boot`],
/// as #7422 reads a held rename's yes), so a one-word yes their face was
/// read saying in under three looks is theirs, and another face's is that
/// face's.
fn skill_yes_speakers(
    eyes: &crate::speaking_faces::SpeakingFaces,
    speakers: crate::speaking_faces::Speakers,
    yes_awaited: bool,
    begun: Instant,
    finishing: Instant,
) -> crate::speaking_faces::Speakers {
    if yes_awaited && speakers.is_empty() {
        return eyes.short_line_speakers_with_boot(begun, finishing);
    }
    speakers
}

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

/// [`spoken`]'s second look at a line carried past a silent face, once the
/// rule has had it: why it is the room's after all; none, still carried.
/// `heed_set`, the route has a rule; `heed_ran`, the rule judged this very
/// line. A rule that skipped it (held, empty, or its own echo) left the
/// sign of another voice as the line before set it, so this line's voice is
/// unknown and it is not carried (the Reviewer-lead's P3 on #4610); with no
/// rule at all, `another` alone answers.
fn carried_past_silent_undone(
    heed_set: bool,
    heed_ran: bool,
    another: &AnotherVoice,
) -> Option<&'static str> {
    if heed_set && !heed_ran {
        Some("the rule never heard its voice, so whether another voice spoke is unknown")
    } else if another() {
        Some("another voice shown in the conversation")
    } else {
        None
    }
}

/// Carries a line into `person`'s conversation going on: in full
/// ([`ScopeLease::carry_conversation`], #4339), or, for a conversation only
/// opened by a room's line named for them, its keep alone, held for their
/// seen yes, with every read the room's (`ScopeLease::carry_keep_only`,
/// Heron's P2 on #5448); that only with `PAI_CONVERSATION_CARRIED_SAVES`,
/// since it carries nothing else.
///
/// [`ScopeLease::carry_conversation`]: crate::memory_scope::ScopeLease::carry_conversation
fn carry_into(
    shared: &Shared,
    lease: &crate::memory_scope::ScopeLease,
    person: &str,
    keep_only: bool,
) -> bool {
    if keep_only {
        shared.carried_saves && lease.carry_keep_only(person)
    } else {
        lease.carry_conversation(person)
    }
}

/// The journal's words for what a carried line is told ([`carry_into`]).
fn carried_told(lease: &crate::memory_scope::ScopeLease) -> &'static str {
    if lease.carried_for().is_some() {
        "told from that conversation, never memory's"
    } else {
        "opened only by a line named for them: its keep alone carried, held for their yes, told as the room's"
    }
}

/// The journal's words for the carry's sign ([`no_other_shown`]).
fn carried_as(shared: &Shared) -> &'static str {
    if shared.past_silent.is_some() {
        "no other face seen speaking it and no other voice in the conversation (PAI_CONVERSATION_CARRIES_PAST_SILENT)"
    } else {
        "no other face in view"
    }
}

/// Who the eyes saw speaking a line from `begun` to `finishing`, and the
/// known person with their face, as `speaking_faces::not_theirs` reads
/// them. With `seen_only` (`PAI_PERSON_SCOPE_SEEN`) each id is kept with
/// the eyes' boot, the known face's too ([`SpeakingFaces::known_with_boot`]),
/// as the held forget's sight is (#3037): after the eyes start again a
/// reused id is someone else, and a known face with no boot is nobody's.
/// Without it, the bare ids, as before. A follow of the known face the
/// eyes' last look still says at the line's end waits for their print to
/// decide (`speaking_faces::known_once_decided`, #4966), and an unsure hold
/// for a print (`speaking_faces::known_once_printed`, #5738).
///
/// [`SpeakingFaces::known_with_boot`]: crate::speaking_faces::SpeakingFaces::known_with_boot
async fn line_sight(
    eyes: &Arc<crate::speaking_faces::SpeakingFaces>,
    known: &std::path::Path,
    begun: Instant,
    finishing: Instant,
    seen_only: bool,
) -> (
    crate::speaking_faces::Speakers,
    Option<(String, String)>,
    bool,
) {
    let known_file = known.to_owned();
    let known = known.to_owned();
    if seen_only {
        let speakers = eyes.speakers_with_boot(begun, finishing);
        let eyes_now = eyes.clone();
        // The known face as last named, if it left view within
        // `CARRY_UNSEEN_WITHIN` before the line or during it: the eyes'
        // file is stale by the line's end (lamp-06c1, 5 Nov, S4).
        let since = begun.checked_sub(CARRY_UNSEEN_WITHIN).unwrap_or(begun);
        let pair =
            tokio::task::spawn_blocking(move || eyes_now.known_lately(&known, since, finishing))
                .await
                .ok()
                .flatten();
        // A follow of the known face still pending at the line's end: the
        // eyes' print decides, never the link (#4966).
        let pair = crate::speaking_faces::known_once_decided(
            eyes,
            &known_file,
            pair,
            finishing,
            crate::speaking_faces::FOLLOW_DECIDED_WITHIN,
        )
        .await;
        // An unsure hold (nobody near, or their face not printed since a
        // gap) ties the line to no one until a print decides (#5738).
        let read = {
            let (eyes, file) = (eyes.clone(), known_file.clone());
            move || eyes.known_with_boot(&file)
        };
        let pair = crate::speaking_faces::known_once_printed(
            &known_file,
            pair,
            finishing,
            crate::speaking_faces::FOLLOW_DECIDED_WITHIN,
            read,
        )
        .await;
        // The known face the only one in view through the line (lamp-3e83).
        let alone = pair
            .as_ref()
            .is_some_and(|(_, face)| eyes.alone_in_view(face, begun, finishing));
        (speakers, pair, alone)
    } else {
        let speakers = eyes.speakers(begun, finishing);
        let pair =
            tokio::task::spawn_blocking(move || crate::speaking_faces::known_with_face(&known))
                .await
                .ok()
                .flatten();
        let read = {
            let file = known_file.clone();
            move || crate::speaking_faces::known_with_face(&file)
        };
        let pair = crate::speaking_faces::known_once_printed(
            &known_file,
            pair,
            finishing,
            crate::speaking_faces::FOLLOW_DECIDED_WITHIN,
            read,
        )
        .await;
        (speakers, pair, false)
    }
}

/// [`Engine::scoping_by_one_face`]'s rule for one line from `begun` to
/// `finishing`: the switch on (`another_voice` given) and the conversation
/// showing no other voice, and `face`, the line's known person's own
/// (`boot/f3`), the one face the eyes saw through it
/// ([`crate::speaking_faces::SpeakingFaces::one_face_in_view`]). No face of
/// theirs known, or the switch off: `false`.
/// Whether the one-face rule (`PAI_PERSON_SCOPE_ONE_FACE`) has recorded
/// another voice in the conversation. `false` with the rule off.
fn another_voice_heard(another_voice: Option<&AtomicBool>) -> bool {
    another_voice.is_some_and(|another| another.load(Ordering::Acquire))
}

/// Whether the one-face rule's tracker is there and has recorded no other
/// voice in the conversation: fails closed, `false` with no tracker (the
/// rule off, dropped by a drop-in, or not acted on), so a lone face is
/// named for its reply (`PAI_SECOND_NAME_ONE_FACE`) only where another
/// voice would have been seen (Heron's P2 on #5404: with no tracker, an
/// off-camera guest's "what's my name?" was told the silent owner's name).
fn no_other_voice_known(another_voice: Option<&AtomicBool>) -> bool {
    another_voice.is_some_and(|another| !another.load(Ordering::Acquire))
}

/// [`no_other_voice_known`] for a line's conversation mark
/// (`ScopeLease::name_for_conversation`): the one-face rule's tracker there
/// with no other voice, and, with `PAI_CONVERSATION_CARRIES_PAST_SILENT`,
/// its sign of another person not shown either. Fails closed.
fn no_other_voice_shown(shared: &Shared) -> bool {
    no_other_voice_known(shared.one_face.as_deref())
        && !shared.past_silent.as_ref().is_some_and(|another| another())
}

/// `PAI_SESSION_PERSON`: the session's verdict on `request`'s `line`,
/// heard by `now` (the route's clock), its journal lines said (counts and
/// words, never a name), with the voice's thread's last close. `true` for the session person's line.
fn session_judged(
    session: &crate::session_person::SessionPerson,
    request: u64,
    line: &crate::session_person::Line<'_>,
    now: Instant,
) -> bool {
    let closed_at = crate::thread::THREAD
        .lock()
        .ok()
        .and_then(|thread| thread.closed_at());
    let judged = session.line(line, now, closed_at);
    for told in &judged.told {
        eprintln!("pai-voice second: request {request}: {told}");
    }
    let theirs = judged.verdict == crate::session_person::Verdict::Theirs;
    // A session person's line is never a guest's (#8639; the Reviewer-lead's
    // ask 2 on #8903): its mark, if admission set one, is cleared here.
    if theirs {
        crate::remember::guest::mark_line(request, false);
    }
    theirs
}

/// Whether a line admitted for a known person is a guest's (#8639,
/// `PAI_MEMORY_GUEST_MARKED`), the memory owner's call of 30 Nov (15:1x on
/// #8903), "Mine, unless stranger is seen": their own face (or the face the
/// eyes follow as them) in the looks through it, `in_view`, and a face not
/// theirs seen speaking it, `someone_elses`
/// ([`crate::speaking_faces::someone_elses`], the reading that takes the
/// line from them to the room). A line no such face was seen speaking stays
/// theirs, or the room's as today, never a guest's; an unknown face alone,
/// their face not in the looks, is none either (the first builder's option
/// b: an owner the eyes miss is no guest).
///
/// When unsure, no guest (the Reviewer-lead's P3s on #8903): `fresh`, the
/// line admitted on a fresh match, not a name the eyes hold (`held`) or
/// `PAI_FACE_STICKY` keeps, as the session person's rule reads it (3);
/// `own_still`, their own face's mouth read still by the mesh through it
/// and never speaking ([`crate::speaking_faces::SpeakingFaces::read_still_by_mesh`]),
/// so a guest's moving mouth never takes a line their face may have said (2);
/// and `only_enrolled`, no one enrolled but them who could be the unmatched
/// face ([`crate::remember::guest::only_enrolled`]), so a household member
/// whose print fails is never a guest (1).
fn guest_seen(
    in_view: bool,
    someone_elses: bool,
    fresh: bool,
    own_still: bool,
    only_enrolled: bool,
) -> bool {
    in_view && someone_elses && fresh && own_still && only_enrolled
}

fn one_face_theirs(
    another_voice: Option<&AtomicBool>,
    eyes: &crate::speaking_faces::SpeakingFaces,
    face: Option<&str>,
    begun: Instant,
    finishing: Instant,
) -> bool {
    another_voice.is_some_and(|another| !another.load(Ordering::Acquire))
        && face.is_some_and(|face| eyes.one_face_in_view(face, begun, finishing))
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

/// How long after its end a line that was only the lamp's name waits for
/// the line after it (`PAI_SECOND_NAME_CARRIES`, [`Engine::carrying_the_name`]).
/// A line begun in it is said by that name, and the name's own request is
/// dropped; with none, the name is answered as a call. As long as
/// [`OPEN_NAME_WITHIN`], and past [`CARRY_AFTER_END`]'s 1.5 s, which the
/// kept sound needs. In a played round on lamp-4ace on 22 Oct, 4 of 38
/// requests said with a pause after "Lamp," were lost: the name's piece
/// (heard as "Life." or "Louvre,", or as the name with more) was held, as a
/// short sound or as said to nobody, and each piece after it as said to
/// nobody.
pub const NAME_CARRIES_FOR: Duration = Duration::from_millis(2_500);

/// How long past its end the coordinator's call is kept for its words while
/// they are still out, when a line begins past [`NAME_CARRIES_FOR`] or its
/// words come back past it: then they go only to a line with no words of
/// its own (#9697, Core Loop's case, c7613845236: on lamp-dbda on 11 Dec, 4
/// calls were retired by the next line while their words were out on a
/// slow link, and never answered).
pub const WORDS_OUT_FOR: Duration = Duration::from_secs(10);

/// At most this many lines are heard to their end for their words alone
/// ([`Engine::hear_out`]): each holds one speech-to-text stream.
const HEARD_OUT_MOST: usize = 3;

/// How long after its end a line that was only the lamp's name waits for
/// the line after it while the lamp is asleep for the night and rests
/// through sounds ([`Engine::resting_through_sounds`]), in place of
/// [`NAME_CARRIES_FOR`]: the stir's hold, `pai_expression::STIR_HOLD_US`
/// (5 s; a test pins the two equal, as this crate depends on
/// `pai-expression` only in tests). The name alone is held back then, so
/// the lamp only stirs; a person who sees its head lift and asks within
/// the hold is answered, as said by the name (the reviewer's P2 on #4285:
/// "Lamp.", a pause, then "What time is it?" 3 s later was judged fresh
/// and held as said to nobody).
pub const NIGHT_NAME_CARRIES_FOR: Duration = Duration::from_secs(5);

/// What a line waiting as the lamp's name said: its words, as it would
/// have been asked, and whether the coordinator ended it as only the name
/// (`Called`). They go before the line said by it when they begin with the
/// name (`PAI_SECOND_NAME_CARRIES`).
type NameSaid = (String, bool);

/// The words of a line that is the lamp's name, for the line begun while
/// it waits.
#[derive(Debug)]
enum NameWords {
    Known(NameSaid),
    /// The coordinator's call whose speech to text was still working when
    /// the next line began: its words come here once they are back
    /// ([`Marks::words_back`]), none if it failed.
    Coming(tokio::sync::oneshot::Receiver<Option<NameCame>>),
}

/// A name's words, and when they came back.
type NameCame = (NameSaid, tokio::time::Instant);

/// A line that is the lamp's name, while its answer waits for the line
/// after it ([`NAME_CARRIES_FOR`], `PAI_SECOND_NAME_CARRIES`).
#[derive(Debug)]
struct NameWait {
    request: u64,
    session: u64,
    privacy: u64,
    words: NameWords,
    /// When its wait is over, by the runtime's clock: 2.5 s from its end.
    until: tokio::time::Instant,
    /// When its first sound was read, by this process's clock: the rule's
    /// window for the line said by it begins here, so the name heard in it
    /// counts for that line.
    said_from: u64,
    /// Its words are the coordinator's call word put in for a line with no
    /// words, not the person's (#8114): the line
    /// said by it is judged by its own words only.
    put_in: bool,
    /// Its own words as the speech to text wrote them, before any were put
    /// in or mended, for the words rule (`PAI_NAME_WORDS`) of the line said
    /// by it; None while they are still coming ([`NameWords::Coming`], whose
    /// words are those).
    heard: Option<String>,
    /// With `PAI_NAME_ALONE_LOOKS`, when a line said by it must have begun
    /// at the latest, by this process's clock: its end and the wait's length
    /// (`u64::MAX` when not known).
    until_us: u64,
    /// With `PAI_NAME_ALONE_LOOKS`, a held name whose wait ran out is kept
    /// this long for a line begun inside it whose Start comes late
    /// ([`LATE_START_GRACE`]): such a line is said by it only when its first
    /// sound began by [`Self::until_us`].
    late_until: Option<tokio::time::Instant>,
    /// For the coordinator's call kept while its words are out, past
    /// [`NAME_CARRIES_FOR`] from its end: words back or a line said by it
    /// after this go only to a line with no words of its own
    /// ([`WORDS_OUT_FOR`]).
    words_late_after: Option<tokio::time::Instant>,
    /// The line it waits for began past [`Self::words_late_after`].
    begun_late: bool,
}

/// How long a held name is kept past its wait for a line begun inside it
/// whose Start comes late (`PAI_NAME_ALONE_LOOKS`). Alex, 10 Dec (#9941 +
/// #10037 on 19145, scene B): the wait ran out with no line taken 22 times
/// while 22 of 24 questions after a held name began inside it, 0-3 s
/// before its end; the Start of each came after it.
const LATE_START_GRACE: Duration = Duration::from_secs(3);

/// The name a line is said by, once one person is shown to have said both
/// ([`said_by_the_name`]).
struct SaidBy {
    said_from: u64,
    words: String,
    called: bool,
    /// `words` are put in, not the person's ([`NameWait::put_in`], or a
    /// call whose words came back empty): the rule judges the line by its
    /// own words, never by them (#8114).
    put_in: bool,
    /// The call's own words, back past its 2.5 s for a line with no words
    /// of its own (#9697): that line is the call's, its words whole.
    late: bool,
    /// The name's line's own words as the speech to text wrote them
    /// ([`NameWait::heard`]): empty when none came back.
    heard: String,
}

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

/// [`past_the_name_heard_as`] for a person's line as the first round's
/// forces see it, `named` as `answer` kept it by the line's exact words
/// (`crate::tools::make_skill_asked::heard_named`): a force sees only the
/// messages.
pub(crate) fn past_the_name(said: &str) -> Option<&str> {
    past_the_name_heard_as(said, crate::tools::make_skill_asked::named(said))
}

/// `force` read on the person's line as said or, when that forces nothing,
/// on the line past the lamp's name ([`past_the_name`]): "Hey Lamp. Remind
/// me in ten minutes to stretch.", or "Hey, Lynn, remind me …" on a line
/// that names the lamp. On lamp-52e6 on 20 Nov (#8022) the gates' timer
/// and reminder asks said `calls=none`. Every first-round force that reads
/// its ask at the line's opening goes through this one reading, so none
/// drifts from another; a line said to a person ("Hey, Anna, …") is read
/// as said. The line past the name is asked alone: these forces read only
/// the last message.
pub(crate) fn forced_past_the_name(force: net::Force) -> net::Force {
    Arc::new(move |messages: &[Message]| {
        force(messages).or_else(|| {
            let last = messages.last().filter(|message| message.role == "user")?;
            force(&[Message::user(past_the_name(last.words()?)?)])
        })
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
    /// The line before it in this session and how long after that one's
    /// end it began, or, when its sound or words began with the line just
    /// before it, that line's own (`PAI_JOIN_CUT_WORDS`): a chain goes on
    /// across a line folded into the next.
    link: Option<(u64, Duration)>,
    /// When it began by the engine's clock, or, folded, when the line it
    /// began with did: where a chain's piece is timed from
    /// ([`CHAIN_MOST_FOR`]).
    began: Instant,
}

/// A spoken request's words, kept while it is answered ([`Shared::in_flight`],
/// [`Shared::cut`]).
#[derive(Clone)]
struct Carried {
    request: u64,
    /// Its words, oldest first: one part, or with `PAI_JOIN_CUT_WORDS` the
    /// chain of lines cut short before it and then its own.
    parts: Vec<Part>,
    at: Instant,
    /// The request whose line said these words: `request`'s own, or, for
    /// words answered in a held line's place, the line they came from. A
    /// join compares that line's speaker, never the held line's
    /// ([`joined_with_cut`]).
    said_by: u64,
    /// Links of the chain no line's verdict has judged one person's yet,
    /// the earlier request and the later: a line cut short before it was
    /// asked ([`Engine::chain_heard`]), or one cut while its join waited.
    unchecked: Vec<(u64, u64)>,
}

/// The known person every part of `parts` was settled as said by, seen or
/// read as carried ([`crate::memory_scope::said_line`]), the same one for
/// all; `None` for none, or any part unsettled or another's.
fn said_saying(parts: &[Part]) -> Option<String> {
    let mut said = parts
        .iter()
        .map(|part| crate::memory_scope::said_line(part.request).map(|(person, _)| person));
    let first = said.next()??;
    said.all(|person| person.as_deref() == Some(first.as_str()))
        .then_some(first)
}

#[cfg(test)]
mod said_saying_tests {
    use super::*;

    /// lamp-0c4e, 10 Nov: words read as a carried person's are theirs for
    /// a held line answering them, as words seen said are; a chain only
    /// when every part was settled as the same person's, seen or read.
    #[test]
    fn words_are_said_by_a_person_only_when_every_part_was_settled_as_theirs() {
        use crate::memory_scope::{SaidAs, mark_said_line};
        let part = |request| Part {
            request,
            text: "what do I like to drink".into(),
            at: Instant::now(),
            lines: 1,
        };
        let (read, seen, unsettled, other) = (9_211, 9_212, 9_213, 9_214);
        mark_said_line(read, Some(("p-a", SaidAs::ReadCarried)));
        mark_said_line(seen, Some(("p-a", SaidAs::Seen)));
        mark_said_line(other, Some(("p-b", SaidAs::ReadCarried)));
        assert_eq!(said_saying(&[part(read)]).as_deref(), Some("p-a"));
        assert_eq!(
            said_saying(&[part(read), part(seen)]).as_deref(),
            Some("p-a")
        );
        assert_eq!(said_saying(&[part(read), part(unsettled)]), None);
        assert_eq!(said_saying(&[part(read), part(other)]), None);
        assert_eq!(said_saying(&[]), None);
    }
}

/// One line's words in a chain cut short ([`Carried::parts`]): its request,
/// its words, when its line began by the engine's clock, and how many lines
/// they are (two when its sound or words began with the line before it).
#[derive(Clone)]
struct Part {
    request: u64,
    text: String,
    lines: u16,
}

impl Carried {
    /// `request`'s own `text`, said by `said_by`.
    fn own(request: u64, text: String, said_by: u64) -> Self {
        Self {
            request,
            parts: vec![Part {
                request,
                text,
                lines: 1,
            }],
            at: Instant::now(),
            said_by,
            unchecked: Vec::new(),
        }
    }

    /// All its words, oldest first.
    fn text(&self) -> String {
        words_of(&self.parts)
    }
}

/// The words of `parts`, oldest first, one space between.
fn words_of(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|part| part.text.trim())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A stop to be told beside a request's chat ([`crate::provider_worker::STOPPED_NOTE`]).
#[derive(Clone, Copy)]
struct StopToTell {
    request: u64,
    /// When the request that carried `after_stop` began: told only within
    /// [`crate::not_speech::TELL_STOP_WITHIN_US`] of it, as the coordinator
    /// tells it.
    since: tokio::time::Instant,
    /// Its request's chat was asked with it.
    asked: bool,
}

/// The wait's sounds, rendered once by [`Services::speak`] and kept in
/// memory; none is written anywhere.
#[derive(Default)]
struct Cues {
    clips: Mutex<Vec<Vec<i16>>>,
    rendering: AtomicBool,
    pause: ahead::Pause,
    /// The clip played last, so the next is another.
    last: AtomicU64,
}

impl Cues {
    /// Render the sounds the first time a turn may need them.
    fn render(self: &Arc<Self>, services: &Arc<dyn Services>) {
        if self.pause.on() || self.rendering.swap(true, Ordering::AcqRel) {
            return;
        }
        let cues = self.clone();
        let services = services.clone();
        tokio::spawn(async move {
            for words in CUE_WORDS {
                let mut clip = Vec::new();
                let mut speech = services.speak(words.to_owned());
                while let Some(Ok(packet)) = speech.next().await {
                    clip.extend(packet);
                    if clip.len() >= CUE_MOST_SAMPLES {
                        break;
                    }
                }
                if let Ok(mut clips) = cues.clips.lock()
                    && !clip.is_empty()
                {
                    clips.push(soft(clip));
                }
            }
            // None came (speech failed): tried again at a later turn.
            if cues.clips.lock().is_ok_and(|clips| clips.is_empty()) {
                eprintln!(
                    "pai-voice second: the wait's sounds could not be said; trying again at the next turn after {} s",
                    cues.pause.failed().as_secs()
                );
                cues.rendering.store(false, Ordering::Release);
            }
        });
    }

    /// The next sound, never the one played last; none until rendered.
    fn next(&self) -> Option<Vec<i16>> {
        let clips = self.clips.lock().ok()?;
        if clips.is_empty() {
            return None;
        }
        let index = (self.last.fetch_add(1, Ordering::Relaxed) as usize + 1) % clips.len();
        clips.get(index).cloned()
    }
}

/// [`DOWN_LINE`] and [`DOWN_LINE_AGAIN`], rendered by [`Services::speak`]
/// after a turn, while the relay answers, and kept in memory, so they can be
/// said when the chat no longer does.
#[derive(Default)]
struct DownLine {
    clip: Mutex<Option<Vec<i16>>>,
    again: Mutex<Option<Vec<i16>>>,
    cannot: Mutex<Option<Vec<i16>>>,
    /// [`DOWN_LINE_LIMIT`].
    limit: Mutex<Option<Vec<i16>>>,
    rendering: AtomicBool,
    pause: ahead::Pause,
}

impl DownLine {
    /// Each line rendered in `language`, the owner's (`None`: English).
    fn render(
        self: &Arc<Self>,
        services: &Arc<dyn Services>,
        language: Option<crate::language::Language>,
    ) {
        if self.pause.on() || self.rendering.swap(true, Ordering::AcqRel) {
            return;
        }
        let line = self.clone();
        let services = services.clone();
        tokio::spawn(async move {
            // Each clip rendered until it is kept: one that failed (the
            // short one alone, say) is asked again after the next turn, and
            // the ones kept are not rendered again (Third's P2 on #3771).
            let missing =
                |slot: &Mutex<Option<Vec<i16>>>| slot.lock().is_ok_and(|kept| kept.is_none());
            for (slot, text) in [&line.clip, &line.again, &line.cannot, &line.limit]
                .into_iter()
                .zip(DOWN_LINES)
            {
                if !missing(slot) {
                    continue;
                }
                let words = crate::language::fixed_in(language, text);
                let clip = render_line(&services, words).await;
                if clip.is_empty() {
                    continue;
                }
                if text == DOWN_LINE {
                    // The real length, for whether the cap ever cuts it
                    // (the reviewer on #1195).
                    eprintln!(
                        "pai-voice second: the down line is {} ms",
                        clip.len() as u64 * 1000 / 24_000
                    );
                }
                if let Ok(mut kept) = slot.lock() {
                    *kept = Some(clip);
                }
            }
            if [&line.clip, &line.again, &line.cannot, &line.limit]
                .into_iter()
                .any(missing)
            {
                eprintln!(
                    "pai-voice second: a down line could not be said; trying again at the next line after {} s",
                    line.pause.failed().as_secs()
                );
                line.rendering.store(false, Ordering::Release);
            }
        });
    }
}

/// The route's fixed answers ([`crate::spoken_stop::LINE`],
/// [`crate::cut_in_wordless::LINE`]), each rendered once in the owner's
/// language as the worker starts and kept in memory, so one is played at
/// once, never rendered after the cut it answers ([`render_fixed`] then).
#[derive(Default)]
struct FixedClips {
    clips: Mutex<Vec<(&'static str, Vec<i16>)>>,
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
        lines.retain(|line| self.kept(line).is_none());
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
                if kept.kept(english).is_some() {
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
                kept.keep(english, clip);
            }
            kept.rendering.store(false, Ordering::Release);
        });
    }

    /// `english`'s clip, if rendered.
    fn kept(&self, english: &str) -> Option<Vec<i16>> {
        let clips = self.clips.lock().ok()?;
        clips
            .iter()
            .find(|(line, _)| *line == english)
            .map(|(_, clip)| clip.clone())
    }

    fn keep(&self, english: &'static str, clip: Vec<i16>) {
        if let Ok(mut clips) = self.clips.lock()
            && !clips.iter().any(|(line, _)| *line == english)
        {
            clips.push((english, clip));
        }
    }
}

/// One of the route's fixed answers to `request` (`english`, said in the
/// owner's language), the model not asked: told as the lamp's words, kept
/// in the thread as theirs, and played as the lamp's words, never as a wait
/// sound, so the journal says its first answer audio (`why`) or that it
/// could not be said, and a line begun over it is begun over the lamp's
/// voice. From its clip rendered ahead ([`FixedClips`]) at once; if none
/// is kept, streamed from the voice as it comes, as the turn's piece (so a
/// piece that fails to start is asked again on a connection of its own),
/// and asked once more if it came with no sound. Before, it was rendered
/// whole after the cut and only then played: on lamp-06c1 on 30 Oct at
/// 15:53:43 the stop line, its voice slow, was still unplayed when a
/// wordless line replaced its turn 5 s later, and the person heard nothing.
async fn say_fixed(
    shared: &Shared,
    request: u64,
    (own, english): (pai_msgs::OwnLine, &'static str),
    why: &str,
) {
    shared.emit(ProviderOutput::OwnLine { request, own }).await;
    if play_fixed(shared, (request, Instant::now()), english, why, true).await {
        complete_fixed(shared, request).await;
    }
}

/// `request`, a line with no words that cut request `cut`'s answer mid-play,
/// says the rest of it in its place (#11514), told in the journal, and
/// marked so a line with no words that cuts the rest leaves it cut.
async fn say_rest_in_place(shared: &Shared, request: u64, cut: u64, rest: Vec<String>) {
    eprintln!(
        "pai-voice second: request {request}: a line with no words cut request {cut}'s answer: its {} words not yet played whole are said (#11514)",
        rest.iter()
            .map(|piece| piece.split_whitespace().count())
            .sum::<usize>()
    );
    shared.rest_said_by.store(request, Ordering::Relaxed);
    // An offer in the rest is answered after it, as this line's.
    crate::seen_yes::answered_in_place(cut, request);
    say_rest_of_cut(shared, request, rest).await;
}

/// The rest of an answer a line with no words cut (#11514), said for that
/// line from the voice, no chat asked, and kept in the thread as the lamp's
/// words, as a fixed line is: so a later cut keeps what was heard of it.
async fn say_rest_of_cut(shared: &Shared, request: u64, rest: Vec<String>) {
    let most = crate::say::tts_cache::MOST_FRAMES as usize;
    let heard_at = Instant::now();
    for (at, piece) in rest.iter().enumerate() {
        // Each piece after the first after a space, as an answer's are.
        let piece = if at == 0 {
            piece.trim().to_owned()
        } else {
            format!(" {}", piece.trim())
        };
        if play_words(
            shared,
            (request, heard_at),
            (&piece, None, most),
            "#11514",
            true,
        )
        .await
        .is_none()
        {
            return;
        }
    }
    complete_fixed(shared, request).await;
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

/// [`say_fixed`]'s line, its turn not ended: told, kept and played, from its
/// clip when rendered ahead. With `kept_words` false (a bridge before an
/// answer said again), its sound counts in what was heard but its words are
/// never said again after a later cut. False when the turn is gone.
async fn play_fixed(
    shared: &Shared,
    (request, heard_at): (u64, Instant),
    english: &'static str,
    why: &str,
    kept_words: bool,
) -> bool {
    let line = shared.fixed(english);
    let kept = shared.fixed_clips.kept(english);
    match play_words(
        shared,
        (request, heard_at),
        (line, kept, DOWN_LINE_MOST_SAMPLES),
        why,
        kept_words,
    )
    .await
    {
        None => false,
        Some((_, whole)) => {
            // Kept for the next time only when said whole.
            if let Some(clip) = whole {
                shared.fixed_clips.keep(english, clip);
            }
            true
        }
    }
}

/// [`play_fixed`]'s words `line`: from `kept`, its clip rendered ahead,
/// else streamed from the voice, at most `most` samples. None when the
/// turn is gone; else how many samples played, and the clip when it was
/// streamed whole (for its keeper to keep). The care line (#7689) is
/// played this way too.
async fn play_words(
    shared: &Shared,
    (request, heard_at): (u64, Instant),
    (line, kept, most): (&str, Option<Vec<i16>>, usize),
    why: &str,
    kept_words: bool,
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
                .speak_for(line.to_owned(), net::Turn { request, heard_at });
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
    /// An answer's first sound just came from the voice: the sounds made
    /// ahead that are still missing are asked for at the next line, whatever
    /// their wait ([`ahead::Pause`]), so a usage limit raised early is found
    /// at once. Never at a chat's answer, which says nothing of the voice.
    fn asks_ahead_again(&self) {
        self.fixed_clips.pause.end();
        self.care_pause.end();
        if let Some(cues) = &self.cues {
            cues.pause.end();
        }
        if let Some(down) = &self.down {
            down.pause.end();
        }
    }
}

impl Shared {}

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

/// At most [`CUE_MOST_SAMPLES`], at half the reply's level (about -6 dB),
/// its end faded out.
fn soft(mut clip: Vec<i16>) -> Vec<i16> {
    clip.truncate(CUE_MOST_SAMPLES);
    for sample in &mut clip {
        *sample /= 2;
    }
    let len = clip.len();
    let fade = CUE_FADE_SAMPLES.min(len);
    for (index, sample) in clip[len - fade..].iter_mut().enumerate() {
        *sample = (i32::from(*sample) * (fade - index) as i32 / fade as i32) as i16;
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

/// Why the answer to the lamp's name alone is held back in the night's
/// sleep ([`Engine::resting_through_sounds`]).
const NIGHT_REST_HELD: &str = "only the lamp's name, and the lamp asleep for the night: it stirs and is not woken by its own answer (PAI_REST_THROUGH_SOUNDS)";

/// Why the answer to the lamp's name alone is held back by day with
/// [`Engine::looking_at_its_name`]: the lamp looks and says nothing.
const NAME_LOOKS_HELD: &str = "only the lamp's name: the lamp looks and says nothing, and a line within 5 s is said by it (PAI_NAME_ALONE_LOOKS)";

/// Whether the lamp's name alone is held back and only stirs or turns the
/// lamp, its window the stir's hold ([`NIGHT_NAME_CARRIES_FOR`]): asleep
/// for the night ([`Engine::resting_through_sounds`]), or by day with
/// [`Engine::looking_at_its_name`]. Which of the two, for the journal.
fn name_alone_held(shared: &Shared) -> Option<&'static str> {
    if shared.night_rest.as_ref().is_some_and(|night| night()) {
        Some(NIGHT_REST_HELD)
    } else {
        shared.name_alone_looks.then_some(NAME_LOOKS_HELD)
    }
}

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
    /// Onboarding's sentence (#1803): its words are counted, never asked
    /// of the model nor kept ([`ProviderInput::CountOnly`]).
    count_only: AtomicBool,
    /// Begun while onboarding waits for a call (#3504): only the lamp's
    /// name supplies setup evidence ([`ProviderInput::StepCall`]).
    step_call: AtomicBool,
    setup_input: Mutex<Option<crate::provider_worker::SetupCapture>>,
    /// A cut-in's stop phrase, heard by the stop words while its commit
    /// waited for them ([`ProviderInput::StopWords`], #5076).
    stop_words: Mutex<Option<String>>,
    /// Its sound or words began with the line just before it.
    folded: bool,
    /// Begun while the lamp's answer could be heard, not only over its wait
    /// sound (`Start`'s `over_the_lamps_voice`): judged for its echo
    /// ([`Engine::holding_own_echo`]).
    over_the_lamps_voice: bool,
    /// The request whose answer it cut as it began (`Start`'s
    /// `heard_of_cut`): its echo has no end run (#8570, S6).
    cut_of: Option<u64>,
    /// The words of the answer it cut not yet played whole
    /// ([`crate::said_as_heard::unheard`]), taken as it began: said after
    /// all when it ends with no words (#11514), piece by piece. None when
    /// it cut nothing, was not begun over the lamp's voice (a Stop's cut
    /// handed on, the wait sound alone), nothing of that answer had played,
    /// or that answer was not a spoken line's, whole ([`Engine::unheard_of`]).
    rest_of_cut: Option<Vec<String>>,
    /// Begun while the line before it, the lamp's name, waited for it
    /// (`PAI_SECOND_NAME_CARRIES`): said by that name when one person said
    /// both ([`said_by_the_name`]); taken by its task.
    name_of: Mutex<Option<NameWait>>,
    /// When its End came, by the runtime's clock (`PAI_SECOND_NAME_CARRIES`).
    ended_at: Mutex<Option<tokio::time::Instant>>,
    /// Whether its words are back, and, when the line after it began first
    /// and waits for them, where they go ([`NameWords::Coming`]).
    words_back: Mutex<(bool, Option<tokio::sync::oneshot::Sender<Option<NameCame>>>)>,
    /// All its sound went first in the line after it, whose words hold its
    /// own ([`Engine::hear_out`]).
    in_the_next: AtomicBool,
    /// Said by the lamp's name before it ([`said_by_the_name`],
    /// `PAI_SECOND_NAME_CARRIES`): its words are two lines in a chain. It
    /// goes on only from the name, never from a line before the name, often
    /// the end of other talk (reviewer-three's P2, 23 Oct).
    name_carried: AtomicBool,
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

/// What a line that was only the lamp's name is asked as when no words of
/// it came back: the name the coordinator heard, as Live's model hears it.
/// The attention judges such a line by these words too
/// (`attention::opens_with_the_name`, `PAI_NAME_HEY_ONLY`).
pub(crate) const CALLED_WORDS: &str = "Lamp.";

fn called_words() -> String {
    if crate::call_name::robot().is_some() {
        format!("{}.", crate::call_name::name())
    } else {
        CALLED_WORDS.to_owned()
    }
}
/// Acknowledge a call without repeating a private offer or saying yes.
pub(crate) const CALL_ACK: &str = "I'm here.";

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
        || crate::attention::only_the_name_as_written(text, crate::language::at_start())
}

/// The lamp's name as speech-to-text wrote it for a played "Hey Lamp.",
/// "Hi Lamp." or "Hello Lamp." on lamp-9adf, build 20165, 13 Dec (#9784,
/// `PAI_SHORT_LINE_TEXT`). Each was answered at once, and 5 of these
/// lines' replies landed on the question said after them: "Hello,
/// ma'am." (3), "Aram.", "Alam." (a 6th, "Hang on.", is a stop phrase and
/// stays one). Source: Alex's journal, B1-B3 of
/// `~/lamp-rows/seventh-9784/out-9adf-1213-201155-live`, its heard words in
/// `~/lamp-rows/seventh-9784/shorttext-alex-all.txt` (6 of 6 O1s). "Lam." is here too: a short line of it is not caught
/// as the name when no call's wait ended it ([`name_first`] needs "Lamp").
/// Never "lamb": "Lamb." answers "chicken or lamb?" (the Reviewer-lead's P2-1
/// on #10037).
const NAME_HEARD_AS: &[&str] = &["lam", "alam", "aram", "halan", "ma'am", "ma\u{2019}am"];

/// Whether a line is only the lamp's name as misheard ([`NAME_HEARD_AS`]),
/// after calling greetings at most ([`crate::attention::HEY_GREETINGS`]:
/// hey, hi, hello): "Hello, ma'am.", "Hey, Lam.", "Alam.". Never after
/// "ok", "okay" or "oh", said all day ("Okay, ma'am."), nor a line with
/// another word ("Thank you, ma'am.", "Lamb for dinner tonight?") nor a
/// question ("Ma'am?").
fn name_heard_as(text: &str) -> bool {
    if crate::call_name::robot().is_some() {
        return false;
    }
    if text.contains('?') {
        return false;
    }
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '\u{2019}'))
        .filter(|word| !word.is_empty())
        .collect();
    let is = |word: &&str, list: &[&str]| list.iter().any(|known| word.eq_ignore_ascii_case(known));
    let greetings = words
        .iter()
        .take_while(|word| is(word, crate::attention::HEY_GREETINGS))
        .count();
    matches!(&words[greetings..], [word] if is(word, NAME_HEARD_AS))
}

/// The most words of a line whose heard text `PAI_SHORT_LINE_TEXT`
/// journals ([`short_line_text`]).
pub(crate) const SHORT_LINE_MOST_WORDS: usize = 3;

/// The most characters of that text journaled ([`short_line_text`]).
pub(crate) const SHORT_LINE_MOST_CHARS: usize = 80;

#[cfg(test)]
thread_local! {
    /// The heard words each `PAI_SHORT_LINE_TEXT` journal line carried on
    /// this thread, for tests.
    pub(crate) static SHORT_LINES_JOURNALED: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A line's heard text to journal under `PAI_SHORT_LINE_TEXT`: only for a
/// line of 1 to [`SHORT_LINE_MOST_WORDS`] words, trimmed and cut to
/// [`SHORT_LINE_MOST_CHARS`] characters; `None` for any longer line.
fn short_line_text(text: &str) -> Option<String> {
    let words = text
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '\u{2019}'))
        .filter(|word| !word.is_empty())
        .count();
    (1..=SHORT_LINE_MOST_WORDS)
        .contains(&words)
        .then(|| text.trim().chars().take(SHORT_LINE_MOST_CHARS).collect())
}

/// The most words a greeted name may have ([`greeted_name_alone`]).
const GREETED_NAME_MOST: usize = 4;

/// Whether a line's words are only the lamp's name after greetings the
/// attention passes over ([`crate::attention::GREETINGS`]) that include a
/// calling one ([`crate::attention::HEY_GREETINGS`]: "Hi Lamp.", "Hello,
/// Lamp.", "Oh hi Lamp", "Hey hey Lamp"), the name perhaps said twice
/// ("Hi Lamp, Lamp.") or heard as "Lamb" after it ("Hi Lamb."), at most
/// [`GREETED_NAME_MOST`] words, set off as a call
/// ([`crate::attention::begins_with_the_name`]); and [`name_alone`]
/// (`PAI_NAME_ALONE_GREETED`, #9995). Never a line with any other word
/// ("Hi Lamp, what time is it?", "Hello there", "Lamp is broken"), nor a
/// bare "Lamb." or "Okay, lamb.": "ok", "okay" and "oh" are everyday words,
/// and "lamb" is food (#2191's "Lamb for dinner tonight?"; the
/// Reviewer-lead's P2-1 on #10037).
fn greeted_name_alone(text: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.alone(text);
    }
    if name_alone(text) {
        return true;
    }
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '\u{2019}'))
        .filter(|word| !word.is_empty())
        .collect();
    let is = |word: &&str, list: &[&str]| list.iter().any(|known| word.eq_ignore_ascii_case(known));
    let greetings = words
        .iter()
        .take_while(|word| is(word, crate::attention::GREETINGS))
        .count();
    let called = words[..greetings]
        .iter()
        .any(|word| is(word, crate::attention::HEY_GREETINGS));
    let names = &words[greetings..];
    words.len() <= GREETED_NAME_MOST
        && called
        && !names.is_empty()
        && names
            .iter()
            .all(|word| is(word, &[net::key_terms::NAME, "lamb"]))
        && crate::attention::begins_with_the_name(text)
}

/// Whether a line the coordinator ended as only the lamp's name (`Called`)
/// is still only a call by its heard words (`PAI_CALL_WORDS_OVER_WAIT`,
/// #8073): none came back; they are the name alone ([`name_alone`], "Hey
/// Lamp"), or the coordinator's reading of it
/// ([`crate::attention::only_the_name`], "Hello Lamp?"); or one word, the
/// name misheard ("Life.", asked as [`CALLED_WORDS`]). Words past the name
/// ("Lamp, yes.", "Lamp. So") are no call: the line is judged by them.
fn call_stands(text: &str) -> bool {
    text.trim().is_empty()
        || name_alone(text)
        || crate::attention::only_the_name(text)
        || past_a_greeting(text).len() <= 1
}

/// The most words a short line may have after the lamp's name and still
/// wait for the line after it ([`name_first`]).
const NAME_FIRST_MORE: usize = 3;

/// Whether a line is short and begins with the lamp's name, set off as a
/// call ([`crate::attention::begins_with_the_name`]), with at most
/// [`NAME_FIRST_MORE`] words after it: "Lamp. So", "Lamp, can", "Hey Lamp,
/// what's"; and the name alone ([`name_alone`]). Not "Lamp is broken.",
/// nor a line whole as it is ([`whole_already`]), which is answered at
/// once (`PAI_SECOND_NAME_CARRIES`).
fn name_first(text: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.alone(text)
            || robot.after_call(text).is_some_and(|rest| {
                rest.split_whitespace().count() <= NAME_FIRST_MORE && !whole_already(text)
            });
    }
    let words = past_a_greeting(text);
    words
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case(net::key_terms::NAME))
        && words.len() <= 1 + NAME_FIRST_MORE
        && !whole_already(text)
        && crate::attention::begins_with_the_name(text)
}

/// Whether a line begins with the lamp's name, set off as a call at its
/// start ([`crate::attention::begins_with_the_name`]: "Lamp, …", "Hey Lamp
/// …"), however many words follow: such a line is never held as a short
/// sound (#4449: "Lamp, can you tell me", four words past the name, was;
/// since #7834 with any switch). Never the name later in a line ("Turn the
/// lamp off", a television's "…the lamp is…"), nor "Lamp is broken", where
/// it is not set off. Its own check: [`name_first`] and [`NAME_FIRST_MORE`],
/// the name's carry (`PAI_SECOND_NAME_CARRIES`), stay as they are, and the
/// rule still judges the line as before (a repeat of the line before's end
/// stays no call, `PAI_NAME_REPEAT_NOT_A_CALL`).
fn name_at_start(text: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.called(text);
    }
    past_a_greeting(text)
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case(net::key_terms::NAME))
        && crate::attention::begins_with_the_name(text)
}

/// Whether a line is whole as it is, so never waits for the line after it
/// (`PAI_SECOND_NAME_CARRIES`, El's P2 on the branch: "Lamp, stop."
/// waited 2.5 s): a stop or "never mind" ([`says_stop`], the stop words'
/// one list); a question past the name ("Lamp, what?"); or two words or
/// more past the name ending a sentence ("Lamp, lights off."). This route
/// has no turn-end verdict for its lines, and no verb list: a sentence's
/// end over two words is the simplest bound that keeps "Lamp. So",
/// "Lamp, can" and "Lamp. So." waiting.
fn whole_already(text: &str) -> bool {
    let (text, past) = match crate::call_name::robot().and_then(|robot| robot.after_call(text)) {
        Some(rest) => (rest, rest.split_whitespace().count()),
        None => (text, past_a_greeting(text).len().saturating_sub(1)),
    };
    let end = text.trim_end();
    says_stop(text) || past >= 1 && end.ends_with('?') || past >= 2 && end.ends_with(['.', '!'])
}

impl Shared {
    /// `english`, a fixed line, in the owner's language
    /// (`language::FIXED_LINES`), English where none is chosen.
    fn fixed(&self, english: &'static str) -> &'static str {
        crate::language::fixed_in(self.language, english)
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
    /// The coordinator's call whose words were not back when the next line
    /// began, kept running for them (`PAI_SECOND_NAME_CARRIES`,
    /// [`NameWords::Coming`]): it says and keeps nothing. Let go at the
    /// next start or a stop.
    superseded: Option<Turn>,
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
                answered_at: Mutex::new(None),
                said_until_us: AtomicU64::new(0),
                stopped_until_us: AtomicU64::new(0),
                rest_said_by: AtomicU64::new(0),
                words_whole: AtomicU64::new(0),
                unstarted: Mutex::new((0, std::collections::VecDeque::new())),
                said: Mutex::new((0, Vec::new(), crate::not_speech::CallsLeftOut::new())),
                sequence: AtomicU64::new(0),
                out,
                heed: None,
                opened: None,
                verdicts: None,
                decisions: None,
                exchanges: None,
                hosted: Mutex::new(None),
                begin: begin_limits(false),
                measure_stages: false,
                hearing: None,
                line_heard: None,
                line_voiced: None,
                voiced: Mutex::new(None),
                words_back: None,
                every_line: None,
                each_start: None,
                settled: None,
                overtaken: Arc::default(),
                asked: None,
                sound_carries: None,
                simple_call: false,
                cues: None,
                tool_cued: Mutex::new(None),
                down: None,
                limit_local: false,
                language: crate::language::at_start(),
                spoken_stop_ends: false,
                task_stops: false,
                wordless_asks: false,
                private_now: AtomicBool::new(true),
                setup_authority: Mutex::new(None),
                fixed_clips: Arc::default(),
                care_pause: Arc::default(),
                heard_last: Mutex::new(None),
                lamp_said: Mutex::new((0, String::new())),
                stop_untold: Mutex::new(None),
                cut_to_a_person: false,
                conversation_alone: None,
                apps_by_words: None,
                busy: None,
                name_sounded: None,
                name_led: None,
                did: None,
                words_heard: None,
                unfinished_words: false,
                #[cfg(test)]
                tools_journal: None,
                keep_listener: false,
                open_name: false,
                name_carries: false,
                called_name_joins: false,
                call_words_over_wait: false,
                night_rest: None,
                name_alone_looks: false,
                name_alone_greeted: false,
                short_line_text: false,
                name_waits: Mutex::new(None),
                held_call: Mutex::new(None),
                name_refused: Mutex::new(None),
                one_speaker: None,
                name_rule: None,
                wordless_by_own_words: false,
                name_in_line: None,
                own_echo: false,
                care: None,
                spare: Mutex::new(None),
                sent_write: Mutex::new(Vec::new()),
                write_sent_in: Mutex::new(None),
                spares: AtomicU64::new(0),
                warmed: Mutex::new(None),
                begun: Mutex::new(None),
                wait_sound_only: Mutex::new(None),
                in_flight: Mutex::new(None),
                kept_round: Mutex::new(None),
                kept_answer: Mutex::new(None),
                kept_said: Mutex::new(None),
                kept_in_place: Mutex::new(None),
                cut_heard: Mutex::new(None),
                phrases: crate::phrases::shared(),
                marked: AtomicU64::new(u64::MAX),
                answered_request: Mutex::new(None),
                cut: Mutex::new(None),
                let_out: Mutex::new(VecDeque::new()),
                held_last: Mutex::new(None),
                asked_last: Mutex::new(None),
                same_speaker: None,
                unsay_joined: None,
                first_words: None,
                speaking: None,
                forget_sight: None,
                remember_speaker: false,
                enrollment_sight: None,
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
            superseded: None,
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
        if self.privacy.replace(now).is_some_and(|was| was != now) {
            // Nor is a line over before its words were in heard to its end.
            self.heard_out.clear();
            self.shared.overtaken.let_go(u64::MAX);
            if let Ok(mut proof) = self.shared.setup_authority.lock() {
                *proof = None;
            }
            if crate::onboarding::walk_v2::on() {
                crate::onboarding::walk_v2::clear_confirmation();
            }
            // A write read back and waiting for its send goes too
            // (Thirteen's P2 on #5968).
            crate::services::forget_waiting();
            if self.shared.remember_speaker {
                crate::remember_speaker::forget();
                if let Some(eyes) = &self.shared.enrollment_sight {
                    eyes.forget();
                }
            }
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

    /// A request scope for `request` in `scope`, as [`Self::memory_scope`]
    /// admits one; `None` without a memory.
    fn scope_of(
        &self,
        request: u64,
        session: u64,
        scope: crate::memory_scope::ScopeSnapshot,
    ) -> Option<crate::memory_scope::RequestScope> {
        self.memory.as_ref().map(|(worker, _)| {
            crate::memory_scope::RequestScope::new(
                crate::memory_scope::RequestKey {
                    worker: *worker,
                    session,
                    request,
                },
                scope,
            )
        })
    }

    /// Carry only the exact long make's original spoken scope into its own
    /// whole-news turn. Presence confirms continuity; it does not identify a
    /// new speaker or widen a room request. Unknown continuity stays Room.
    fn long_make_scope(
        &self,
        request: u64,
        session: u64,
    ) -> Option<crate::memory_scope::RequestScope> {
        let asker = crate::tools::walk_runtime::news_asker(request)?;
        let now = Instant::now();
        let seen_now = match &self.memory {
            Some((_, cache)) if self.memory_camera_allowed => cache.snapshot(now),
            _ => crate::memory_scope::ScopeSnapshot::room(),
        };
        let eyes = self.shared.speaking.as_ref().map(|(eyes, known)| {
            let face = eyes.known_with_boot(known).map(|(_, face)| face);
            (eyes.clone(), face)
        });
        let from = now
            .checked_sub(crate::speaking_faces::IN_VIEW_BEFORE)
            .unwrap_or(now);
        let continuous = asker_still_alone(
            &asker,
            &seen_now,
            eyes.as_ref()
                .map(|(eyes, face)| (eyes.as_ref(), face.as_deref())),
            from,
            now,
        ) || look_in_session(
            self.shared.session_person.as_deref(),
            &asker,
            (self.shared.clock)(),
        );
        continuous
            .then(|| self.scope_of(request, session, asker))
            .flatten()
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
    /// correction or rule runs on it, no yes but to a face rename held for
    /// them (`PAI_NAMES_RENAME_YES`, #6859), and it is never journalled. A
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

    /// Where a held setup save reads what was said ([`HeldSave`]), in
    /// place of the thread's window.
    #[cfg(test)]
    pub(crate) fn reading_said_from(mut self, window: SaidWindow) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.said_window = Some(window);
        self
    }

    /// Where a held rename reads what was played of a cut answer, in place
    /// of the thread ([`CutWindow`]).
    #[cfg(test)]
    pub(crate) fn reading_cut_from(mut self, window: CutWindow) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.cut_window = Some(window);
        self
    }

    /// Opt-in enrollment uses only the face seen speaking the exact audio
    /// interval. Missing eyes leaves it enabled but unable to save a face.
    pub fn remembering_speaker(
        mut self,
        on: bool,
        eyes: Option<Arc<crate::speaking_faces::SpeakingFaces>>,
    ) -> Self {
        let shared = Arc::get_mut(&mut self.shared).expect("configured before admission");
        shared.remember_speaker = on;
        shared.enrollment_sight = on.then_some(eyes).flatten();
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

    /// With `PAI_SHORT_REPLIES_CARRY` (#8772): a checked sound with a word
    /// in it is judged as a line when `going_on` says a conversation with the
    /// lamp is going on, whatever the lamp last said: "Two." after "Ready
    /// when you are!" in a doubling game (lamp-74ff, 26 Nov 21:00). Before
    /// any turn only.
    pub fn carrying_short_sounds_in_conversation(mut self, going_on: Asked) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.sound_carries = Some(going_on);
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

    /// A spoken line whose words end before a name ("Hey Lamp, my name
    /// is", [`crate::known_faces::opens_a_name`]) is answered no sooner
    /// than [`OPEN_NAME_WITHIN`] after its end (#2135; the worker always
    /// asks for it, a test may not): the name said next then goes on from it, and the two are
    /// answered as one line. On lamp-4ace "my name is" and 400 ms of quiet
    /// ended a line, the name came 9 ms after, and the lamp answered "my
    /// name is" alone (the first builder on #1722 at 02:16). A newer line
    /// ends the wait with the request; with none, it is answered as it is.
    /// Before any turn only.
    pub fn waiting_for_a_name(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.open_name = on;
        }
        self
    }

    /// With `PAI_REST_THROUGH_SOUNDS=on` (#1672, #4285): `night` says
    /// whether the lamp is asleep for the night now, resting through
    /// sounds. Then a line that is only the lamp's name, answered as a call
    /// otherwise ("Yes?"), is held back: its answer would wake the lamp,
    /// where the first builder's call on #4285 is that a bare name only
    /// stirs it and a line going on from the name wakes it. On lamp-06c1 at
    /// 03:20 on 4 Nov, "Lamp." alone was answered as a call once the name's
    /// wait was over, and the answer woke the lamp fully. Asked when the
    /// line would be answered, after the name's wait. Before any turn only.
    pub fn resting_through_sounds(mut self, night: NightRest) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.night_rest = Some(night);
        }
        self
    }

    /// With `PAI_NAME_ALONE_LOOKS=on` (#9784): by day as at night, a line
    /// that is only the lamp's name is held back, not answered ("Yes?"):
    /// the lamp only looks, as pai-body turns to the name. A line begun
    /// within the stir's hold ([`NIGHT_NAME_CARRIES_FOR`]) is said by it
    /// and answered. Answered at 2.5 s, the name's reply landed on the
    /// question said after a pause (Finn, 9 Dec: 10 of B's 102 known bad
    /// moments in 2.792 scene-hours, #9784 c7537861290).
    /// Needs [`Engine::carrying_the_name`]. Before any turn only.
    pub fn looking_at_its_name(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.name_alone_looks = on;
        }
        self
    }

    /// With `PAI_NAME_ALONE_GREETED=on` (#9995): a line whose words are only
    /// the lamp's name after a calling greeting ("Hi Lamp.", "Hello,
    /// Lamp.", "Oh hi Lamp", "Hi Lamb."; never a bare "Lamb." or "Okay,
    /// lamb."; [`greeted_name_alone`]) is the name alone, as a call.
    /// [`name_alone`] passes over "hey" and "ok" only, so in the 20 s
    /// window, where no call's wait ends the line and the coordinator sends
    /// no `Called`, "Hi Lamp." is answered at once as a window line (the
    /// code's behaviour, shown by the test; no such line is known to have
    /// been heard). With it, it waits for the line after it as a call does,
    /// and with [`Engine::looking_at_its_name`] it is held, a look and no
    /// reply. Seventh's 5 window talk-overs on Finn (of B-9941's 11) had
    /// heard word counts 3, 2, 2, 1, 1 (oc_dbg.py over the B1 blocks); their
    /// text was not kept. The two 1-word cases are a misheard name this does
    /// not catch; whether the 2-3-word ones were greeted names is not known.
    /// Needs [`Engine::carrying_the_name`]. Before any turn only.
    pub fn greeting_its_name(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.name_alone_greeted = on;
        }
        self
    }

    /// With `PAI_SHORT_LINE_TEXT=on` (#9784): a line of at most
    /// [`SHORT_LINE_MOST_WORDS`] words that is answered, not held as the
    /// name alone, has its heard words journaled, at most
    /// [`SHORT_LINE_MOST_CHARS`] characters ([`short_line_text`]). It
    /// journals heard text, so it is a privacy switch: never in the product
    /// unit, only set by a kit's drop-in on a test lamp that hears synthetic
    /// voices and no person, and taken off at the kit's put-back. Scene B's
    /// replies to a call that landed on the question came from 2-word lines
    /// that were not "[hey] Lamp" ([`name_first`]), and which words they were
    /// is in no journal. Before any turn only.
    pub fn journaling_short_lines(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.short_line_text = on;
        }
        self
    }

    /// A spoken line that is only the lamp's name ([`name_alone`]), short
    /// and begun with it ([`name_first`]), or that the coordinator says was
    /// only the name ([`ProviderInput::Called`]), is never held as a short
    /// sound, and its answer waits up to [`NAME_CARRIES_FOR`] after its end
    /// (`PAI_SECOND_NAME_CARRIES=on`). A line begun in that wait, in the
    /// same session, drops the name's request and is said by the name: the
    /// rule judges it with the name's words before its own (or "Lamp, "
    /// for a name misheard) and its window from the name's first sound,
    /// and it is asked so. Not when the eyes saw a face speak it that they
    /// did not see say the name. With none, the name alone is answered as
    /// a call ([`crate::provider_worker::CALLED_NOTE`]), a short line as it
    /// is. Before any turn only.
    pub fn carrying_the_name(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.name_carries = on;
        }
        self
    }

    /// `PAI_CALLED_NAME_JOINS` (#9784), with `PAI_SIMPLE_CALL` and
    /// [`Self::carrying_the_name`]: a line begun in the wait of a name whose
    /// own line the rule lets out as a call (pai-name heard it at its
    /// start), and that nothing tells apart from it (no two faces seen
    /// speaking them, no two voice prints), is said by the name, as the
    /// rule carries any line begun within 15 s of a call let out; without
    /// it, only the name is answered in its place ("Yes?") and the question
    /// is lost. Never asleep for the night. Before any turn only.
    pub fn joining_a_called_names_line(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.called_name_joins = on;
        }
        self
    }

    /// A line the coordinator ended as only the lamp's name (`Called`, its
    /// call's wait run out) stays a call only when its heard words are
    /// none, or only the name ([`call_stands`]); with words past the name
    /// it is judged by them, as a line begun with the name and no `Called`
    /// is (`PAI_CALL_WORDS_OVER_WAIT=on`, #8073: "Lamp, yes." to a held
    /// forget, its comma under the call's 200 ms pause, was told the model
    /// as a call and the yes lost). Every reading of the call on this route
    /// reads that one verdict. Before any turn only.
    pub fn judging_call_words(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.call_words_over_wait = on;
        }
        self
    }

    /// With [`Self::carrying_the_name`]: `same` says whether one person said
    /// the name and the line after it (`worker::Heeding::one_speaker`, the
    /// join's judgement), and `kept` keeps each of the two for it before
    /// the rule judges either. Without it the name never carries. Before
    /// any turn only.
    pub fn telling_one_speaker(mut self, same: SameSpeaker, kept: LineKept) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.one_speaker = Some((same, kept));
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

    /// A line that was only the lamp's name, with no words back, is judged
    /// by the rule with its own empty words, so the call word put in for it
    /// never counts as "its words calling it" (#8114; the worker always
    /// asks for it, a test may not).
    pub fn judging_a_wordless_call_by_its_words(mut self) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.wordless_by_own_words = true;
        }
        self
    }

    /// A line ended as a short sound, not heard as a short word, is no
    /// short sound when `best` says pai-name heard the name in it at its
    /// own bar ([`crate::called::LEAST_SCORE`], `pai-name --least`) or
    /// more: the rule judges it as any line (#7891). Without it, as before.
    /// Before any turn only.
    pub fn knowing_the_name_in_a_line(mut self, best: wordless_call::BestHeard) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.name_in_line = Some(best);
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

    #[cfg(test)]
    pub(crate) fn measuring_provider_stages(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.measure_stages = on;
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

    /// Set the regional first-round deadline before any turn. The wait
    /// after a cue is the same in every region.
    pub fn in_china(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.begin = begin_limits(on);
        }
        self
    }

    /// A spoken turn's words are judged with `heed` before they are answered.
    /// Before any turn only: the turns share it.
    pub fn heeding(mut self, heed: Heed) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.heed = Some(heed);
        }
        self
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

    /// A line that cut the one before it short, that one's answer not yet
    /// heard, is asked with that one's words before its own, as one line,
    /// when `same` says one person said both (`PAI_JOIN_CUT_WORDS`): begun
    /// within [`JOIN_WITHIN`] of that one's end, in the same session.
    /// Let out, it is answered so; held, so are the words it cut short,
    /// which alone would be answered in its place. A line let out is also
    /// joined when `same` sees no sign of a second person
    /// ([`Joined::NoSecond`]); a held one is not. Otherwise as without it:
    /// in a two-person scene the second person's line let out is answered
    /// alone, and that one's words are let go. With
    /// [`Self::taking_simple_calls`] a held line's own words are never
    /// joined, and a line cut before it was asked is never chained
    /// (`chain_heard`): only words the one rule let out go on
    /// (#10680). Before any turn only.
    pub fn joining_cut_words(mut self, same: SameSpeaker) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.same_speaker = Some(same);
        }
        self
    }

    /// With [`Self::joining_cut_words`]: a line cut short is joined only
    /// while none of its answer was heard, so any of that answer's words the
    /// thread kept were never played. Each request whose words are joined
    /// into a later line is given to `unsay` (`crate::thread::unsay` in the
    /// worker) once that line is asked ([`asked_unsaying`]): its unplayed answer is not the lamp's words in the history,
    /// and its question goes with the joined line, asked once with both
    /// (the first builder on #2602, 23 Oct 02:43: lamp-4ace's "Twenty past
    /// eight in…", never played, kept as said, and only Saigon answered).
    /// Words answered in a held line's place, not joined (#1712's carry),
    /// are unsaid too ([`unsay_carried`], reviewer-three's P3 on #3129).
    /// Before any turn only.
    pub fn unsaying_joined(mut self, unsay: Arc<dyn Fn(u64) + Send + Sync>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.unsay_joined = Some(unsay);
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

    /// The model is offered `stop_agent_task` (`PAI_TASKS_STOP` or
    /// `PAI_TASKS_NOW`): a stop that names the agent's work ([`crate::spoken_stop::names_agent_work`])
    /// said while work handed over may be going is asked of the model, not
    /// answered with [`crate::spoken_stop::LINE`]. Before any turn only.
    pub fn offering_task_stops(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.task_stops = on;
        }
        self
    }

    /// A cut-in that ended the lamp's answer and came back with no words is
    /// answered [`crate::cut_in_wordless::LINE`], in a quiet room only, the
    /// model not asked (`PAI_CUT_IN_WORDLESS_ASKS`). Before any turn only.
    pub fn asking_after_wordless_cut_ins(mut self, on: bool) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.wordless_asks = on;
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

    /// A test's copy of each turn's tools line, as it is said.
    #[cfg(test)]
    fn keeping_turn_tools_journal(mut self, journal: Arc<Mutex<Vec<String>>>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.tools_journal = Some(journal);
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

    /// A spoken turn whose first round is slow makes one soft sound
    /// (sixth-P3; always on a lamp). Before any turn only.
    pub fn waiting_with_a_sound(mut self, on: bool) -> Self {
        if on {
            let shared = Arc::get_mut(&mut self.shared);
            debug_assert!(shared.is_some(), "the wait sound is set before any turn");
            if let Some(shared) = shared {
                shared.cues = Some(Arc::default());
            }
        }
        self
    }

    /// Words cut short by a held line are let go, not answered in its
    /// place, when they open with a word said to a person ("Ma'am, could
    /// …") or the held line does ("Sir, what time is this?"): talk between
    /// people, not to the lamp (`PAI_NAME_SAID_TO_A_PERSON=on`, #3945's
    /// c0a4 run 2 on 29 Oct). Before any turn only.
    pub fn letting_go_cut_words_said_to_a_person(mut self, on: bool) -> Self {
        let shared = Arc::get_mut(&mut self.shared);
        debug_assert!(shared.is_some(), "set before any turn");
        if let Some(shared) = shared {
            shared.cut_to_a_person = on;
        }
        self
    }

    /// A turn whose first round has not begun within its bound says
    /// [`DOWN_LINE`] (always on a lamp). Before any turn only.
    pub fn saying_when_down(mut self, on: bool) -> Self {
        if on {
            let shared = Arc::get_mut(&mut self.shared);
            debug_assert!(shared.is_some(), "the down line is set before any turn");
            if let Some(shared) = shared {
                shared.down = Some(Arc::default());
            }
        }
        self
    }

    /// (#7346, done-when 4): while the chat is
    /// refused with the usage limit, a heard line that plainly asks for a
    /// light or volume change ([`limit_local::matched`]) runs that function
    /// with no model and says its own short line, rendered ahead
    /// ([`FixedClips`]), and a due timer or reminder is rung with its own
    /// line ([`limit_ring`], #7642). Only with the down line, whose run of
    /// refusals knows the limit. Before any turn only.
    pub fn for_limit_language(mut self, language: Option<crate::language::Language>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.limit_local = language.is_none();
        }
        self
    }

    /// The owner's language in place of the one read at start (`None`:
    /// English), for its fixed lines: a test's, as the environment is read
    /// once per process.
    #[cfg(test)]
    pub(crate) fn in_language(mut self, language: Option<crate::language::Language>) -> Self {
        let shared = Arc::get_mut(&mut self.shared);
        debug_assert!(shared.is_some(), "the language is set before any turn");
        if let Some(shared) = shared {
            shared.language = language;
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
    /// The wait sounds and the down lines rendered now, as the worker
    /// starts, so the first turn after a restart has its "hmm" ready and
    /// the speech connection is warm (#3755). Each renders once; one that
    /// fails is tried again at the next line. In a runtime only.
    pub fn render_lines(&self) {
        if let Some(cues) = &self.shared.cues {
            cues.render(&self.shared.services);
        }
        if let Some(down) = &self.shared.down {
            down.render(&self.shared.services, self.shared.language);
        }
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
            (shared.wordless_asks, crate::cut_in_wordless::LINE),
            // The one-face forget's "Okay, I'll keep it." (#8185), the same
            // way: in the owner's language only from its clip.
            (
                shared.one_face_reads && shared.language.is_some(),
                crate::remember::KEPT_IT_LINE,
            ),
        ]
        .into_iter()
        .filter_map(|(on, line)| on.then_some(line))
        // At the limit, the timer's and the reminder's own lines, rendered
        // while the voice still answers (#7346).
        .chain(
            [LIMIT_TIMER_DONE, LIMIT_REMINDER_DUE]
                .into_iter()
                .filter(|_| shared.limit_local),
        )
        .collect();
        shared
            .fixed_clips
            .render(&shared.services, shared.language, lines);
        // The care line (`PAI_CARE_LINE`), rendered ahead for the lamp's
        // region and language now, so a voice down later still says it (the
        // first builder's P2 on #7752). Rendered again the next time if not.
        if let Some(care) = &shared.care {
            let line = care.line();
            if care.clip(&line).is_none() && !shared.care_pause.on() {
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
                        care.keep_clip(&line, clip);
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
            && let ProviderInput::Written { request, .. } | ProviderInput::Reminder { request, .. } =
                &input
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
                let previous = self.begun_last;
                // Begun over nothing of the lamp's but the last request's
                // wait sound: the person going on after a pause, not a
                // cut-in (lamp-4ace on 21 Oct at 18:36, the first builder on
                // #2602). Begun in the clear for the room's talk, the
                // conversation and the cut-in note, but with no voice print:
                // the sound is in its first samples, and on lamp-52e6 (21 Oct
                // 22:14-22:16) one such line of three read 0.17 against its
                // own voice and was held.
                let over_the_wait_sound = over_the_lamps_voice
                    && previous.is_some_and(|(previous, _)| {
                        let only = self.shared.only_its_wait_sound(previous);
                        if only {
                            eprintln!(
                                "pai-voice second: request {request} began over only request {previous}'s wait sound: taken as begun in the clear"
                            );
                        }
                        only
                    });
                let over_the_lamps_voice = over_the_lamps_voice && !over_the_wait_sound;
                // The coordinator's call just before, its words not back:
                // kept running for them, unless its newer owner's authority
                // came first and kept it already (`PAI_SECOND_NAME_CARRIES`).
                if request > self.retired_through {
                    self.keep_a_coming_name();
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
                // The lines a make whose turn was cut reads, by their heard
                // words (`make_skill_local::LinesSince`, 23 Dec, #10680,
                // Lead): this one begun, its words not known yet; the first
                // after a stop is a person's, words or not.
                crate::make_skill_local::lines_since().begun(request);
                if after_stop {
                    crate::make_skill_local::lines_since().worded(request);
                }
                // The first line after a stop: what was stopped is never
                // asked again, in its place or joined to it.
                if after_stop {
                    self.let_go_cut(&format!("request {request} is the first line after a stop"));
                    // `PAI_SIMPLE_CALL`: the lamp's words ended at the stop,
                    // by now at the latest; what it says next counts from here.
                    self.shared.words_end_at_the_cut();
                    // The rule hears of it before this line is judged.
                    if let Some(did) = &self.shared.did {
                        did(Did::Stopped);
                    }
                    self.shared.end_held_call();
                }
                // `PAI_SIMPLE_CALL`: a line begun over the lamp's voice cut
                // it, as the coordinator cut the answer to take the line: its
                // words end here too, as at a stop.
                if over_the_lamps_voice {
                    self.shared.words_end_at_the_cut();
                }
                // The lamp's name said alone just before, its answer waiting
                // for this line (`PAI_SECOND_NAME_CARRIES`): begin dropped
                // that request, and this line is said by its name.
                let name_of = self.name_said_before(
                    request,
                    (session, privacy_generation),
                    previous,
                    after_stop,
                );
                // A call kept for its words feeds only the line it waits for.
                if !name_of
                    .as_ref()
                    .is_some_and(|name| matches!(name.words, NameWords::Coming(_)))
                    && let Some(kept) = self.superseded.take()
                {
                    self.hear_out_turn(kept);
                }
                room(|room| {
                    room.heard(request, monotonic_us());
                    if over_the_lamps_voice {
                        room.began_over_the_lamp(request);
                    }
                });
                if over_the_lamps_voice {}
                if let Some(hearing) = &self.shared.hearing {
                    hearing(
                        request,
                        if over_the_wait_sound {
                            Heard::BeganOverTheWaitSound
                        } else {
                            Heard::Began {
                                over_the_lamps_voice,
                            }
                        },
                    );
                }
                // The voice's connection opened while the person speaks, not
                // by the answer's first sentence (#1712).
                tokio::spawn(self.shared.services.warm());
                // The down line rendered by a person's first line too, not
                // only after a turn: a lamp started while the relay is down
                // has it for that line (lamp-52e6, #1195's run of 21 Oct).
                // Once only; a turn's chat begins after the line ends, but a line
                // said over the lamp's voice begins here too, and a short line
                // can end before a slow relay's render does: once a start, the
                // render can overlap a turn.
                if let Some(down) = &self.shared.down {
                    down.render(&self.shared.services, self.shared.language);
                }
                // And the fixed answers, one failed at the start tried again.
                self.render_fixed_answers();
                // The wait sounds too, as the line begins, not only once its
                // words are heard: one rendered by the time the chat is due
                // makes its "hmm" (#3755).
                if let Some(cues) = &self.shared.cues {
                    cues.render(&self.shared.services);
                }
                // A new line is not the sentence unless it is said to be.
                crate::thread::count_only(None);
                // Going on from a request whose end went early and was given
                // up when the person spoke again: its words begin this one,
                // as Gemini, which heard them, is told (`CUT_OFF_NOTE`). Only
                // that request's own words, in this session: taken at every
                // start, so none are kept for a later one. With none heard
                // yet (given up before its speech to text finished), this
                // one is asked alone (the reviewer on #1168).
                let last = self
                    .shared
                    .heard_last
                    .lock()
                    .ok()
                    .and_then(|mut last| last.take());
                // The line before's words, for a chain (`PAI_JOIN_CUT_WORDS`).
                let heard_before = last.clone();
                // The last line's sound, when this one goes on from it: the
                // coordinator ends a line at a short pause, so "Lamp, …
                // what's the weather?" came as pieces of about 1.3 s, each a
                // speech-to-text stream of its own, and the piece with the
                // name got no words (#1712, the owner on lamp-4ace on 19 Oct
                // at 16:37). Its sound goes into this line's stream first, so
                // the words are heard whole; its words then are not put
                // before this one's as well.
                let now = (self.shared.clock)();
                let answered = self
                    .shared
                    .answered_request
                    .lock()
                    .ok()
                    .and_then(|last| *last);
                // The piece's words, when they came back before this line
                // began.
                let words_back = |kept: &KeptSound| {
                    last.as_ref()
                        .filter(|(of, _)| *of == kept.request)
                        .map(|(_, words)| words.trim())
                };
                // How long after the line before it, in this session, this
                // one began (`PAI_JOIN_CUT_WORDS`).
                let after_end = self
                    .kept
                    .as_ref()
                    .filter(|kept| kept.session == session && kept.request < request)
                    .and_then(|kept| {
                        kept.ended
                            .map(|end| (kept.request, now.saturating_duration_since(end)))
                    });
                // The line before's own link, which one its sound or words
                // begin goes on with.
                let before_link = self
                    .kept
                    .as_ref()
                    .filter(|kept| kept.session == session && kept.request < request)
                    .map(|kept| (kept.request, kept.link, kept.began));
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
                        && (continues
                            || since.is_some_and(|since| since <= CARRY_AFTER_END)
                                && answered != Some(kept.request))
                        // A cut fragment belongs to the combined line. It
                        // needs no separate call or conversation window.
                        // Never replay sound already held by the rule.
                        && (!self.shared.simple_call
                            || self.shared.held_last.lock().is_ok_and(|held| *held != Some(kept.request)))
                });
                // The bare call this line is said by: the name waiting for
                // it goes to it only when one person said both
                // ([`said_by_the_name`]), never as the kept sound, which
                // asks nothing of who spoke. Its sound still goes first, so
                // the line cut after the name is heard whole: alone, the
                // 0.7 s of "go to sleep" came back with no words (#4886).
                let (calls_sound, carried) = match carried {
                    Some(kept)
                        if name_of
                            .as_ref()
                            .is_some_and(|name| name.request == kept.request) =>
                    {
                        (Some(kept), None)
                    }
                    carried => (None, carried),
                };
                // The name's words, when they came back: they begin this
                // line's, so it is heard and judged whole, and its sound
                // need not go again.
                let name_words = carried
                    .as_ref()
                    .and_then(words_back)
                    .filter(|words| !words.is_empty())
                    .map(str::to_owned);
                // Its words came back, and there were none: its sound has no
                // more to give than the name heard in it.
                let wordless = carried
                    .as_ref()
                    .and_then(words_back)
                    .is_some_and(str::is_empty);
                let before = match &name_words {
                    Some(words) => Some(words.clone()),
                    None => last
                        .filter(|_| carried.is_none())
                        .filter(|(of, _)| continues_cut_off && previous == Some((*of, session)))
                        .map(|(_, words)| words),
                };
                // A stop to tell: this request's own, or one left by the
                // request begun just before it in this session. Left when that
                // one was never asked (heard nothing, held, or replaced before
                // its chat), or, for a request going on from it, when it was
                // asked and then given up. Never past the coordinator's 2 min
                // (the reviewer on #1175).
                if let Ok(mut untold) = self.shared.stop_untold.lock() {
                    let now = tokio::time::Instant::now();
                    let within =
                        std::time::Duration::from_micros(crate::not_speech::TELL_STOP_WITHIN_US);
                    let left = untold.take().filter(|stop| {
                        previous == Some((stop.request, session))
                            && (!stop.asked || continues_cut_off)
                            && now.saturating_duration_since(stop.since) <= within
                    });
                    *untold = match (after_stop, left) {
                        (true, _) => Some(StopToTell {
                            request,
                            since: now,
                            asked: false,
                        }),
                        (false, Some(stop)) => Some(StopToTell {
                            request,
                            asked: false,
                            ..stop
                        }),
                        (false, None) => None,
                    };
                }
                // Its link: the line before's, when it begins with that
                // line's sound or words, else its own.
                let folded = carried.is_some() || before.is_some();
                // An earlier line folded into this one, for a make whose turn
                // was cut (`make_skill_local::LinesSince`, #10680): words of
                // its own put before this line's are heard as its own;
                // a call said by name is a person's; sound sent again is
                // heard as this line's (below).
                if let Some((of, words)) = heard_before
                    .as_ref()
                    .filter(|_| carried.is_none() && name_words.is_none() && before.is_some())
                {
                    crate::make_skill_local::lines_since()
                        .heard(*of, words.split_whitespace().count());
                }
                if let Some(call) = &calls_sound {
                    crate::make_skill_local::lines_since().worded(call.request);
                }
                // Folded into the line before: that is its host (#7267).
                if folded
                    && let Some((host, _, _)) = before_link
                    && let Ok(mut hosted) = self.shared.hosted.lock()
                {
                    *hosted = Some((request, host));
                }
                let (link, began) = match before_link.filter(|_| folded) {
                    Some((_, link, began)) => (link, began),
                    None => (after_end, now),
                };
                // The line before, cut short after its words came back but
                // before it was asked, and not folded into this one: its
                // words go on in the chain (`PAI_JOIN_CUT_WORDS`).
                // The lamp's name waiting for this line is carried by its
                // own rule, never chained ([`said_by_the_name`]).
                let name_waiting = name_of.as_ref().map(|name| name.request);
                if !folded
                    && !after_stop
                    && let Some((of, words)) = heard_before
                    && name_waiting != Some(of)
                    && let Some((before, before_link, _)) = before_link
                    && of == before
                {
                    // Chained after the line before: that is its host.
                    if let Ok(mut hosted) = self.shared.hosted.lock() {
                        *hosted = Some((request, of));
                    }
                    crate::make_skill_local::lines_since()
                        .heard(of, words.split_whitespace().count());
                    self.chain_heard(request, (of, words), before_link);
                    kept_round::answer_goes_on(&self.shared, of, request);
                }
                // Going on from the line before's sound or its name: an
                // agent's answer that line cut, never heard, is said by this
                // one in its place, as that line would have said it.
                if let Some(from) = carried.as_ref().or(calls_sound.as_ref()) {
                    kept_round::answer_goes_on(&self.shared, from.request, request);
                }
                // All of that line's sound goes first in this one: its words
                // come with this one's, not on their own as well.
                if let Some(from) = carried.as_ref().or(calls_sound.as_ref())
                    && from.samples.len() < kept_most()
                {
                    for turn in self.superseded.iter().chain(&self.heard_out) {
                        if turn.request == from.request {
                            turn.marks.in_the_next.store(true, Ordering::Release);
                        }
                    }
                }
                // What this line, or a pause or a stop before it, cut.
                if let Some(cut) = heard_of_cut.filter(|cut| cut.samples > 0)
                    && let Some(heard) = self.shared.said.lock().ok().and_then(|said| {
                        (said.0 == cut.request)
                            .then(|| crate::said_as_heard::heard_whole(&said.1, cut.samples))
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
                let checked = self.sounds_checked.then(|| sound.clone());
                let marks = Arc::new(Marks {
                    called: AtomicBool::new(false),
                    privacy: privacy_generation,
                    count_only: AtomicBool::new(false),
                    step_call: AtomicBool::new(false),
                    setup_input: Mutex::new(None),
                    stop_words: Mutex::new(None),
                    folded,
                    over_the_lamps_voice,
                    cut_of: heard_of_cut.map(|cut| cut.request),
                    rest_of_cut: heard_of_cut
                        .filter(|cut| {
                            !after_stop
                                && over_the_lamps_voice
                                && cut.samples > 0
                                && cut.request != self.shared.rest_said_by.load(Ordering::Relaxed)
                        })
                        .and_then(|cut| self.unheard_of(cut)),
                    name_of: Mutex::new(name_of),
                    ended_at: Mutex::new(None),
                    words_back: Mutex::default(),
                    in_the_next: AtomicBool::new(false),
                    name_carried: AtomicBool::new(false),
                    soft_lead_us: AtomicU64::new(soft_lead_us),
                });
                let said = Arc::new(Mutex::new((0, 0)));
                if let Some(call) = calls_sound {
                    eprintln!(
                        "pai-voice second: request {request} goes on from request {}, the bare call it is said by: its {} ms of sound go first",
                        call.request,
                        call.samples.len() / 16
                    );
                    let _ = audio.try_send(LinePart::Sound(call.samples.into(), false, 0));
                }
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
                        // Its sound not sent again, the name in it was said
                        // to the lamp: a person's (#10680).
                        if name_words.is_some() || (name_heard && wordless) {
                            crate::make_skill_local::lines_since().worded(kept.request);
                        } else {
                            crate::make_skill_local::lines_since()
                                .goes_on_in_a_newer_line(kept.request);
                        }
                        if let Some(words) = &name_words {
                            eprintln!(
                                "pai-voice second: request {request} goes on from request {}: its {} words, the lamp's name alone, begin it; its sound is not sent again",
                                kept.request,
                                words.split_whitespace().count()
                            );
                        } else if name_heard && wordless {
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
                        if (name_words.is_some() || name_heard)
                            && let Ok(mut said) = said.lock()
                        {
                            *said = (kept.said_from, kept.said_from);
                            // Dated from the carried sound, not its own
                            // first: its soft lead no longer says where its
                            // usual start is (#4226).
                            marks.soft_lead_us.store(0, Ordering::Release);
                        }
                        KeptSound {
                            request,
                            ended: None,
                            link,
                            began,
                            ..kept
                        }
                    }
                    None => KeptSound {
                        request,
                        session,
                        samples: VecDeque::new(),
                        said_from: 0,
                        ended: None,
                        link,
                        began,
                    },
                });
                let memory_scope = self.memory_scope(request, session, true, None);
                let lease = memory_scope.as_ref().map(|scope| scope.lease());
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
                            captured: false,
                            setup_words: None,
                            enrollment_generation: crate::remember_speaker::generation(),
                        },
                        lease,
                        marks.clone(),
                        WordsOwed {
                            request,
                            every: Arc::new(Mutex::new(self.shared.every_line.clone())),
                            overtaken: self.shared.overtaken.clone(),
                        },
                    ),
                    heard,
                    checked,
                    said.clone(),
                    before,
                    continues
                        .then_some(previous)
                        .flatten()
                        .filter(|(_, of)| *of == session)
                        .map(|(from, _)| from),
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
                        self.turn = None;
                        // Given up unheard: a person's (#10680).
                        crate::make_skill_local::lines_since().worded(request);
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
            // Setup controls require the exact capture span and both current
            // privacy generations, before the actual input End.
            ProviderInput::SetupInput {
                request,
                privacy_generation,
                camera_generation,
                capture,
            } => {
                if crate::onboarding::walk_v2::on()
                    && capture.valid()
                    && !self.shared.private_now.load(Ordering::SeqCst)
                    && self.privacy == Some((true, camera_generation, true, privacy_generation))
                    && let Some(turn) = self.turn.as_ref().filter(|turn| {
                        turn.request == request && turn.marks.privacy == privacy_generation
                    })
                    && turn
                        .said
                        .lock()
                        .is_ok_and(|said| *said == (capture.first_read_us, capture.last_read_us))
                    && let (Ok(mut proof), Ok(mut authority)) = (
                        turn.marks.setup_input.lock(),
                        self.shared.setup_authority.lock(),
                    )
                {
                    *proof = Some(capture);
                    *authority = Some((request, privacy_generation));
                }
            }
            // Onboarding's sentence (#1803): set before the line's end, read
            // by the turn's task once its words are in. Its sound is not kept,
            // so no later line's speech to text hears it (the reviewer-lead
            // on #2031).
            ProviderInput::CountOnly { request, .. } => {
                self.kept.take_if(|kept| kept.request == request);
                if let Some(turn) = self.turn.as_ref().filter(|turn| turn.request == request) {
                    turn.marks.count_only.store(true, Ordering::Release);
                    crate::thread::count_only(Some(request));
                }
            }
            // Begun while onboarding is under way (#3748): a sleep asked
            // in it is not now.
            ProviderInput::Onboarding { request, .. } => {
                crate::sleep_asked::mark_onboarding(request);
            }
            ProviderInput::LookHeld { .. } | ProviderInput::LookLetGo { .. } => {}
            // The walk under way or not (#5931): this process's own, read
            // as the model's words are said ([`crate::onboarding::model_words`]).
            ProviderInput::WalkUnderWay {
                on,
                updating,
                state,
                ..
            } => {
                crate::onboarding::set_under_way(on);
                // The first update's waiting line (#6284): this process's own.
                crate::onboarding::set_updating(updating);
                // Where the walk stands (#8871): this process's own.
                crate::onboarding::walk_v2::set_state(
                    state
                        .filter(|lines| on || lines.explicit_start_required)
                        .map(|lines| *lines),
                );
            }
            ProviderInput::LongMakeHeard { request, key, .. } => {
                if key.len() <= 160 {
                    let lease = self
                        .memory_lease()
                        .filter(|lease| lease.key().request == request);
                    let out = self.shared.out.clone();
                    let sent_key = key.clone();
                    if !crate::tools::walk_runtime::long_heard(
                        request,
                        key.clone(),
                        lease,
                        move || {
                            let _ = out.blocking_send(ProviderOutput::LongMakeFinished {
                                request,
                                key: sent_key,
                            });
                        },
                    ) {
                        self.urgent
                            .push_back(ProviderOutput::LongMakeFinished { request, key });
                    }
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
            // Begun while onboarding waits for a call (#3504): read by the
            // turn's task once its words are in.
            ProviderInput::StepCall { request, .. } => {
                if let Some(turn) = self.turn.as_ref().filter(|turn| turn.request == request) {
                    turn.marks.step_call.store(true, Ordering::Release);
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
                look,
                search,
                quoted,
                news,
                moment,
                typed,
                ..
            } => {
                // A written line is a person's for a cut make (#10680).
                crate::make_skill_local::lines_since().worded(request);
                if !self.begin(request, session) {
                    return;
                }
                // The mind is given no picture: it is told the lamp saw nothing,
                // never left to describe one (sixth-P2, #1044).
                let text = if look {
                    crate::speak_up::NO_LOOK_NOTE.to_owned()
                } else {
                    text
                };
                // A full look whose still never came reaches here as the
                // no-look note without `look` (`sight::Look::turn`): a
                // look all the same, with its 5 s and its line (the reviewer
                // on #1154).
                let looking = look || text == crate::speak_up::NO_LOOK_NOTE;
                // An add-on's quoted line is never the person's: no one's
                // memory is read or written with it (#2530 part 2).
                let memory_scope = if quoted {
                    eprintln!(
                        "pai-voice second: request {request} is an add-on's quoted line: asked with no functions, kept out of memory"
                    );
                    // Its exchange never reaches the memory's journal either.
                    crate::remember::keep_out(request);
                    None
                } else if crate::onboarding::learn_later::is_ask(&text) {
                    // The walk's "What should I call you?" (#7876): its own
                    // line, said with no chat; no one's memory is read for
                    // it, and its exchange is kept out of memory.
                    eprintln!(
                        "pai-voice second: request {request} is the walk's ask for a name: nothing read from memory, nothing kept (PAI_FACE_LEARN_LATER)"
                    );
                    crate::remember::keep_out(request);
                    // The next line is its answer, judged by the model.
                    crate::onboarding::learn_later::asked_now();
                    None
                } else {
                    self.long_make_scope(request, session).or_else(|| {
                        self.memory_scope(request, session, false, lamp_line.as_deref())
                    })
                };
                let lease = memory_scope.as_ref().map(|scope| scope.lease());
                let shared = self.shared.clone();
                let begun = Instant::now();
                let task = tokio::spawn(async move {
                    // Quoted data is said as written and never reaches the mind.
                    // Keep it out of look enrichment and resumable speech too.
                    if quoted {
                        return agent_reply::say_quote(&shared, request, &text).await;
                    }
                    // A line typed on the lamp itself (`crate::typed_line`): its words are what
                    // the person said, whole, so they go on `voice/heard` with this request, as
                    // a spoken line's final words do.
                    if typed
                        && !shared
                            .emit(ProviderOutput::Transcript {
                                request: None,
                                text: text.clone(),
                                finished: true,
                            })
                            .await
                    {
                        return;
                    }
                    answer(
                        &shared,
                        (request, lease),
                        text,
                        Asker::Written {
                            looking,
                            search,
                            quoted,
                            news,
                            moment,
                            typed,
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
            ProviderInput::Reminder {
                request,
                session,
                text,
                late,
                late_by_ms,
                also,
                again,
                ids,
                timer,
                ..
            } => {
                // A timer alone is rung at the usage limit with its own
                // line; one said with others, as a reminder (#7642).
                let timer = timer && also.is_empty();
                if !self.begin(request, session) {
                    return;
                }
                // Each one its known creator set rang: their linked record
                // (`PAI_SERVICE_RECORDS_REMINDERS`).
                crate::service_records::reminder_rows::said(
                    &ids,
                    crate::service_records::unix_ms(),
                );
                // Reminder data is not something to remember because it
                // was said (as on the Live route).
                crate::remember::keep_out(request);
                // The room's memory, as for any turn the lamp writes (#1794),
                // or with `PAI_LAMP_LINES_OWNER` the owner's (#9373).
                let memory_scope = self.memory_scope(request, session, false, lamp_line.as_deref());
                let shared = self.shared.clone();
                let task = tokio::spawn(async move {
                    // Untrusted reminder data must never be a prompt for the mind,
                    // which has tools: it is said as written.
                    let earlier =
                        !crate::provider_worker::reminder_plain(&also, late, late_by_ms, false);
                    let mut prefix = String::new();
                    if again {
                        prefix.push_str(crate::language::reminder_cue(shared.language, true));
                        prefix.push(' ');
                    }
                    prefix.push_str(if earlier {
                        crate::language::reminder_cue(shared.language, false)
                    } else {
                        crate::language::ring_words(shared.language, timer)
                    });
                    let own = pai_msgs::OwnLine::Reminder;
                    shared.emit(ProviderOutput::OwnLine { request, own }).await;
                    // Each validated item has its own bounded render.
                    // A long first item cannot consume the next item's budget.
                    for (index, item) in std::iter::once(&text).chain(&also).enumerate() {
                        let line = if index == 0 {
                            format!("{prefix} {}", item.trim())
                        } else {
                            format!(" {}", item.trim())
                        };
                        if !agent_reply::deliver(&shared, request, &line, Some(index)).await {
                            return;
                        }
                    }
                    complete_fixed(&shared, request).await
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
        }
    }

    /// A new turn replaces any older one. False for a retired request.
    fn begin(&mut self, request: u64, session: u64) -> bool {
        if request <= self.retired_through {
            return false;
        }
        if let Ok(mut proof) = self.shared.setup_authority.lock() {
            *proof = None;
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

    /// The pieces of `cut.request`'s answer not yet played whole when a
    /// line cut it ([`crate::said_as_heard::unheard`]), then those written
    /// whose saying had not begun. `None` unless it answered a spoken line
    /// and was written whole ([`Shared::words_whole`]), and this route's
    /// newest answer; or when all of it played. The mind's own line has its
    /// rest kept as it is cut ([`crate::phrases::Phrases::rest_of`]).
    fn unheard_of(&self, cut: crate::said_as_heard::HeardOfCut) -> Option<Vec<String>> {
        if let Some(rest) = self.shared.phrases.rest_of(cut.request) {
            return Some(rest);
        }
        if self.shared.words_whole.load(Ordering::Relaxed) != cut.request {
            return None;
        }
        let said = self.shared.said.lock().ok()?;
        if said.0 != cut.request {
            return None;
        }
        let mut rest = crate::said_as_heard::unheard(&said.1, cut.samples);
        drop(said);
        if let Ok(unstarted) = self.shared.unstarted.lock()
            && unstarted.0 == cut.request
        {
            rest.extend(
                unstarted
                    .1
                    .iter()
                    .filter(|text| {
                        text.as_str() != ANNOUNCEMENT && !crate::make_skill_agent::is_opening(text)
                    })
                    .cloned(),
            );
        }
        Some(rest).filter(|rest| !rest.is_empty())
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
        if let Ok(mut proof) = self.shared.setup_authority.lock()
            && proof.is_some_and(|(request, _)| request <= through)
        {
            *proof = None;
        }
        self.cut_short(self.retired_through);
        if self
            .turn
            .as_ref()
            .is_some_and(|turn| turn.request <= self.retired_through)
            && !self.keep_a_coming_name()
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
        let stopped = self
            .shared
            .in_flight
            .lock()
            .ok()
            .and_then(|mut in_flight| in_flight.take_if(|carried| carried.request <= through));
        if let Some(stopped) = stopped {
            eprintln!(
                "pai-voice second: request {}: stopped before its answer: its words are let go, not kept for the next line",
                stopped.request
            );
        }
        self.let_go_cut("a stop came after it");
        // Its words heard and not yet asked do not go on in a chain
        // ([`Self::chain_heard`]).
        if let Ok(mut last) = self.shared.heard_last.lock() {
            last.take_if(|(of, _)| *of <= through);
        }
        // A name waiting for the line after it carries to none
        // (`PAI_SECOND_NAME_CARRIES`): the stopped turn is dropped, never
        // kept for its words.
        if self
            .turn
            .as_ref()
            .is_some_and(|turn| turn.request <= through)
        {
            self.turn = None;
        }
        self.retire_through(through);
        self.superseded = None;
        self.heard_out.clear();
        self.shared.overtaken.let_go(through.saturating_add(1));
        if let Ok(mut waits) = self.shared.name_waits.lock() {
            waits.take();
        }
    }

    /// With `PAI_JOIN_CUT_WORDS`: the line `of`, just before `request`,
    /// was cut short after its `words` came back but before it was asked, so
    /// they were in no slot and its turn is over. They go on in the chain:
    /// after the words cut short before it, when it began within
    /// [`JOIN_WITHIN`] of that line's end (`link`), the link to be judged at
    /// the next verdict; else on their own, and older ones are let go.
    /// Never when the words are those already kept or in flight, a line
    /// once asked (its answer may have been heard), nor a held line's; nor
    /// with `PAI_SIMPLE_CALL`: that line got no verdict, so the one rule
    /// never let its words out (#10680 joins only words cut from a line it
    /// let out).
    fn chain_heard(&self, request: u64, (of, words): (u64, String), link: Option<(u64, Duration)>) {
        let held = self
            .shared
            .held_last
            .lock()
            .ok()
            .is_some_and(|last| *last == Some(of))
            || self
                .shared
                .asked_last
                .lock()
                .ok()
                .is_some_and(|last| last.is_some_and(|last| last >= of));
        if self.shared.same_speaker.is_none()
            || self.shared.simple_call
            || words.trim().is_empty()
            || held
        {
            return;
        }
        // A stop or "never mind" withdraws the chain before it, as it does
        // in a line's own verdict (a reviewer's P2 on the chain, 22 Oct), in
        // any room (reviewer-three's P2, 23 Oct): before the busy room's
        // return below, which only skips the chaining.
        if says_stop(&words) {
            self.let_go_cut(&format!(
                "request {of}, cut short before it was asked, says stop or never mind (PAI_JOIN_CUT_WORDS)"
            ));
            return;
        }
        // Chained not in a busy room: there a line cut while its verdict waits (the
        // Policy's, up to 2 s) is as likely talk to someone else
        // (reviewer-three, 23 Oct: "…after lunch." then "Lamp, what's on my
        // calendar?" was asked as one line).
        let busy_now = crate::room_told::room()
            .lock()
            .is_ok_and(|mut room| room.at(monotonic_us()) == crate::room_told::Room::Busy);
        if self.shared.busy(of) || busy_now {
            eprintln!(
                "pai-voice second: request {of}: cut short before it was asked, in a busy room: its words are not chained (PAI_JOIN_CUT_WORDS)"
            );
            return;
        }
        let Ok(mut cut) = self.shared.cut.lock() else {
            return;
        };
        let in_flight = self
            .shared
            .in_flight
            .lock()
            .ok()
            .is_some_and(|in_flight| in_flight.as_ref().is_some_and(|kept| kept.request >= of));
        if in_flight || cut.as_ref().is_some_and(|kept| kept.request >= of) {
            return;
        }
        let part = Part {
            request: of,
            text: words,
            lines: 1,
        };
        let chain = match cut.take() {
            Some(mut chain)
                if chain.said_by == chain.request
                    && link.is_some_and(|(before, gap)| {
                        before == chain.request && gap <= JOIN_WITHIN
                    }) =>
            {
                chain.unchecked.push((chain.request, of));
                chain.parts.push(part);
                chain.request = of;
                chain.said_by = of;
                chain.at = Instant::now();
                chain
            }
            older => {
                if let Some(older) = older {
                    eprintln!(
                        "pai-voice second: request {}'s words, cut short, are let go: request {of}, cut short before it was asked, did not go on from it (PAI_JOIN_CUT_WORDS)",
                        older.request
                    );
                }
                Carried::own(of, part.text, of)
            }
        };
        eprintln!(
            "pai-voice second: request {of}: cut short after its words came back, before it was asked; they wait for request {request}'s verdict, a chain of {} lines (PAI_JOIN_CUT_WORDS)",
            chain.parts.iter().map(|part| part.lines).sum::<u16>()
        );
        *cut = Some(chain);
    }

    /// Words cut short and not yet taken are let go, and the journal says
    /// `why`.
    fn let_go_cut(&self, why: &str) {
        kept_round::let_go(&self.shared);
        if let Some(cut) = self.shared.cut.lock().ok().and_then(|mut cut| cut.take()) {
            eprintln!(
                "pai-voice second: request {}'s words, cut short, are let go: {why}",
                cut.request
            );
        }
    }

    /// The turn in hand, when it is the coordinator's call (`Called`) that
    /// ended within [`NAME_CARRIES_FOR`] and its words are not back yet
    /// (`PAI_SECOND_NAME_CARRIES`): kept running, not dropped, so its words
    /// go to the line begun after it once they come ([`NameWords::Coming`]);
    /// it says and keeps nothing itself. Its newer owner's authority
    /// retires it first, or that line's start does. Whether it was kept.
    fn keep_a_coming_name(&mut self) -> bool {
        if !self.shared.name_carries {
            return false;
        }
        let Some(turn) = self.turn.as_ref() else {
            return false;
        };
        let Some((request, session)) = self.begun_last.filter(|(begun, _)| *begun == turn.request)
        else {
            return false;
        };
        let Some(ended) = turn.marks.ended_at.lock().ok().and_then(|at| *at) else {
            return false;
        };
        // Its words still out (#9697): kept for them up to WORDS_OUT_FOR,
        // past NAME_CARRIES_FOR for a line with no words of its own only
        // ([`said_by_the_name`]).
        let carries_until = ended + NAME_CARRIES_FOR;
        let until = ended + WORDS_OUT_FOR;
        if !turn.marks.called.load(Ordering::Acquire) || tokio::time::Instant::now() > until {
            return false;
        }
        let (tell, words) = tokio::sync::oneshot::channel();
        {
            let Ok(mut back) = turn.marks.words_back.lock() else {
                return false;
            };
            if back.0 {
                return false;
            }
            back.1 = Some(tell);
            // Its name carried to no line, it is asked as any other
            // ([`overtaken`]).
            if self.shared.settled.is_some() {
                self.shared.overtaken.heard_out(request);
            }
        }
        let wait = NameWait {
            request,
            session,
            privacy: turn.marks.privacy,
            words: NameWords::Coming(words),
            until,
            said_from: turn.said.lock().map_or(0, |said| said.0),
            put_in: false,
            heard: None,
            until_us: u64::MAX,
            late_until: None,
            words_late_after: Some(carries_until),
            begun_late: false,
        };
        if let Ok(mut waits) = self.shared.name_waits.lock() {
            *waits = Some(wait);
        }
        if let Some(mut kept) = self.turn.take() {
            // It answers nothing now: its memory scope goes.
            kept.memory_scope.take();
            self.superseded = Some(kept);
        }
        eprintln!(
            "pai-voice second: request {request}: the coordinator's call, its words not back yet, is kept for them until 2.5 s after its end: the next line may be said by it, and up to 10 s a line with no words of its own (PAI_SECOND_NAME_CARRIES, #9697)"
        );
        true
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
            && !turn.marks.count_only.load(Ordering::Acquire)
            && let Some(line) = self.shared.overtaken.apart(turn.request)
        {
            let (request, overtaken) = (turn.request, self.shared.overtaken.clone());
            kept_round::rest_is_over(&self.shared, request);
            let every = line.owed.lock().ok().and_then(|mut every| every.take());
            if let Some(every) = every {
                every(request, &line.words);
            }
            tokio::spawn(async move {
                tokio::select! {
                    line = overtook(&settled, request, line.words, line.harm) => {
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

    /// The line that was only the lamp's name, begun just before `request`
    /// and still waiting for the line after it (`PAI_SECOND_NAME_CARRIES`):
    /// `request` is said by it. Any start takes the wait; one in another
    /// session or privacy generation, after a stop, past the wait, or not
    /// begun just after the name leaves it dropped.
    fn name_said_before(
        &self,
        request: u64,
        (session, privacy): (u64, u64),
        previous: Option<(u64, u64)>,
        after_stop: bool,
    ) -> Option<NameWait> {
        let mut wait = self.shared.name_waits.lock().ok()?.take()?;
        wait.begun_late = wait
            .words_late_after
            .is_some_and(|late| tokio::time::Instant::now() > late);
        let carries = previous == Some((wait.request, wait.session))
            && wait.session == session
            && wait.privacy == privacy
            && !after_stop
            && (tokio::time::Instant::now() <= wait.until
                || wait
                    .late_until
                    .is_some_and(|late| tokio::time::Instant::now() <= late));
        if !carries {
            eprintln!(
                "pai-voice second: request {request}: request {}'s name is not carried: begun past its wait, in another session or after a stop (PAI_SECOND_NAME_CARRIES)",
                wait.request
            );
        }
        carries.then_some(wait)
    }

    /// A spoken request up to `through` still being answered, none of its
    /// answer heard, is cut short: its words are kept for the next line, and
    /// the journal says so (#1712: on lamp-4ace on 19 Oct the weather and a
    /// race result were searched, then ended by the next line, which was
    /// held, and were never said).
    fn cut_short(&self, through: u64) {
        // The agent's answer, asked already, is read on past the turn's end:
        // its words are no longer in flight, so this comes first.
        kept_round::answer_cut(&self.shared, through);
        // The words move from `in_flight` to `cut` under both locks, `cut`
        // first as everywhere: a turn marking its call ([`mark_called`])
        // finds them in one or the other, never between.
        let Ok(mut cut) = self.shared.cut.lock() else {
            return;
        };
        let Some(carried) = self
            .shared
            .in_flight
            .lock()
            .ok()
            .and_then(|mut in_flight| in_flight.take_if(|carried| carried.request <= through))
        else {
            return;
        };
        let request = carried.request;
        *cut = Some(carried);
        drop(cut);
        eprintln!(
            "pai-voice second: request {request}: ended before its answer: a newer line began; its words wait for that line's verdict"
        );
        // Its round goes on for the line answering its words in their
        // place (#9697).
        kept_round::cut(&self.shared, request);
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
    }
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
        | ProviderOutput::ReminderDeferred { .. }
        | ProviderOutput::InputDiscarded { .. }
        | ProviderOutput::OwnershipAssumed { .. }
        | ProviderOutput::MadeRunNow { .. }
        // The makes under way, tied to no request (#7418).
        | ProviderOutput::MakesUnderWay { .. }
        | ProviderOutput::LongMakeFinished { .. }
        | ProviderOutput::Ended { .. } => None,
        ProviderOutput::Started { request, .. }
        | ProviderOutput::Audio { request, .. }
        | ProviderOutput::GenerationComplete { request }
        | ProviderOutput::Interrupted { request }
        | ProviderOutput::TurnComplete { request, .. }
        | ProviderOutput::Cases { request, .. }
        | ProviderOutput::HoldingAnswer { request, .. }
        | ProviderOutput::RequestedAudio { request, .. }
        | ProviderOutput::Unclear { request, .. }
        | ProviderOutput::LookAsked { request, .. }
        | ProviderOutput::LookCarried { request, .. }
        | ProviderOutput::LookPutBack { request, .. }
        | ProviderOutput::LookAtOnce { request, .. }
        | ProviderOutput::WordsEnd { request, .. }
        | ProviderOutput::AnswerReady { request, .. }
        | ProviderOutput::NewsAnswered { request, .. }
        | ProviderOutput::StopAnswered { request }
        | ProviderOutput::SleepAsked { request }
        | ProviderOutput::ServiceCalled { request }
        | ProviderOutput::StepCallHeard { request }
        | ProviderOutput::PersonTranscript { request, .. }
        | ProviderOutput::OwnWordsSaid { request }
        | ProviderOutput::DownLineSaid { request }
        | ProviderOutput::Marked { request, .. }
        | ProviderOutput::Answering { request, .. }
        | ProviderOutput::OwnLine { request, .. }
        | ProviderOutput::PieceOver { request }
        | ProviderOutput::MakeWaiting { request }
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

    /// Whether a line newer than `request` has begun: the person speaks
    /// again, and no wait sound goes over their words (#7332).
    fn newer_line_began(&self, request: u64) -> bool {
        self.begun
            .lock()
            .ok()
            .and_then(|begun| *begun)
            .is_some_and(|(latest, _)| latest > request)
    }

    fn mark_tool_cued(&self, request: u64) {
        if let Ok(mut cued) = self.tool_cued.lock() {
            *cued = Some(request);
        }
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

    /// A piece of `request`'s answer begins: its words, none for a wait
    /// sound. The first of a newer request's starts its record afresh.
    fn said_piece(&self, request: u64, words: Option<&str>) {
        // Any piece but the wait sound, which marks itself after this.
        if let Ok(mut only) = self.wait_sound_only.lock() {
            *only = None;
        }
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

    /// Whether all the lamp has sounded for `request` is its wait sound,
    /// sounding still or not.
    fn only_its_wait_sound(&self, request: u64) -> bool {
        self.wait_sound_only
            .lock()
            .is_ok_and(|only| *only == Some(request))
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

    /// The speech in `request`'s line, by the detector: 0 when it told none.
    fn voiced_ms(&self, request: u64) -> u32 {
        let voiced = self.voiced.lock().ok().and_then(|voiced| *voiced);
        voiced.map_or(
            0,
            |(of, line)| if of == request { line.voiced_ms() } else { 0 },
        )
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
        self.end_held_call();
    }

    /// A stop, spoken or by hand or head, ends a held call's carry
    /// (`PAI_NAME_ALONE_LOOKS`), as `Did::Stopped` ends the rule's own
    /// (the Reviewer-lead's P2s on #10141).
    fn end_held_call(&self) {
        if let Ok(mut held_call) = self.held_call.lock() {
            *held_call = None;
        }
    }

    /// With `PAI_SIMPLE_CALL`, `request`'s line let out by the one rule:
    /// its words may be answered in a held line's place, should one cut
    /// them short ([`Self::words_let_out`]). The newest [`LET_OUT_KEPT`].
    fn let_out_by_the_rule(&self, request: u64) {
        if !self.simple_call {
            return;
        }
        if let Ok(mut let_out) = self.let_out.lock() {
            if let_out.len() == LET_OUT_KEPT {
                let_out.pop_front();
            }
            let_out.push_back(request);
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
            (&line, care.clip(&line), crate::care_line::MOST_SAMPLES),
            "the care line, PAI_CARE_LINE",
            true,
        )
        .await
    {
        if let Some(clip) = whole {
            care.keep_clip(&line, clip);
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
/// with the line's pre-roll). Its words, or none, and then the line's own words answer: Nova
/// down, late or hearing nothing never holds the answer up past [`REREAD_WITHIN`].
async fn reread(
    shared: &Shared,
    request: u64,
    sound: &[i16],
    from_us: Option<u64>,
) -> Option<String> {
    use crate::second_config::SttModel;
    if sound.is_empty() {
        return None;
    }
    let started = Instant::now();
    let read = async {
        // Told on `voice/stt` from here to its end, a wait run out included.
        let mut open = crate::hearing::SttOpen::reread(request, from_us);
        let listener = shared.services.listen_as(SttModel::Nova).await.ok()?;
        // 20 ms frames, at once: the sound is already heard.
        for frame in sound.chunks(320) {
            listener.send(frame).ok()?;
        }
        let words = listener.finish(request).await.ok()?;
        if !words.trim().is_empty() {
            open.used();
        }
        Some(words)
    };
    let words = tokio::time::timeout(REREAD_WITHIN, read)
        .await
        .ok()
        .flatten();
    let words = words.filter(|words| !words.trim().is_empty());
    eprintln!(
        "pai-voice second: request {request}: re-read by nova: {} in {} ms",
        match &words {
            Some(words) => format!("{} words", words.split_whitespace().count()),
            None => "none, its own words answer".to_owned(),
        },
        started.elapsed().as_millis()
    );
    words
}

/// A spoken turn: listen until the queue closes, then answer the words.
/// With `checked` (the sound mark, when sounds are checked), a short sound
/// not heard as a short word is not answered; with a [`Heed`], words it
/// judges not said to the lamp are not either.
async fn spoken(
    shared: Arc<Shared>,
    context: (
        SpokenTurn,
        Option<crate::memory_scope::ScopeLease>,
        Arc<Marks>,
        WordsOwed,
    ),
    mut heard: mpsc::Receiver<LinePart>,
    checked: Option<Arc<AtomicBool>>,
    said: Arc<Mutex<(u64, u64)>>,
    before: Option<String>,
    continues_from: Option<u64>,
) {
    let (mut turn, scope, marks, mut owed) = context;
    // Captured at Start-arm entry, before begin or any other callbacks:
    // neither a delayed callback nor a task first polled after forgetting
    // may adopt the new generation for this already-processing line.
    let request = turn.request;
    let begun = Instant::now();
    // On the carry's clock: a held call's carry is judged from the line's
    // start, as the worker's carry after a call let out is.
    let begun_at = tokio::time::Instant::now();
    // The listener kept ready for this line, if one is, of this privacy
    // generation, and still open; otherwise its own, opened now. One found
    // closed is dropped without a word.
    let kept = shared.spare.lock().ok().and_then(|mut spare| spare.take());
    let kept = match kept {
        Some(kept) if kept.generation == marks.privacy => match kept.opening.await {
            Ok(Ok(listener)) if listener.open() => Some(listener),
            _ => None,
        },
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
    let heard_by = shared.services.splits().then(|| {
        let conversation = shared.in_the_reply_window(monotonic_us()) || marks.over_the_lamps_voice;
        if conversation {
            crate::second_config::SttModel::Nova
        } else {
            crate::second_config::SttModel::Parakeet
        }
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
    let mut listener = match connected {
        Ok(listener) => listener,
        Err(error) => {
            shared
                .stages(request, &Times::new(begun, shared.measure_stages))
                .await;
            // Its words never heard: taken as a person's (#10680).
            crate::make_skill_local::lines_since().worded(request);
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
    if shared.keep_listener {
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
    // The last words speech to text had for this line, interim or final,
    // none empty: a cut-in whose final words come back empty may still have
    // had some on the way ([`words_on_the_way`]).
    let mut interim: Option<String> = None;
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
    // Whether a line is `pai-call`'s to judge, so an older one may wait.
    let settles_here = shared.settled.is_some();
    let mut listened = if settles_here {
        listener.listened()
    } else {
        None
    };
    // An answer older than this line, asked while it is open.
    let mut answer_waits = false;
    let mut told_ready = None;
    let (tell_wordless, wordless) = tokio::sync::watch::channel(false);
    let ahead = async {
        if settles_here {
            agent_reply::asked_ahead(&shared, request, wordless).await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    let mut ahead = Box::pin(ahead);
    let mut enrollment_audio = None;
    let mut enrollment_audio_valid = true;
    let mut setup_capture_valid = crate::onboarding::walk_v2::on()
        && before.as_ref().is_none_or(|words| words.trim().is_empty())
        && continues_from.is_none()
        && !marks.folded;
    loop {
        // It is said over this sound, which has none of its own words: the
        // coordinator ends the sound, and the answer is said in its place.
        // Speech to text listens behind the person, so it is told how far:
        // while they speak on, the sound goes on, and it is told again.
        if answer_waits
            && let Some(listened_us) = words_heard.none_through()
            && told_ready.is_none_or(|told| listened_us > told)
        {
            if told_ready.is_none() {
                kept_round::answer_ready(&shared, request);
                eprintln!(
                    "pai-voice second: request {request}: a sound with no words so far, and an older line's answer is ready: it is said once all its speech is listened to"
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
            Some(result) = next_listened(&mut listened) => {
                words_heard.listened(result);
                tell_wordless.send_replace(words_heard.none_so_far());
            }
            Some(words) = next_said(&mut words_said) => {
                if !words.trim().is_empty() {
                    interim = Some(words.clone());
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
                    turn.captured |= fresh && !samples.is_empty();
                    setup_capture_valid &= fresh && !samples.is_empty() && read_completed_at_us != 0;
                    if shared.remember_speaker {
                        // The microphone clock, not STT's delayed queue:
                        // 16 kHz samples, timestamped when the read ended.
                        let duration_us = (samples.len() as u64).saturating_mul(1_000_000)
                            / u64::from(pai_audio::CAPTURE_RATE);
                        let began_us = read_completed_at_us.checked_sub(duration_us);
                        match (enrollment_audio, began_us) {
                            (_, _) if !fresh || samples.is_empty() => enrollment_audio_valid = false,
                            (None, Some(began)) => enrollment_audio = Some((began, read_completed_at_us)),
                            (Some((began, end)), Some(_)) if read_completed_at_us > end => {
                                enrollment_audio = Some((began, read_completed_at_us));
                            }
                            _ => enrollment_audio_valid = false,
                        }
                    }
                    if let Err(error) = listener.send(&samples) {
                        shared.stages(request, &Times::new(begun, shared.measure_stages)).await;
                        // Its words never heard: taken as a person's (#10680).
                        crate::make_skill_local::lines_since().worded(request);
                        if marks.heard_out() {
                            return;
                        }
                        return shared.fail(request, FailedStage::InputOpen, &error).await;
                    }
                    if keep_sound {
                        if kept_sound.is_empty() && read_completed_at_us != 0 {
                            let length_us = samples.len() as u64 * 1_000_000
                                / u64::from(pai_audio::CAPTURE_RATE);
                            kept_from_us = read_completed_at_us.checked_sub(length_us);
                        }
                        let room = REREAD_MOST_SAMPLES.saturating_sub(kept_sound.len());
                        kept_sound.extend_from_slice(&samples[..samples.len().min(room)]);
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
    // A line admitted as the room's with the camera allowed (#2807): the
    // known face the cache names as of its end is looked for from the end
    // itself, not once the words are back, which on a lamp is often past the
    // end plus `KEEPER_WAIT` (reviewer-three's P2 on #3108). Whether it is
    // armed (the cache cold at its start, or gone cold by the end plus
    // `KEEPER_WAIT`: on lamp-c0a4 the eyes' known answer changed mid-line) is
    // decided there too; with the eyes' view (their passing id beside the
    // known answer, `PAI_EYES_SPEAKING=on`) it keeps only for a face they saw
    // in view as the line began, cold at its start or not: the known answer
    // also changes when a known person walks in (El's and reviewer-three's
    // P2s on #3108). Without the eyes' view, a line armed mid-line keeps for
    // nobody, and one begun cold only for a face named within one refresh
    // of its start. Who was seen speaking it is checked once the words are
    // in.
    let late_face = scope
        .as_ref()
        .filter(|scope| scope.may_look_later())
        .map(|lease| {
            let ends = lease.clone();
            let sight = shared.forget_sight.clone();
            tokio::task::spawn_blocking(move || match &sight {
                Some((eyes, known)) => ends.face_at_end_seen(
                    finishing,
                    Some(&|person: &str, since: Instant| {
                        eyes.known_in_view_since(known, person, since)
                    }),
                ),
                None => ends.face_at_end(finishing),
            })
        });
    let finish = async move {
        let finished = listener.finish(request).await;
        drop(stt_open);
        finished
    };
    tokio::pin!(finish);
    let finished = loop {
        tokio::select! {
            finished = &mut finish => {
                if shared.measure_stages && finished.is_ok()
                    && let Ok(mut marks) = times.lock() {
                    marks.stt_final_ready_us = Some(monotonic_us());
                }
                break finished
            },
        }
    };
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
            interim = Some(words);
        }
    }
    while let Some(result) = listened.as_mut().and_then(|all| all.try_recv().ok()) {
        words_heard.listened(result);
    }
    // The end of the request before it, sent again as this one's beginning, is
    // not words of its own: that request has been asked.
    let finished = if words_heard.only_carried()
        && kept_round::coming_answer(&shared, request).is_some()
        && finished
            .as_ref()
            .is_ok_and(|words| !words.trim().is_empty() || !line_words.is_empty())
    {
        eprintln!(
            "pai-voice second: request {request}: its only words are the end of the request before it, which is asked already: taken as no words"
        );
        interim = None;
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
    let interim = interim
        .map(|words| crate::unfinished_words::without_fillers(&words))
        .filter(|words| !words.trim().is_empty());
    let line_words = Some(line_words.join(" "))
        .map(|words| crate::unfinished_words::without_fillers(&words))
        .filter(|words| !words.trim().is_empty());
    // The coordinator's call, its words back after the next line began
    // (`PAI_SECOND_NAME_CARRIES`, [`NameWords::Coming`]): they go to that
    // line, kept for whom it was said by, and nothing of this one is said,
    // told or kept.
    let superseded = marks.words_back.lock().ok().and_then(|mut back| {
        back.0 = true;
        let tell = back.1.take();
        // Kept from here until it is asked, so that a line beginning at any
        // moment between finds it ([`overtaken`]). Under this lock, which
        // that line's start takes first.
        if tell.is_none()
            && shared.settled.is_some()
            && let Ok(words) = &finished
        {
            let words = persons_words(&shared, request, words, &said, &marks);
            if !words.trim().is_empty() {
                let harm = harm_said(&shared, &words);
                shared
                    .overtaken
                    .keep(request, words, harm, owed.every.clone());
            }
        }
        tell
    });
    if let Some(tell) = superseded {
        // Only within its 2.5 s: words later than that carry nothing.
        let in_time = marks
            .ended_at
            .lock()
            .ok()
            .and_then(|at| *at)
            // Up to WORDS_OUT_FOR (#9697): past its 2.5 s they go only to a
            // line with no words of its own ([`said_by_the_name`]).
            .is_some_and(|at| tokio::time::Instant::now() <= at + WORDS_OUT_FOR);
        let back = finished.as_ref().ok().filter(|_| in_time).cloned();
        let own = back
            .as_ref()
            .filter(|_| !marks.in_the_next.load(Ordering::Acquire))
            .map(|words| persons_words(&shared, request, words, &said, &marks));
        if let Some(words) = &own {
            if !words.trim().is_empty() {
                kept_round::rest_is_over(&shared, request);
            }
            owed.tell(words);
        }
        // Heard out ([`Engine::hear_out`]): for that alone.
        if tell.is_closed() {
            eprintln!(
                "pai-voice second: request {request}: its words {} after the next line began: for the hearing alone",
                if back.is_some() {
                    "came back"
                } else {
                    "did not come back"
                }
            );
            // Called, it is asked in the newer line's turn ([`overtaken`]).
            if let (Some(settled), Some(words)) = (&shared.settled, own)
                && !words.trim().is_empty()
            {
                let harm = harm_said(&shared, &words);
                let line = overtook(settled, request, words, harm).await;
                shared.overtaken.settled(request, line);
            }
            return;
        }
        if back.is_some()
            && let Some((_, kept)) = &shared.one_speaker
        {
            kept(request, said.lock().map_or((0, 0), |said| *said));
        }
        eprintln!(
            "pai-voice second: request {request}: {} after the next line began, and nothing of this line is said (PAI_SECOND_NAME_CARRIES)",
            match (&finished, in_time) {
                (Ok(words), true) => format!(
                    "its {} words came back: they go to it",
                    words.split_whitespace().count()
                ),
                (Ok(_), false) => "its words came back past 10 s from its end".to_owned(),
                (Err(_), _) => "its speech to text failed".to_owned(),
            }
        );
        // Its own words, however many, for a make whose turn was cut, words
        // on the way thrown away among them, as at the settled point below;
        // its speech to text failed, unknown, a person's (#10680).
        let thrown_away = line_words.is_some() || interim.is_some();
        match &finished {
            Ok(words) => crate::make_skill_local::lines_since().heard(
                request,
                words.split_whitespace().count() + usize::from(thrown_away),
            ),
            Err(_) => crate::make_skill_local::lines_since().worded(request),
        }
        // The call's verdict by its words (`PAI_CALL_WORDS_OVER_WAIT`,
        // #8073), as its own line's would be: words past the name are no
        // call for the line they go to.
        let _ = tell.send(back.map(|words| {
            let called = !shared.call_words_over_wait || call_stands(&words);
            ((words, called), tokio::time::Instant::now())
        }));
        return;
    }
    let text = match finished {
        Ok(text) => {
            reached(&times, |times| &mut times.words);
            // Its words, told before anything waits or judges it
            // (`PAI_NAME_REPEAT_NOT_A_CALL`, #3923).
            if let Some(back) = &shared.words_back {
                let window = said.lock().map_or((0, 0), |said| *said);
                back(request, window, &text);
            }
            eprintln!(
                "pai-voice second: request {request} heard {} words, the last {} ms after the line ended",
                text.split_whitespace().count(),
                finishing.elapsed().as_millis()
            );
            tell_whose_words(&shared, request, &text);
            text
        }
        Err(error) => {
            eprintln!("pai-voice second: request {request} speech to text failed: {error}");
            // Its words unknown: taken as a person's (#10680).
            crate::make_skill_local::lines_since().worded(request);
            crate::turn_ledger::failed_by(
                request,
                pai_msgs::doctor::CallKind::Stt,
                &error,
                finishing.elapsed(),
            );
            if shared.settled.is_some()
                && let Some(line) = asked_in_its_place(&shared, request).await
            {
                ask_mind(&shared, (request, scope), line.words, times, line.harm).await;
                return;
            }
            shared.stages(request, &times).await;
            return shared
                .fail(request, FailedStage::AwaitingResponse, &error)
                .await;
        }
    };
    // Admission still sees the usual evidence, including wake and echo
    // checks. Only this turn's final words can reach the agent.
    let setup_words = (setup_capture_valid
        && !text.trim().is_empty()
        && text.len() <= 4_096
        && !text.contains('\0'))
    .then(|| text.clone());
    // A cut-in over the lamp's answer whose final words came back empty,
    // though speech to text had words for it on the way (#4938's replay 2,
    // lamp-06c1 on 3 Nov at 02:34: "Stop Lamp." over a story committed with
    // 760 ms of speech, and its final words were none, so it was answered
    // as a cough). A stop among them is the stop it was
    // (`PAI_SPOKEN_STOP_ENDS`). Other partial words allow a repeat question.
    let on_the_way = words_on_the_way(&text, interim.clone(), marks.over_the_lamps_voice);
    // Whether a line is a stop is `pai-call`'s to say (contract 0.114): it is
    // told the words there were, and none is picked here for being one.
    let settles = shared.settled.is_some();
    let text = match on_the_way.as_deref() {
        Some(words)
            if !settles
                && shared.spoken_stop_ends
                && crate::spoken_stop::is_stop_request(words) =>
        {
            eprintln!(
                "pai-voice second: request {request}: its final words came back empty, but its {} words on the way were a stop: taken as said",
                words.split_whitespace().count()
            );
            words.to_owned()
        }
        _ => text,
    };
    // A cut-in committed before its yield's words came, whose words then
    // came a stop phrase while the commit waited for them (#5076, lamp-52e6
    // on 4 Nov: "Stop, Lamp." over a story, its own words back empty or
    // "Start land."): the stop it was (`PAI_STOP_WORDS_COMMIT_WAITS`).
    let stop_words = marks
        .stop_words
        .lock()
        .ok()
        .and_then(|mut words| words.take());
    // The words told for a line whose final ones came back empty: those that
    // were there on the way, or its yield's, whatever they say.
    let early_words = (settles && text.trim().is_empty())
        .then(|| on_the_way.clone().or_else(|| stop_words.clone()))
        .flatten();
    let text = match stop_words {
        Some(words)
            if !settles
                && !crate::spoken_stop::is_stop_request(&text)
                && crate::spoken_stop::is_stop_request(&words) =>
        {
            eprintln!(
                "pai-voice second: request {request}: its {} words were no stop, but its yield's words were: taken as said (PAI_STOP_WORDS_COMMIT_WAITS)",
                text.split_whitespace().count()
            );
            words
        }
        _ => text,
    };
    // A line in the clear whose final words came back empty, though speech
    // to text had a plain yes or no on the way, while a read-back awaits its
    // answer (#6840, lamp-9adf on 13 Nov: the owner's "Yes." to a calendar
    // move came back as 0 words, opened nothing, and the waiting write was
    // dropped at the next line). Only then, and only when the whole line's
    // words on the way (`line_words`, every result's, not the last segment's
    // alone: "Wait, not that one." then "Okay." is no yes) are the plain yes
    // or no; any other words on the way are thrown away as before, and the
    // journal counts them all. Those words exist for a line in the clear only
    // with `PAI_SECOND_UNFINISHED_WAIT` (`words_said` above); without it,
    // nothing changes. So too while an agent task's read-back waits for its
    // yes (#7027, `agent_tasks::awaits_yes`): the plain yes is then taken in
    // code before the chat round.
    let text = if on_the_way.is_none() && text.trim().is_empty() {
        let awaited = line_words.as_deref().is_some_and(|words| {
            crate::services::answer_awaited(words)
                || crate::skill_write_yes::answer_awaited(request, Instant::now())
                || crate::agent_tasks::awaits_yes(Instant::now())
        });
        match answer_on_the_way(&text, line_words.clone(), awaited) {
            Some(words) => {
                eprintln!(
                    "pai-voice second: request {request}: its final words came back empty; its {} words on the way answer a waiting read-back: taken as said (#6840)",
                    words.split_whitespace().count()
                );
                words
            }
            None => {
                // A line pai-name heard called at its start keeps them: the
                // person said "Hey Lamp" to it, and words a little off are
                // better than no answer at all (#9697, lamp-dbda on 11 Dec:
                // 9 called lines with their final words empty were held
                // silent in an office of people talking, against 2
                // answered). Any other line throws them away, as before.
                let window = said.lock().map_or((0, 0), |said| *said);
                let clear = !marks.over_the_lamps_voice
                    && !own_echo::in_the_tail(
                        window.0,
                        shared.said_until_us.load(Ordering::Relaxed),
                    );
                let called = called_at_its_start(shared.name_in_line.as_ref(), window, clear);
                match (called, line_words.as_deref()) {
                    (Some(score), Some(words)) if !words.trim().is_empty() => {
                        eprintln!(
                            "pai-voice second: request {request}: its final words came back empty; its {} words on the way go to it: pai-name heard it called at its start at {score:.3} (#9697)",
                            words.split_whitespace().count()
                        );
                        words.to_owned()
                    }
                    _ => {
                        if let Some(words) = line_words.as_deref() {
                            eprintln!(
                                "pai-voice second: request {request}: its final words came back empty; its {} words on the way are thrown away (#6840)",
                                words.split_whitespace().count()
                            );
                        }
                        text
                    }
                }
            }
        }
    } else {
        text
    };
    // Its words settled: a stop or a yes on the way, or a called line's
    // words, count as its own, and so do words on the way thrown away (the
    // Lead's ruling, 23 Dec: never speak over a person). That count alone
    // tells a make cut by it whether to say its line
    // (`make_skill_local::LinesSince`, #10680).
    let thrown_away = line_words.is_some() || interim.is_some();
    crate::make_skill_local::lines_since().heard(
        request,
        text.split_whitespace().count() + usize::from(thrown_away),
    );
    // What the agent is asked: the line's own words as settled here, its
    // words on the way among them when its final words came back empty (a
    // stop, a read-back's yes, a called line). Taken before they were, a
    // called line let out on its words on the way was asked with none, held
    // as a line with no words, and the person heard nothing (the main test
    // lamp, 21 Dec 09:53:05, request 15: called at 0.977, 4 such in 50 min).
    let agent_words = text.clone();
    // Snapshot the actual line before name carries or older words are
    // joined. Those may belong to someone else and never prove this name.
    let enrollment_allowed = shared.remember_speaker
        && !marks.count_only.load(Ordering::Acquire)
        && scope.as_ref().is_some_and(|lease| lease.is_current());
    let enrollment = if enrollment_allowed && enrollment_audio_valid {
        shared.enrollment_sight.as_ref().and_then(|eyes| {
            let (began_us, ended_us) = enrollment_audio?;
            let now_us = monotonic_us();
            let now = Instant::now();
            let from = now.checked_sub(Duration::from_micros(now_us.checked_sub(began_us)?))?;
            let to = now.checked_sub(Duration::from_micros(now_us.checked_sub(ended_us)?))?;
            let face = eyes.enrollment_speaker(from, to)?;
            crate::remember_speaker::Proof::heard(
                face,
                began_us,
                ended_us,
                &text,
                turn.enrollment_generation,
            )
        })
    } else {
        None
    };
    if enrollment_allowed && let Some(lease) = scope.as_ref() {
        crate::speaking_faces::saw_line_scoped(
            crate::speaking_faces::LineSeen {
                request,
                enrollment: enrollment.clone(),
                ..crate::speaking_faces::LineSeen::default()
            },
            lease,
        );
    }
    // Seeing someone speak: a line admitted as the known person's that any
    // other face spoke is the room's, before anything is told or filed with
    // it. Only ever narrowed (the first builder, #1722 00:23).
    // With `PAI_PERSON_SCOPE_SEEN`, no eyes to read is no face seen
    // speaking it: the room's (reviewer-two's P2 on #3437).
    let mut named = false;
    // Named by the one-face count rather than the mouth read
    // (`PAI_SECOND_NAME_ONE_FACE`): its journal line says so.
    let mut named_by_one_face = false;
    // Named by `speaking_faces::named_alone` (no face seen speaking it, their
    // face alone in view with at least one look of it read speaking, never
    // their mouth seen saying it), or by the one-face count with their mouth
    // read speaking in at least one look (lamp-06c1, stock 10538, S4
    // request 291: read speaking in 1 of 9 looks, still in 7, so never
    // `alone_in_view`). Only this may open their conversation going on, for
    // a keep only; a face never read speaking, silent, never does
    // (Thirteen's P1 and Heron's P2 on #5448).
    let mut opens_conversation = false;
    // Carried by the rule a silent face doesn't count in
    // (`PAI_CONVERSATION_CARRIES_PAST_SILENT`): judged again by the voice
    // once the rule has heard it.
    let mut carried_past_silent = false;
    // The carried person's own face, when a line is carried in full by
    // either rule below (`PAI_CONVERSATION_CARRIED_MEMORY`'s look).
    let mut carried_face: Option<String> = None;
    let mut one_face = false;
    // The session person's line (`PAI_SESSION_PERSON`): not narrowed for
    // another face in view, nor for another voice in the conversation.
    let mut session_theirs = false;
    // Marked below only when their own face is seen saying it.
    crate::memory_scope::mark_seen_line(request, None);
    if let Some(scope) = scope.as_ref()
        && let Some(person) = scope
            .scope()
            .and_then(|scope| scope.person())
            .map(str::to_owned)
        && let Some(why) = match &shared.speaking {
            Some((eyes, known)) => {
                let (speakers, pair, alone) =
                    line_sight(eyes, known, begun, finishing, shared.scope_seen).await;
                // `PAI_SKILL_YES_CARRY`: the lamp's question this line
                // answers, while a skill's yes is awaited after its
                // say-back (#7148); a short yes no face was found saying is
                // read again by the short-line rule.
                let yes_awaited = shared.skill_yes_carry
                    && crate::skill_write_yes::answer_awaited(request, Instant::now());
                let speakers = skill_yes_speakers(eyes, speakers, yes_awaited, begun, finishing);
                let asked = asked_for_carry(
                    yes_awaited,
                    || crate::skill_write_yes::asked_until(request, Instant::now()),
                    monotonic_us(),
                    Instant::now(),
                );
                // With `PAI_SERVICES`, who was seen saying it is kept for
                // the line's own services write before the chat begins: a
                // write is the owner's only when their face was seen saying
                // it (`services::seen_saying_owner`), and nothing else keeps
                // the reading without the room speaker.
                if shared.services_sight {
                    publish_room_line(
                        crate::speaking_faces::LineSeen {
                            request,
                            speakers: speakers.clone(),
                            known: pair.clone(),
                            enrollment: enrollment.clone(),
                        },
                        shared.remember_speaker,
                        Some(scope),
                    );
                }
                // Their face alone in view, none seen speaking it: the
                // room's scope, but its reply may be told the owner's typed
                // name (lamp-3e83; reviewer-three's P2 on #4090). A known
                // face not the owner's is told nothing by this rule alone
                // (`worker::known_person_for`).
                named = shared.scope_seen
                    && crate::speaking_faces::named_alone(&speakers, &person, pair.as_ref(), alone);
                opens_conversation = named;
                let known_face = pair.as_ref().map(|(_, face)| face.clone());
                // No face seen speaking it, in their conversation going on,
                // and no other face in view through it: carried as that
                // conversation's, never memory's (#4339, lamp-3e83).
                // Their own face only: a known answer naming someone else
                // names no face that may be in view.
                let own_face = pair
                    .as_ref()
                    .filter(|(name, _)| crate::known_faces::memory_person(name) == person)
                    .map(|(_, face)| face.as_str());
                // `PAI_SESSION_PERSON`: the session person's line, their own
                // face (or the face the eyes follow as them) in view and no
                // face not theirs seen speaking it, is read and kept as
                // theirs whatever other face is in view; no carry is needed.
                let own_in_view = eyes.face_followed_between(own_face, begun, finishing);
                let someone_elses =
                    crate::speaking_faces::someone_elses(&speakers, &person, pair.clone());
                let matched = scope
                    .scope()
                    .is_some_and(|admitted| !admitted.held() && !admitted.sticky());
                session_theirs = shared.session_person.as_ref().is_some_and(|session| {
                    let looked = eyes.looked_between(begun, finishing);
                    let line = crate::session_person::Line {
                        person: Some(&person),
                        matched,
                        in_view: own_in_view,
                        seen_saying: crate::speaking_faces::seen_saying(
                            &speakers,
                            &person,
                            pair.clone(),
                        ),
                        someone_elses,
                        others_in_view: looked
                            && !eyes.no_other_face_in_view(own_face, begun, finishing),
                        any_face: looked && !eyes.no_other_face_in_view(None, begun, finishing),
                    };
                    session_judged(session, request, &line, (shared.clock)())
                });
                // #8639, "Mine, unless stranger is seen" (the memory owner,
                // 30 Nov 15:1x on #8903): the guest's line, the room's and
                // marked, inside their session or not.
                if guest_seen(
                    own_in_view,
                    someone_elses,
                    matched,
                    own_face.is_some_and(|face| eyes.read_still_by_mesh(face, begun, finishing)),
                    crate::remember::guest::only_enrolled(&person),
                ) {
                    crate::remember::guest::mark_line(request, true);
                    if crate::remember::guest::on() {
                        eprintln!(
                            "pai-voice second: request {request}: a face not the known person's seen speaking it beside theirs{}",
                            crate::remember::guest::journal(true)
                        );
                    }
                }
                let carried = !session_theirs
                    && shared.scope_seen
                    && unseen_carry(
                        &shared,
                        eyes,
                        &speakers,
                        own_face,
                        (begun, finishing),
                        &person,
                        || {
                            shared
                                .carries
                                .as_ref()
                                .and_then(|going_on| going_on(request, asked))
                        },
                    )
                    .is_some_and(|keep_only| carry_into(&shared, scope, &person, keep_only));
                if carried {
                    carried_past_silent = shared.past_silent.is_some();
                    carried_face = own_face.map(str::to_owned);
                    eprintln!(
                        "pai-voice second: request {request}: no face was seen speaking it, in their conversation going on, {}: {} (PAI_CONVERSATION_CARRIES)",
                        carried_as(&shared),
                        carried_told(scope)
                    );
                }
                // Their own known face the one face in view through it by the
                // one-face count, the mouth not read, none seen speaking it,
                // not carried and no other voice heard: still named for the
                // reply (`PAI_SECOND_NAME_ONE_FACE`, the memory owner's call
                // of 5 Nov: "the 'talking' detection is not trustable";
                // lamp-06c1 request 6, the test face alone in 11 of 11 looks
                // and read still in 6, lost its name). Only the reply's name:
                // any face seen speaking it, theirs or not, or a second face
                // or voice, names nobody (the risk accepted for
                // `PAI_SECOND_MEMORY_HITS` on 4 Nov, a smaller leak).
                // Checked whether or not the mouth rule named it: that rule
                // names only the owner, by the typed name, so a known face
                // not the owner's that passed both was told nothing
                // (lamp-06c1, build 10343, request 42: the test face alone in
                // 12 of 12 looks, read speaking in 2, still in 4, unread in
                // 6, said "I don't remember your name").
                if shared.name_one_face
                    && shared.scope_seen
                    && !carried
                    && crate::speaking_faces::named_one_face(
                        &speakers,
                        &person,
                        pair.as_ref(),
                        own_face.is_some_and(|face| eyes.one_face_in_view(face, begun, finishing)),
                        !no_other_voice_known(shared.one_face.as_deref()),
                    )
                {
                    named = true;
                    named_by_one_face = true;
                    opens_conversation |=
                        own_face.is_some_and(|face| eyes.read_speaking_in(face, begun, finishing));
                }
                one_face = !carried
                    && shared.scope_seen
                    && speakers.is_empty()
                    && one_face_theirs(
                        shared.one_face.as_deref(),
                        eyes,
                        own_face,
                        begun,
                        finishing,
                    );
                // `PAI_KEEP_QUIETLY`: a quiet keep only on a line their own
                // face alone was seen saying (the Reviewer-lead's 18:51 P2 on
                // #5053), or, with `PAI_KEEP_QUIETLY_ONE_FACE` (the memory
                // owner's call of 17 Nov: mouth detection blocks only a
                // forget's yes), on one no face was seen speaking, their own
                // face the one face in view or the line carried, and no other
                // voice heard; any other stays ask-first.
                if crate::keep_quietly::on() {
                    let alone = crate::keep_quietly::alone(
                        &speakers,
                        own_face.is_some_and(|face| eyes.one_face_in_view(face, begun, finishing)),
                        carried,
                        no_other_voice_shown(&shared),
                    );
                    if crate::keep_quietly::saw(request, &person, &speakers, pair.clone(), alone) {
                        eprintln!(
                            "pai-voice second: request {request}: no face was seen speaking it, the known person's face the one face in view or the line carried in their conversation, no other voice heard: a quiet keep counts as theirs (PAI_KEEP_QUIETLY_ONE_FACE)"
                        );
                    }
                }
                let theirs = carried
                    || !crate::speaking_faces::not_theirs(
                        &speakers,
                        &person,
                        pair,
                        shared.scope_seen,
                    );
                let note = crate::speaking_faces::seen_speaking_note(
                    &speakers,
                    theirs,
                    known_face.as_deref(),
                )
                // With no face seen speaking it, what the eyes' looks held, in
                // counts (lamp-29e7: 18 of 20 lines so, nothing to say why).
                .map(|note| {
                    if speakers.is_empty() && shared.scope_seen {
                        format!(
                            "{note} [{}]",
                            eyes.sight_told(known_face.as_deref(), begun, finishing)
                        )
                    } else {
                        note
                    }
                });
                // Kept as theirs: one line saying whose face it was, so a
                // journal with two faces in view tells which one it went to.
                if theirs && let Some(note) = &note {
                    eprintln!(
                        "pai-voice second: request {request}: {note}: told and kept as theirs"
                    );
                }
                // Remember the speaker for a later line answering these words.
                crate::memory_scope::mark_seen_line(
                    request,
                    (theirs && !carried && !speakers.is_empty()).then_some(person.as_str()),
                );
                note.filter(|_| !theirs)
            }
            None => shared
                .scope_seen
                .then(|| "no eyes read who spoke it (PAI_PERSON_SCOPE_SEEN)".to_owned()),
        }
    {
        // `PAI_PERSON_SCOPE_ONE_FACE_READS` (#5522): the line the one-face
        // rule takes is not narrowed, but told and read as theirs, its
        // forgets and yeses theirs (#10529); checked again once the line is judged, for its
        // own voice (below). The chat begun on its early words was told as
        // theirs, and stays.
        if session_theirs && scope.read_by_one_face() {
            eprintln!(
                "pai-voice second: request {request}: the session person's face in view, no face not theirs seen speaking it: told, read and kept as theirs, its forgets and yeses theirs (PAI_SESSION_PERSON)"
            );
        } else if one_face && shared.one_face_reads && scope.read_by_one_face() {
            eprintln!(
                "pai-voice second: request {request}: no face was seen speaking it, the known person's face the one face in view and no other voice heard: told, read and kept as theirs, its forgets and yeses theirs (PAI_PERSON_SCOPE_ONE_FACE_READS)"
            );
        } else {
            scope.narrow_to_room();
            if one_face && scope.take_by_one_face() {
                eprintln!(
                    "pai-voice second: request {request}: no face was seen speaking it, the known person's face the one face in view and no other voice heard: told and read as the room's, its keep theirs (PAI_PERSON_SCOPE_ONE_FACE)"
                );
            }
            if named {
                if named_by_one_face {
                    scope.name_for_reply_by_one_face();
                } else {
                    scope.name_for_reply();
                }
                // Its room's exchange opens their conversation going on for a
                // keep-only carry when `named_alone` named it, or the one-face
                // count with their mouth read speaking once, and the voice rule
                // is there with no other voice known, failing closed (lamp-06c1,
                // 5 Nov and 6 Nov, S4; Thirteen's P1 on #5448).
                if opens_conversation && no_other_voice_shown(&shared) {
                    scope.name_for_conversation();
                }
                // Only the one-face count tells a known face its name; the mouth
                // rule alone reaches the reply only as the owner's typed name
                // (`worker::known_person_for`).
                let told = if named_by_one_face {
                    "its reply told their name (PAI_SECOND_NAME_ONE_FACE)"
                } else {
                    "its reply may be told only the owner's typed name"
                };
                eprintln!(
                    "pai-voice second: request {request}: {why}, the known person's face alone in view: kept as the room's, {told}"
                );
            } else {
                eprintln!(
                    "pai-voice second: request {request}: {why}: told and kept as the room's"
                );
            }
        }
    }
    // `PAI_SESSION_PERSON`: a line admitted as the room's ends the session
    // person's session with a face in view, or begins a room's with a guest.
    if let (Some(session), Some(lease), Some((eyes, _))) = (
        shared.session_person.as_ref(),
        scope.as_ref(),
        shared.speaking.as_ref(),
    ) && lease.admitted_person().is_none()
    {
        let looked = eyes.looked_between(begun, finishing);
        let any_face = looked && !eyes.no_other_face_in_view(None, begun, finishing);
        session_judged(
            session,
            request,
            &crate::session_person::Line {
                any_face,
                others_in_view: any_face,
                ..crate::session_person::Line::default()
            },
            (shared.clock)(),
        );
    }
    // A line admitted as the room's, no face named for it (lamp-06c1, 29 Oct:
    // 5 of 68 turns with the person in view throughout), in a known person's
    // conversation going on: carried as that conversation's, as their own
    // unseen line is above, when no face was seen speaking it and the eyes
    // saw no face but theirs through it (#4339). Never memory's.
    if let (Some(lease), Some(going_on), Some((eyes, known))) =
        (scope.as_ref(), shared.carries.as_ref(), &shared.speaking)
        && shared.scope_seen
        && lease.admitted_person().is_none()
        && lease.scope().is_some_and(|scope| scope.person().is_none())
        && let Some((person, keep_only)) = going_on(
            request,
            // `PAI_SKILL_YES_CARRY`: from the lamp's question (#7148).
            asked_for_carry(
                shared.skill_yes_carry,
                || crate::skill_write_yes::asked_until(request, Instant::now()),
                monotonic_us(),
                Instant::now(),
            ),
        )
    {
        let (speakers, pair, _) = line_sight(eyes, known, begun, finishing, true).await;
        let face = pair
            .as_ref()
            .filter(|(name, _)| crate::known_faces::memory_person(name) == person)
            .map(|(_, face)| face.as_str());
        if speakers.is_empty()
            && no_other_shown(&shared, eyes, face, begun, finishing)
            && eyes.face_seen_between(
                face,
                begun.checked_sub(CARRY_UNSEEN_WITHIN).unwrap_or(begun),
                finishing,
            )
            && carry_into(&shared, lease, &person, keep_only)
        {
            carried_past_silent = shared.past_silent.is_some();
            carried_face = face.map(str::to_owned);
            eprintln!(
                "pai-voice second: request {request}: admitted as the room's, no face seen speaking it, in a known person's conversation going on, {}: {} (PAI_CONVERSATION_CARRIES)",
                carried_as(&shared),
                carried_told(lease)
            );
        }
    }
    // Carried in full, by either rule above, with
    // `PAI_CONVERSATION_CARRIED_MEMORY` (the memory owner's decision of 9
    // Nov, after lamp-06c1's S14 run): read and kept as the carried person's,
    // as a lone known face's line is, no forget, correction or rule run on
    // it, and no yes but to a face rename held for them
    // (`PAI_NAMES_RENAME_YES`, `held_rename::carried_one_face`, #6859),
    // never journalled. Only with the one-face rule's tracker there
    // and no other voice it recorded in the conversation, nor
    // `past_silent`'s sign of another person: fails closed, so with no
    // tracker an off-camera guest's line just after their face stays held
    // and the room's (Thirteen's P2 on #5842). And only with their own face
    // the one face in view through the line, by the one-face count
    // (`SpeakingFaces::one_face_in_view`), as a lone known face's line is
    // read: a face seen only in the seconds before, gone or out of view as
    // it is said, is not enough (Jarvis's P2 on #5842: an off-camera guest
    // just after they walked out). The rule must also judge the line's own
    // voice, checked once it has (below). A keep-only carry stays as
    // before.
    let mut carried_memory = false;
    if shared.carried_memory
        && no_other_voice_shown(&shared)
        && let (Some(lease), Some((eyes, _))) = (scope.as_ref(), &shared.speaking)
        && carried_face
            .as_deref()
            .is_some_and(|face| eyes.one_face_in_view(face, begun, finishing))
        && lease.read_carried()
    {
        carried_memory = true;
        eprintln!(
            "pai-voice second: request {request}: carried: read and kept as theirs, a keep written at once; no forget, correction or rule runs on it, and no yes but to a face rename held for them (PAI_NAMES_RENAME_YES), never journalled (PAI_CONVERSATION_CARRIED_MEMORY)"
        );
    }
    // Carried, by either rule above, with `PAI_CONVERSATION_CARRIED_SAVES`:
    // its keep is held for the carried person's yes, their face seen saying
    // it, never written at once (the first builder's call on #4508).
    if !carried_memory
        && shared.carried_saves
        && let Some(lease) = scope.as_ref()
        && lease.save_carried()
    {
        eprintln!(
            "pai-voice second: request {request}: carried: a keep waits for their yes, their face seen saying it; no reads, forgets or yes (PAI_CONVERSATION_CARRIED_SAVES)"
        );
    }
    // A late look's keeper (#2807): the known face named by the line's end
    // (looked for from `finishing`, above), waiting at most `KEEPER_WAIT`
    // past it, and only if no other face was seen speaking it (the same
    // evidence and rule as the guard above, Eighth's P1 on #3108). Decided
    // beside the turn, never delaying it, and recorded for the keep
    // (`ScopeLease::keeper_within`).
    if let (Some(lease), Some(late_face)) = (scope.as_ref(), late_face) {
        let lease = lease.clone();
        let speaking = shared.speaking.clone();
        let seen_only = shared.scope_seen;
        let one_voice = shared.one_face.clone();
        let one_face_reads = shared.one_face_reads;
        tokio::spawn(async move {
            let found = late_face.await.ok().flatten();
            let named_late = found.is_some();
            let keeper = match (found, speaking) {
                (Some(person), Some((eyes, known))) => {
                    let (speakers, pair, _) =
                        line_sight(&eyes, &known, begun, finishing, seen_only).await;
                    // Their known face the one face through it, and no other
                    // voice: the keep is theirs, every read and forget the
                    // room's (`PAI_PERSON_SCOPE_ONE_FACE`, reviewer-three's
                    // P1 on #4584, option 2).
                    let own_face = pair
                        .as_ref()
                        .filter(|(name, _)| crate::known_faces::memory_person(name) == person)
                        .map(|(_, face)| face.clone());
                    let one_face = seen_only
                        && speakers.is_empty()
                        && one_face_theirs(
                            one_voice.as_deref(),
                            &eyes,
                            own_face.as_deref(),
                            begun,
                            finishing,
                        );
                    if crate::speaking_faces::not_theirs(&speakers, &person, pair, seen_only) {
                        if one_face && one_face_reads && lease.keep_for_one_face_recorded(&person) {
                            eprintln!(
                                "pai-voice second: request {request}: no face was seen speaking it, the known person's face the one face in view and no other voice heard: its keep, record, forgets and yeses are theirs, its reads the room's as told (PAI_PERSON_SCOPE_ONE_FACE_READS)"
                            );
                        } else if one_face && lease.keep_for_one_face(&person) {
                            eprintln!(
                                "pai-voice second: request {request}: no face was seen speaking it, the known person's face the one face in view and no other voice heard: its keep is theirs, its reads the room's (PAI_PERSON_SCOPE_ONE_FACE)"
                            );
                        } else {
                            eprintln!(
                                "pai-voice second: request {request}: {}: its keep stays the room's",
                                if speakers.is_empty() {
                                    "no face was seen speaking it (PAI_PERSON_SCOPE_SEEN)"
                                } else {
                                    "a face not the known face's was seen speaking it"
                                }
                            );
                        }
                        None
                    } else {
                        Some(person)
                    }
                }
                (Some(_), None) if seen_only => {
                    eprintln!(
                        "pai-voice second: request {request}: no eyes read who spoke it (PAI_PERSON_SCOPE_SEEN): its keep stays the room's"
                    );
                    None
                }
                (found, _) => found,
            };
            // `PAI_OWNER_AWAY_KEEP` (#9374): no face named for it by its
            // end, the owner named at the desk within 5 min, no other face
            // seen since and the one-face rule's tracker there with no other
            // voice: its keep and record are the owner's, its reads the
            // room's. A face named late but refused (another face seen
            // speaking it, Seventh's P2 on #9382) is none of it, nor a line
            // with no tracker to hear another voice (fails closed, his P1).
            // Decided before the record, which the keep waits for
            // (`ScopeLease::keeper_within`).
            if !named_late
                && let Some(owner) = crate::at_desk::owner_away()
                && no_other_voice_known(one_voice.as_deref())
                && lease.keep_for_owner_away(&owner)
            {
                eprintln!(
                    "pai-voice second: request {request}: no face named for it, the owner named at the desk within 5 min and no other face seen since: its keep and record are the owner's, its reads the room's, no forget runs on it (PAI_OWNER_AWAY_KEEP)"
                );
            }
            lease.record_keeper(keeper);
        });
    }
    // Who the eyes saw saying this line, with the known person and their
    // face as they were when it was heard, for a line asking to forget, whose
    // "forget my face" on a room's line forgets only a face seen saying it
    // (`known_faces::forget_name`, El's P2 on #3018). Read only then.
    if let Some((eyes, known)) = &shared.forget_sight {
        let asks = crate::remember::asks_to_forget(&text);
        if asks {
            // Each id with the eyes' boot, the known face's too: after the
            // eyes start again a passing id names someone else (#3037).
            let speakers = eyes.speakers_with_boot(begun, finishing);
            let (eyes, known) = (eyes.clone(), known.clone());
            let pair = tokio::task::spawn_blocking(move || eyes.known_with_boot(&known))
                .await
                .ok()
                .flatten();
            {
                let seen = crate::speaking_faces::LineSeen {
                    request,
                    speakers: speakers.clone(),
                    known: pair.clone(),
                    enrollment: enrollment.clone(),
                };
                if shared.remember_speaker {
                    if let Some(lease) = scope.as_ref() {
                        crate::speaking_faces::saw_line_scoped(seen, lease);
                    }
                } else {
                    crate::speaking_faces::saw_line(seen);
                }
            }
        } else if crate::remember::room_speaker_on() {
            // Who said a room line (#2849, the room speaker): the
            // same reading, kept for the line's own writes (its exchange,
            // a remember it asks for), never waited for: the known answer is
            // read beside the turn, and a line whose reading isn't in yet
            // when it is written simply has no speaker.
            let speakers = eyes.speakers_with_boot(begun, finishing);
            let (eyes, known) = (eyes.clone(), known.clone());
            let enrollment = enrollment.clone();
            let lease = scope.clone();
            let remember_speaker = shared.remember_speaker;
            drop(tokio::task::spawn_blocking(move || {
                publish_room_line(
                    crate::speaking_faces::LineSeen {
                        request,
                        speakers,
                        known: eyes.known_with_boot(&known),
                        enrollment,
                    },
                    remember_speaker,
                    lease.as_ref(),
                );
            }));
        }
    }
    // Onboarding's sentence (#1803): its words go to the coordinator to
    // be counted, and nowhere else. The model is never asked, so there is
    // no answer to it to keep or say, and no later request begins with it:
    // not its words, nor its sound (dropped at `CountOnly`).
    if marks.count_only.load(Ordering::Acquire) {
        owed.tell(&persons_words(&shared, request, &text, &said, &marks));
        if shared
            .emit(ProviderOutput::Transcript {
                request: None,
                text,
                finished: true,
            })
            .await
        {
            shared
                .emit(ProviderOutput::TurnComplete {
                    request,
                    idle: true,
                })
                .await;
        }
        return;
    }
    // Report a bare practice call for the setup measurement before its
    // transcript arrives. The mark never consumes a turn or its answer.
    if marks.step_call.load(Ordering::Acquire)
        && before
            .as_ref()
            .is_none_or(|before| before.trim().is_empty())
        && (if crate::onboarding::walk_v2::on() {
            crate::onboarding::walk_v2::hey_lamp_first(&text)
        } else {
            name_alone(&text)
        })
        && !shared.emit(ProviderOutput::StepCallHeard { request }).await
    {
        return;
    }
    if let Ok(mut last) = shared.heard_last.lock() {
        *last = Some((request, text.clone()));
    }
    // A write waiting for its "send" counts this line with its request,
    // before it is judged as the lamp's echo below (`Echo::Held`): only a
    // line so counted is taken off as one (`crate::services`, #5846).
    if text.chars().any(char::is_alphanumeric)
        && let Ok(mut thread) = crate::thread::THREAD.lock()
    {
        thread.line_heard(request, std::time::Instant::now());
    }
    let words = early_words
        .as_deref()
        .filter(|_| text.trim().is_empty())
        .unwrap_or(&text);
    owed.tell(&persons_words(&shared, request, words, &said, &marks));
    if !shared
        .emit(ProviderOutput::Transcript {
            request: None,
            text: text.clone(),
            finished: true,
        })
        .await
    {
        return;
    }
    // Only current captured words authorize a recording: neither a carried
    // prefix nor the synthetic name below can supply a new spoken identity.
    turn.captured &= !text.trim().is_empty();
    // `PAI_NAME_WORDS_SHADOW` counts what these words began with, as the
    // speech to text wrote them: noted here, before any are put in or mended.
    name_words::raw(request, &text);
    // `PAI_NAME_WORDS`: what they open with is the rule's line read.
    if let Some(rule) = &shared.name_rule {
        rule.words(request, &text);
    }
    // Kept as written, for a line said by this one's name, or by the name
    // before it (below).
    let heard_own = text.clone();
    // What was heard in this request is told as heard; the model is asked
    // with the words of the one it goes on from before them.
    let went_on = before
        .as_ref()
        .is_some_and(|before| !before.trim().is_empty());
    let text = match before {
        Some(before) if !before.trim().is_empty() => {
            eprintln!(
                "pai-voice second: request {request} goes on from the request given up: its {} words begin it",
                before.split_whitespace().count()
            );
            format!("{} {}", before.trim(), text.trim())
        }
        _ => text,
    };
    // No words of the person's in it, however it is asked below.
    let heard_none = text.trim().is_empty();
    // Only the lamp's name, and its words came back empty, as a lone name
    // often does: asked as the name the coordinator heard, or it would go
    // unanswered as a sound (#1712).
    let called = marks.called.load(Ordering::Acquire);
    // With `PAI_CALL_WORDS_OVER_WAIT=on` (#8073), the coordinator's call
    // stands only while the heard words are none or only the name
    // ([`call_stands`]): words past the name are judged as they are, as a
    // line begun with the name and no `Called` is. Read once here: every
    // use of `called` below (the name's wait and carry, a night's hold,
    // `CALLED_NOTE`, the say-back's and clash's name-only line) reads it.
    let called = if called && shared.call_words_over_wait && !call_stands(&text) {
        eprintln!(
            "pai-voice second: request {request}: the coordinator ended it as only the lamp's name, but its {} words go past the name: judged by its words, not as a call (PAI_CALL_WORDS_OVER_WAIT)",
            text.split_whitespace().count()
        );
        false
    } else {
        called
    };
    // The call word put in for a line with no words below is the
    // coordinator's, not the person's: the
    // rule judges the line by its own (empty) words, so it counts as called
    // only on a sure hearing or a face turned to the lamp, never as "its
    // words calling it" (#8114: lamp-74ff, 23 Nov 16:17:44, a 0-word line in
    // a busy room answered as "the text shows it was called", then seven
    // lines of the room's talk answered as its conversation).
    let wordless_call = called && heard_none && shared.wordless_by_own_words;
    let text = if called && text.trim().is_empty() {
        eprintln!(
            "pai-voice second: request {request}: only the lamp's name was said, and no words of it came back: asked as the name"
        );
        called_words()
    } else {
        text
    };
    // Said by the lamp's name just before, whose request this line dropped
    // (`PAI_SECOND_NAME_CARRIES`), when one person said both: the name's
    // words go before its own when they begin with the name, else "Lamp, "
    // does, unless its words begin with the name already; with no words of
    // its own, it is the name's line. Otherwise it is judged as its own.
    let name_of = match marks.name_of.lock().ok().and_then(|mut name| name.take()) {
        Some(name) => {
            let own = said.lock().map_or((0, 0), |said| *said);
            said_by_the_name(&shared, request, name, own, text.trim().is_empty()).await
        }
        None => None,
    };
    // `PAI_NAME_WORDS`: a line said by the name just before opens with
    // that name's own words, as the person said them, then its own: its
    // window already begins with the name's line (`said_from`), so the
    // hearing ruled is the name's, and its words must be too. Without
    // them, "Hey Lamp." then a line of no words was ruled on the empty
    // line (lamp-dbda, 11 Dec, DAY yw play 398: requests 158 and 159, 0.987,
    // no call, #9697). Only the person's own words: none put in for them.
    if let (Some(rule), Some(name)) = (&shared.name_rule, &name_of)
        && !name.heard.trim().is_empty()
    {
        rule.words(
            request,
            &format!("{} {}", name.heard.trim(), heard_own.trim()),
        );
    }
    let wordless = text.trim().is_empty();
    if name_of.is_some() {
        marks.name_carried.store(true, Ordering::Release);
    }
    // What the rule judges (#8114): the
    // line's own words, never a call word put in, neither this line's (a
    // wordless call) nor one carried from the name before it. A name said
    // by the person ("Hey Lamp", then the rest) is still judged with it.
    let own_words = if wordless_call {
        String::new()
    } else {
        text.clone()
    };
    let judged_by_own = match &name_of {
        Some(name) => name.put_in,
        None => wordless_call,
    };
    let (text, called) = match &name_of {
        // The call's own words, back late (#9697): this line is the call.
        Some(name) if wordless && name.late && !name.words.trim().is_empty() => {
            (name.words.clone(), true)
        }
        Some(name) if wordless && name_first(&name.words) => (
            name.words.clone(),
            called || name.called || name_alone(&name.words),
        ),
        Some(_) if wordless => (called_words(), true),
        Some(_) if crate::attention::begins_with_the_name(&text) => (text, called),
        Some(name) if name_first(&name.words) => {
            (format!("{} {}", name.words.trim(), text.trim()), called)
        }
        Some(_) => (
            format!("{}, {}", crate::call_name::name(), text.trim()),
            called,
        ),
        None => (text, called),
    };
    // Only the lamp's name, short and begun with it, or the coordinator
    // heard the name and nothing more (`Called`; the words may be a name
    // misheard, "Life."): its answer waits for the line after it, which
    // drops this request; with none, the name alone is answered as a call,
    // a short line as it is (`PAI_SECOND_NAME_CARRIES`). A line said by a
    // name waits no more.
    // With `PAI_NAME_ALONE_LOOKS`, a name said again inside a held name's
    // wait ("Lamp?" once more, or a call pai-name heard: "Hi Lamp.",
    // "Life.") is still only the name: it waits again, a look and no reply,
    // so the question after it is still said by it.
    // `PAI_NAME_ALONE_GREETED` (#9995): the name after a calling greeting
    // ("Hi Lamp.") is the name alone, as a call, though no call's wait ended it:
    // in the 20 s window it waits for the line after it, and is held with
    // `PAI_NAME_ALONE_LOOKS`, as the same words are when pai-name's call
    // opened the line.
    // A short line that is the name as speech-to-text misheard it, after a
    // greeting at most ("Hello, ma'am.", "Alam.", [`name_heard_as`]), is the
    // name alone too: answered at once, its reply landed on the question
    // said after it (#9784).
    let called =
        called || (shared.name_alone_greeted && greeted_name_alone(&text)) || name_heard_as(&text);
    let name_again = shared.name_alone_looks && name_of.is_some() && (called || name_alone(&text));
    // A detector-only call between a service read-back and its answer
    // deserves a prompt acknowledgment. Never turn it into consent.
    let acknowledge_call =
        called && heard_none && name_of.is_none() && crate::services::awaits_an_answer();
    let name_waits = shared.name_carries
        && !acknowledge_call
        && (name_of.is_none() || name_again)
        && !whole_already(&text)
        && (called || name_first(&text));
    if name_waits {
        // Only the name, asleep for the night, resting through sounds
        // (#4285): held back, the lamp only stirs, so the wait is the
        // stir's hold, and a person who sees the head lift and asks within
        // it is answered (the reviewer's P2 on #4285).
        let held = (called || name_alone(&text))
            .then(|| name_alone_held(&shared))
            .flatten();
        let night = held.is_some();
        let carries_for = if night {
            NIGHT_NAME_CARRIES_FOR
        } else {
            NAME_CARRIES_FOR
        };
        let left = carries_for.saturating_sub(finishing.elapsed());
        if called || name_alone(&text) {
            eprintln!(
                "pai-voice second: request {request}: only the lamp's name: its answer waits {} ms for the line after it (PAI_SECOND_NAME_CARRIES{})",
                left.as_millis(),
                match held {
                    Some(NIGHT_REST_HELD) => {
                        ", the stir's hold: asleep for the night, PAI_REST_THROUGH_SOUNDS"
                    }
                    Some(_) => ", the stir's hold: the lamp only looks, PAI_NAME_ALONE_LOOKS",
                    None => "",
                }
            );
        } else {
            eprintln!(
                "pai-voice second: request {request}: its {} words begin with the lamp's name and stop short: its answer waits for the line after it (PAI_SECOND_NAME_CARRIES)",
                text.split_whitespace().count()
            );
        }
        let window = said.lock().map_or((0, 0), |said| *said);
        // Kept for whom the line after it is said by, before either is
        // judged: this one never is if one comes.
        if let Some((_, kept)) = &shared.one_speaker {
            kept(request, window);
        }
        let wait = NameWait {
            request,
            session: turn.session,
            privacy: turn.privacy_generation,
            // A name said again inside a held call's wait keeps that call
            // (the Reviewer-lead's P2-3 on #9941): an uncalled "Lamp?" after
            // "Hey Lamp" must not drop it.
            words: NameWords::Known((
                text.clone(),
                called || (name_again && name_of.as_ref().is_some_and(|name| name.called)),
            )),
            until: tokio::time::Instant::now() + left,
            said_from: window.0,
            put_in: wordless_call,
            heard: Some(heard_own.clone()),
            until_us: if window.1 > 0 {
                window
                    .1
                    .saturating_add(u64::try_from(carries_for.as_micros()).unwrap_or(u64::MAX))
            } else {
                u64::MAX
            },
            late_until: None,
            words_late_after: None,
            begun_late: false,
        };
        // The wait's end on the rule's clock: the carry runs from it to the
        // line's first sound, as the rule's own carry after a call does.
        let wait_end_us = wait.until_us;
        if let Ok(mut waits) = shared.name_waits.lock() {
            *waits = Some(wait);
        }
        // A held call keeps its carry by day, from the wait's end, as if
        // answered there and let out as a call without the switch. It is set
        // now, not at the wait's end: a line begun inside the wait ends this
        // one, and when it isn't joined to the name it would find no carry
        // (Nova, 11 Dec 13:1x, scene B: the question began 2.6 s into a
        // 4.6 s wait and was held). Not at night, whose stirred call was
        // never let out (the Reviewer-lead's P2 (G)).
        if shared.name_alone_looks
            && called
            && held == Some(NAME_LOOKS_HELD)
            && let Ok(mut held_call) = shared.held_call.lock()
        {
            *held_call = Some((tokio::time::Instant::now() + left, wait_end_us));
        }
        tokio::time::sleep(left).await;
        // Nothing began in it: the wait, and the name's carry, are over.
        // With `PAI_NAME_ALONE_LOOKS`, a held name is kept a little longer
        // for a line begun inside it whose Start comes late.
        if let Ok(mut waits) = shared.name_waits.lock() {
            if shared.name_alone_looks && held.is_some() {
                if let Some(wait) = waits.as_mut().filter(|wait| wait.request == request) {
                    wait.late_until = Some(tokio::time::Instant::now() + LATE_START_GRACE);
                }
            } else {
                waits.take_if(|wait| wait.request == request);
            }
        }
        eprintln!(
            "pai-voice second: request {request}: no line came after its name: answered as {}",
            if called || name_alone(&text) {
                "a call"
            } else {
                "it is"
            }
        );
    }
    // The name alone is answered as a call: the name for one word misheard,
    // else its words, told it was a call as without the switch. A short
    // line begun with the name is answered as it is.
    // Whether its words, before any are asked as the name, are the name
    // alone ("Hey Lamp"), not "Hey Lamp, no.", nor one word asked as it.
    let only_the_name = name_alone(&text);
    let (text, called) = match name_waits {
        true if !name_first(&text) && past_a_greeting(&text).len() <= 1 => (called_words(), true),
        true => {
            let alone = name_alone(&text);
            (text, called || alone)
        }
        false => (text, called),
    };
    // A line already whole ([`whole_already`]: a question, a stop, or a
    // sentence past its first word) is never only the name: it is asked as
    // it is, not told it was a call and answered with "Yes?" (lamp-4ace,
    // 25 Oct: the name heard in "Nice. And what was my sister's name
    // again?" was told as a call, and the model answered "May.").
    let called = called && !whole_already(&text);
    // Its words end before a name: answered no sooner than
    // [`OPEN_NAME_WITHIN`] after the line's end, so the name said next goes
    // on from it (#2135). A newer line drops this request,
    // and this wait with it.
    if shared.open_name && crate::known_faces::opens_a_name(&text) {
        let left = OPEN_NAME_WITHIN.saturating_sub(finishing.elapsed());
        eprintln!(
            "pai-voice second: request {request}: its words end before a name: its answer waits {} ms for it (#2135)",
            left.as_millis()
        );
        tokio::time::sleep(left).await;
        eprintln!("pai-voice second: request {request}: no name came after it: answered as it is");
    }
    let empty = text.trim().is_empty();
    // A line of no words, even one asked as the name ("Lamp."), or one that
    // was a call of the lamp's name alone (`called` and `only_the_name`:
    // "Hey Lamp", never "Hey Lamp, no.", whose decline drops the write, nor
    // a lone "No." asked as the name): the lamp's answer to it is no answer of a new request's
    // to a waiting write's read-back (`services::answered_in_place`), so
    // the yes after it still sends (lamp-9adf, 14 Nov: "Hey Lamp" between
    // an event's read-back and its "Yes." was answered as a call, and the
    // yes found the event dropped, #6363). Not one said by the name just
    // before, whose words go with it.
    if empty || ((heard_none || (called && only_the_name)) && name_of.is_none()) {
        crate::services::answered_in_place(request);
    }
    // Only the lamp's name, or said by it (`PAI_SECOND_NAME_CARRIES`): it
    // shows it was said to the lamp, so it is never held as a short sound.
    // Nor a line begun with the name set off at its start, however many
    // words follow it (#4449:
    // "Lamp, can you tell me" was held so; #7834: on lamp-9adf, where the
    // switch is off, "Lamp, put it back." was, 2 times in 5).
    let marked = checked.is_some_and(|sound| sound.load(Ordering::Acquire))
        && !crate::not_speech::short_word(&text)
        && !name_waits
        && name_of.is_none()
        && !name_at_start(&text);
    // Nor one pai-name heard the name in at its own bar (`--least`), its
    // words come back as another word: it shows it was said to the lamp,
    // and the rule judges it as any line, where a line of one or two words,
    // not a question, with nothing written for the name, is still not
    // answered on the hearing alone (#7918). On lamp-52e6 on 19 Nov
    // "Lamp?", heard at 0.917, was held so (#7891). Only one begun clear of
    // the lamp's voice and its echo tail: on lamp-4ace pai-name heard the lamp's
    // own reply at 0.990 (the Reviewer-lead's P2 on #7994).
    let began_clear_of_the_lamp = !marks.over_the_lamps_voice
        && !own_echo::in_the_tail(
            said.lock().map_or(0, |said| said.0),
            shared.said_until_us.load(Ordering::Relaxed),
        );
    let heard_at = shared
        .name_in_line
        .as_ref()
        .filter(|_| marked && began_clear_of_the_lamp)
        .and_then(|best| best(said.lock().map_or((0, 0), |said| *said)))
        .filter(|score| *score >= crate::called::LEAST_SCORE);
    if let Some(score) = heard_at {
        eprintln!(
            "pai-voice second: request {request}: a short sound, but pai-name heard the name in it at {score:.3}: judged as a line (#7891)"
        );
    }
    let marked = marked && heard_at.is_none();
    // A sound with a word in it, right after the lamp's own question in a
    // conversation going on, is the person's answer, as on the Live route
    // (lamp-4ace, 17 October 16:11: "Yes. Please start it." heard as
    // "bien"). The rule (`heed`) judges it as it does any line.
    let asked_by_the_lamp = marked
        && text.chars().any(char::is_alphanumeric)
        && shared.asked.as_ref().is_some_and(|asked| asked(request));
    // `PAI_SHORT_REPLIES_CARRY` (#8772): in a conversation going on, a sound
    // with a word in it is judged as a line, the lamp's last words a question
    // or not.
    let began_us = said.lock().map_or(0, |said| said.0);
    let until_us = shared.said_until_us.load(Ordering::Relaxed);
    let in_the_window =
        until_us > 0 && began_us.saturating_sub(until_us) <= crate::follows_on::WITHIN_US;
    let carried_sound = marked
        && !asked_by_the_lamp
        && text.chars().any(char::is_alphanumeric)
        && in_the_window
        && shared
            .sound_carries
            .as_ref()
            .is_some_and(|going_on| going_on(request));
    // So too the answer a prepared write's read-back asked for, whatever it
    // says: the model judges it (`services::answer_awaited`).
    let answer_awaited = marked && crate::services::answer_awaited(&text);
    // And a whole plain yes or no while an agent task's read-back waits for
    // its yes (#7027, `agent_tasks::awaits_yes`): taken in code below, never
    // held as a short sound. Any other short sound is judged as before.
    let task_answer = marked
        && !answer_awaited
        && crate::agent_tasks::awaits_yes(Instant::now())
        && (crate::services::plain_yes(&text) || crate::services::plain_no(&text));
    // And a sound with a word in it while the lamp waits for a yes or no of
    // its own asking ([`a_yes_held`]: a keep, a forget, a setup save, a
    // rename, a skill's or a task's yes, a write's send): the person's reply
    // to the lamp, whatever its length (#7698: on lamp-06c1 on 18 Nov the
    // reply to the lamp's read-back was held so). The rule judges it.
    let yes_held = marked
        && !(asked_by_the_lamp || answer_awaited || task_answer)
        && text.chars().any(char::is_alphanumeric)
        && a_yes_held();
    // `PAI_SIMPLE_CALL` (#8892, Reviewer-three's P2): a short sound with a
    // word in it, including a hesitation, is judged by the one rule
    // (`worker::Heeding::simple_verdict`), whose window runs from the end of
    // the lamp's last words to the line's own start, and whose call carries
    // 15 s: never the thread's 45 s (`sound_carries`), counted from its first
    // stored answer, which a long answer or a late transcript outlasts.
    let simple_judges = marked && shared.simple_call && text.chars().any(char::is_alphanumeric);
    let answers = asked_by_the_lamp
        || carried_sound
        || answer_awaited
        || task_answer
        || yes_held
        || simple_judges;
    if carried_sound {
        eprintln!(
            "pai-voice second: request {request}: a short sound with a word in it, in a conversation going on: judged as a line (PAI_SHORT_REPLIES_CARRY)"
        );
    } else if asked_by_the_lamp {
        eprintln!(
            "pai-voice second: request {request}: a short sound with a word in it, right after the lamp's own question, in a conversation going on: judged as a line"
        );
    } else if answer_awaited {
        eprintln!(
            "pai-voice second: request {request}: a short sound that is the answer a waiting write's read-back asked for: judged as a line"
        );
    } else if task_answer {
        eprintln!(
            "pai-voice second: request {request}: a short sound that is a plain yes or no to a task read back and waiting: judged as a line (#7027)"
        );
    } else if yes_held {
        eprintln!(
            "pai-voice second: request {request}: a short sound with a word in it while the lamp waits for a yes or no of its own asking: judged as a line (#7698)"
        );
    } else if simple_judges {
        eprintln!(
            "pai-voice second: request {request}: a short sound with a word in it: judged by the one rule (PAI_SIMPLE_CALL)"
        );
    }
    let held = marked && !answers;
    if held && !empty {
        eprintln!(
            "pai-voice second: request {request}: its answer is held back: a short sound, and nothing shows it was said to the lamp: not heard as a short word (this route has no ears or eyes)"
        );
    }
    // The lamp's own words heard back (`PAI_SECOND_OWN_ECHO`, #2997): held
    // as its echo when mostly its own; taken out at the line's start or end
    // when fewer, before the model is sent it. Judged before the rule.
    // While a made skill's writes wait for the yes (#6066), a line of only
    // the lamp's own words in their echo tail is held, switch or not, even
    // in the private room: the say-back heard back is never the yes. So too
    // while a made skill's clash waits for the person's choice (Heron's P2
    // on #6614): its question heard back never replaces a skill.
    let awaited = {
        let now = std::time::Instant::now();
        // Both asked, so an expired clash is let go here.
        let yes = crate::skill_write_yes::awaited(now);
        crate::made_clash::awaited(now) || yes
    };
    let yes_echo = (!empty && !held && awaited)
        .then(|| own_yes_echo_of(&shared, request, &text, &said, &marks))
        .flatten();
    let echo = if let Some(line) = yes_echo {
        crate::skill_write_yes::echo_held(request);
        crate::made_clash::echo_held(request);
        own_echo::Echo::Held(line)
    } else if shared.own_echo && !empty && !held {
        own_echo_of(&shared, request, &text, &said, &marks)
    } else {
        own_echo::Echo::Answered(None)
    };
    // The walk's "try a skill": keep a mixed line's blue command whole
    // when Stripped leaves the person's own words (#8871, run 17: "Hang
    // on. Turn blue." lost its command). Held has no residual person words
    // and must never gain tool or completion authority from this exemption.
    let echo = match echo {
        own_echo::Echo::Stripped(..) if crate::onboarding::walk_v2::try_words(&text) => {
            eprintln!(
                "pai-voice second: request {request}: holds the walk's try words: kept whole, not taken as the lamp's echo"
            );
            own_echo::Echo::Answered(None)
        }
        echo => echo,
    };
    let echoed = match echo {
        own_echo::Echo::Answered(line) => {
            if let Some(line) = line {
                eprintln!("{line}");
            }
            false
        }
        own_echo::Echo::Held(line) => {
            eprintln!("{line}");
            // Not the person's line: a write waiting for its "send" does not
            // count it (lamp-29e7, 9 Nov: the read-back's "go ahead and send
            // it" heard back dropped the write before the owner's "send").
            if let Ok(mut thread) = crate::thread::THREAD.lock() {
                thread.own_echo_held(request);
            }
            true
        }
        own_echo::Echo::Stripped(_, line) => {
            eprintln!("{line}");
            false
        }
    };
    // A line begun over the lamp's voice or within its tail, with any of
    // its words, may be its own words heard back however short ("Yes.",
    // "Send it."): a waiting write's send on it needs the asker's voice
    // (`services::Turn::in_echo_tail`, Thirteen's option 1 on #6009),
    // whether or not `PAI_SECOND_OWN_ECHO` is on.
    let in_echo_tail =
        !empty && !held && !echoed && in_echo_tail_of(&shared, request, &text, &said, &marks);
    if in_echo_tail {
        crate::services::line_in_echo_tail(request);
    }
    // Begun clear of the lamp's voice and its words' tail: only such a line's
    // plain yes to a task read back is taken in code (#7027), never one that
    // may be the lamp's own words heard back.
    let began_clear = !marks.over_the_lamps_voice && !in_echo_tail;
    // `PAI_CARE_LINE` (#7689): words of self-harm are never held by the
    // said-to-me rule (the first builder's P2 on #7752): they are answered,
    // and the care line follows, whoever said them.
    let care_caught = !empty && !held && !echoed && harm_said(&shared, &text);
    // What the line was is `pai-call`'s to say, from the words told above
    // (contract 0.114): the turn waits for it, and nothing here judges.
    // Words of self-harm are answered whatever it says, so they wait for
    // nothing.
    let judged = match &shared.settled {
        Some(settled) if !echoed && !care_caught => settled.of(request).await,
        _ => None,
    };
    let kind = judged.as_ref().and_then(|verdict| verdict.kind);
    let stop_judged = kind == Some(pai_msgs::CallKind::Stop);
    // A stop or a pause: what it cut short is let go, not said in its place.
    let asked_quiet = |words: &str| {
        if settles {
            stop_judged || kind == Some(pai_msgs::CallKind::Pause)
        } else {
            says_stop(words)
        }
    };
    // Words of self-harm wait for no older line either.
    if settles && (care_caught || asked_quiet(&text)) {
        shared.overtaken.let_go(request);
    }
    // The rule judges this very line (`carried_past_silent_undone`).
    let heed_ran = shared.heed.is_some() && !echoed && !empty && !held && !care_caught;
    // `PAI_NAME_WORDS`: a line only the second read of its wake segment
    // decides waits for one that is out, at most `name_rule::SEGMENT_WAIT`
    // from when it was sent. Sure by its score, or its own words opening
    // with the call or with "OK Lamp", it waits for nothing.
    if heed_ran
        && !settles
        && let Some(rule) = &shared.name_rule
    {
        let own = said.lock().map_or(0, |said| said.0);
        let began = match &name_of {
            Some(name) if name.said_from != 0 && own != 0 => own.min(name.said_from),
            _ => own,
        };
        rule.settle(request, began).await;
    }
    let mut heeded = match &shared.heed {
        _ if echoed => Some(OWN_ECHO_HELD),
        _ if care_caught => None,
        Some(heed) if !empty && !held => {
            let window = said.lock().map_or((0, 0), |said| *said);
            // Said by the name just before: its window begins with the
            // name's line, so the name heard there is this line's, as for
            // a heard name.
            let own = window;
            let window = match &name_of {
                Some(name) if name.said_from != 0 && window.0 != 0 => {
                    (window.0.min(name.said_from), window.1)
                }
                _ => window,
            };
            // The soft lead counts only for a window that begins with the
            // line's own first sound (#4226).
            let lead_us = if window.0 == own.0 {
                marks.soft_lead_us.load(Ordering::Acquire)
            } else {
                0
            };
            // A reply to a yes or no the lamp waits for is said to it
            // (`PAI_SAID_TO_ME`, #7442).
            crate::said_to_me::awaiting_yes(a_yes_held(), || {
                let judged: &str = if judged_by_own { &own_words } else { &text };
                heed(request, window, judged, continues_from, lead_us)
            })
        }
        _ => None,
    };
    // `PAI_NAME_ALONE_LOOKS` with `PAI_SIMPLE_CALL`: a line said by a
    // called name is that call's while the switch holds such names with the
    // look by day (a call superseded before its words came back counts too).
    // The held name
    // is never let out, so the rule's carry after a call (`called_at`) never
    // starts, and the question would be held as no call (Finn, 10 Dec,
    // scene B: 30 of 40 calls not answered against 13 without the switch,
    // #9941 + #10037 on 19145).
    if heeded == Some(SIMPLE_HELD)
        && shared.name_alone_looks
        && name_of.as_ref().is_some_and(|name| name.called)
        && name_alone_held(&shared).is_some()
    {
        eprintln!(
            "pai-voice second: request {request}: said by a called name held with the look: the call's line, let out (PAI_NAME_ALONE_LOOKS)"
        );
        heeded = None;
    }
    // Not joined to it (on a lamp the join of one person's two lines is
    // seldom shown: Finn, Nova and Alex, 10 Dec, 0-4 carried per block, with
    // or without the switch): the line after a called name held with the
    // look, within the call's carry, is still the call's, as after a call
    // answered and let out (Alex, 10 Dec, scene B: 5 of 40 answered with
    // the switch against 26 without).
    if heeded == Some(SIMPLE_HELD)
        && shared.name_alone_looks
        && name_of.is_none()
        && shared
            .held_call
            .lock()
            .ok()
            .and_then(|at| *at)
            .is_some_and(|(at, wait_end_us)| {
                // From the line's first sound, as the rule's carry after a
                // call (`after_the_call`), since its Start comes 0.3-3 s
                // later; from its Start only when no sound is known.
                let first = said.lock().map_or(0, |said| said.0);
                if first != 0 && wait_end_us != u64::MAX {
                    first.saturating_sub(wait_end_us)
                        <= u64::try_from(
                            crate::second_provider::worker::CALL_CARRIES_FOR.as_micros(),
                        )
                        .unwrap_or(u64::MAX)
                } else {
                    begun_at.saturating_duration_since(at)
                        <= crate::second_provider::worker::CALL_CARRIES_FOR
                }
            })
    {
        eprintln!(
            "pai-voice second: request {request}: after a called name held with the look, within the call's carry: the call's line, let out (PAI_NAME_ALONE_LOOKS)"
        );
        heeded = None;
    }
    // Let chain tests interrupt a turn after transcription but before its verdict.
    #[cfg(test)]
    if heeded == Some(TEST_PENDING_VERDICT) {
        tokio::time::sleep(Duration::from_secs(2)).await;
        heeded = None;
    }
    // Carried with a silent face in view (`PAI_CONVERSATION_CARRIES_PAST_SILENT`):
    // the rule has now heard this line's own voice against the
    // conversation's. Another voice shown, or the rule never heard this
    // line, and it is the room's after all, before anything is told or kept
    // with it.
    // A line with no words of its own whose only reason is that the rule
    // never heard it waits for the words it may answer in its place: those
    // keep the scope their own line settled (below, lamp-0c4e, 10 Nov).
    let mut unheard_empty: Option<&'static str> = None;
    if carried_past_silent
        && let (Some(lease), Some(another)) = (scope.as_ref(), shared.past_silent.as_ref())
        && let Some(why) = carried_past_silent_undone(shared.heed.is_some(), heed_ran, another)
    {
        if empty && !another() {
            unheard_empty = Some("PAI_CONVERSATION_CARRIES_PAST_SILENT");
        } else {
            lease.narrow_to_room();
            eprintln!(
                "pai-voice second: request {request}: carried, then {why}: told and kept as the room's (PAI_CONVERSATION_CARRIES_PAST_SILENT)"
            );
        }
    }
    // `PAI_PERSON_SCOPE_ONE_FACE`: a line whose keep was theirs by their
    // face alone in view, whose own judging showed another person (another
    // voice, or two faces seen speaking it), keeps nothing for them after
    // all, before the model is asked: the room's, keeps and all. So too a
    // line whose hits fell back to the face in view (`PAI_SECOND_MEMORY_HITS`):
    // the narrow takes the fallback back (Heron's P2 on #5272).
    // And a line named by the one-face count (`PAI_SECOND_NAME_ONE_FACE`):
    // the narrow takes the name back too.
    // Another voice heard as it was judged: a line named to open their
    // conversation opens none (Thirteen's P1 on #5448).
    if opens_conversation
        && !no_other_voice_shown(&shared)
        && let Some(scope) = scope.as_ref()
        && scope.named_for_conversation().is_some()
    {
        scope.drop_conversation_name();
        eprintln!(
            "pai-voice second: request {request}: another voice in the conversation, heard as it was judged: it opens no conversation of the named person's"
        );
    }
    // A carried line read as its person's (`PAI_CONVERSATION_CARRIED_MEMORY`)
    // the rule never judged (held, empty, its own echo, or no rule): whether
    // another voice said it is unknown, so it is the room's after all, keeps
    // and all (Jarvis's P2 on #5842: fail closed unless a voice check ran on
    // this very line). One with no words of its own waits for the words it
    // may answer in its place (`unheard_empty`).
    if carried_memory && !heed_ran && empty && scope.is_some() {
        unheard_empty.get_or_insert("PAI_CONVERSATION_CARRIED_MEMORY");
    } else if carried_memory
        && !heed_ran
        && let Some(scope) = scope.as_ref()
    {
        scope.narrow_to_room();
        eprintln!(
            "pai-voice second: request {request}: carried, then the rule never heard its voice: told and kept as the room's (PAI_CONVERSATION_CARRIED_MEMORY)"
        );
    }
    // So too a carried line read as its person's
    // (`PAI_CONVERSATION_CARRIED_MEMORY`) another voice shows in.
    // Never the session person's line (`PAI_SESSION_PERSON`): only a face
    // not theirs seen speaking it takes it to the room (the memory owner,
    // 23 Nov).
    if (one_face || named_by_one_face || carried_memory)
        && !session_theirs
        && another_voice_heard(shared.one_face.as_deref())
        && let Some(scope) = scope.as_ref()
        && (scope.by_one_face()
            || scope.hits_by_face().is_some()
            || scope.named_by_one_face_for_reply().is_some())
    {
        scope.narrow_to_room();
        eprintln!(
            "pai-voice second: request {request}: another voice in the conversation, heard as it was judged: its keep, hits and name are the room's too (PAI_PERSON_SCOPE_ONE_FACE)"
        );
        // Read as theirs until now (`PAI_PERSON_SCOPE_ONE_FACE_READS`):
        // the chat begun on its early words was told as theirs.
    }
    // Read as its carried person's, every check on its own voice done: its
    // words are theirs so, for a held line that answers them in its place
    // once they are cut short (`memory_scope::SaidAs::ReadCarried`). A
    // narrow after this takes the mark off.
    if carried_memory
        && unheard_empty.is_none()
        && let Some(lease) = scope.as_ref()
        && lease.reads_carried()
        && let Some(person) = lease
            .scope()
            .and_then(crate::memory_scope::ScopeSnapshot::person)
    {
        crate::memory_scope::mark_said_line(
            request,
            Some((person, crate::memory_scope::SaidAs::ReadCarried)),
        );
    }
    // A stop said over the lamp's own answer (#3985: on lamp-29e7 "Stop"
    // heard as "Stop them." was asked of the model, which said "Stop who?",
    // then "Stop telling story." got "I wasn't telling a story"). The cut-in
    // already stopped the answer; this line is answered here, in the route's
    // voice, and kept in the thread as the lamp's, so the next turn sees the
    // story, the stop and that the lamp stopped. Never carried words.
    // Judged after the echo, held and heed verdicts, so the lamp's own
    // "Stop it!" heard back, or desk talk not for it, is never answered
    // (the Reviewer-lead's P2 on #4004).
    // Or just after the answer ended (Sixth's item 6 on #4710): a stop
    // always gets the same short line.
    // Never a stop that names the agent's work ("Stop that task.") while
    // the model can stop it: with `stop_agent_task` offered
    // (`PAI_TASKS_STOP` or `PAI_TASKS_NOW`) and work handed over that may be going
    // (`agent_tasks::work_handed`, memory only, no I/O), the model hears it
    // and stops it (`spoken_stop::names_agent_work`). Otherwise it is a
    // stop as any (the Reviewer-lead's P2 on #8996): the line, the close,
    // the agent ask forgotten.
    let just_after = !marks.over_the_lamps_voice
        && crate::spoken_stop::just_after(
            said.lock().map_or(0, |said| said.0),
            shared.said_until_us.load(Ordering::Relaxed),
        );
    // Said again to a lamp already quiet from the last stop (the product
    // owner's session, 23 Dec: 11 s after one, answered as a follow-up).
    let stopped_again = !marks.over_the_lamps_voice
        && crate::spoken_stop::said_again(
            said.lock().map_or(0, |said| said.0),
            shared.said_until_us.load(Ordering::Relaxed),
            shared.stopped_until_us.load(Ordering::Relaxed),
        );
    // A stop heard while the lamp is quiet, with a skill run the voice asked
    // under way (#8475): a stop only when said to the lamp
    // (`made_run::quiet_stop_said_to_lamp`: a short stop line on its own,
    // or one named or said facing it, never a "stop" inside a longer
    // sentence), and then answered as a spoken stop is, the run taken as
    // stopped here and its stop asked by the coordinator (`StopAnswered`).
    // #9697: a held bare stop must still cancel the run in the first
    // three seconds after speech. Keep the echo check in that interval
    // and leave longer requests (including agent tasks) to the usual rule.
    let could_be_echo = || {
        shared
            .lamp_said
            .lock()
            .is_ok_and(|said| crate::spoken_stop::could_be_echo(&text, &said.1))
    };
    let caller_hold = matches!(heeded, Some(SIMPLE_HELD));
    let run_stopped = if settles {
        (stop_judged && !marks.over_the_lamps_voice)
            .then(|| crate::made_run::run_stopped(Instant::now()))
            .flatten()
    } else if !marks.over_the_lamps_voice
        && !echoed
        && !went_on
        && !empty
        && (!just_after
            || (caller_hold && crate::wait_words::only_a_stop(&text) && !could_be_echo()))
    {
        crate::made_run::quiet_stop_taken(
            &text,
            name_of.is_some() || heard_at.is_some() || name_at_start(&text),
            heed_ran && heeded.is_none(),
            Instant::now(),
        )
    } else {
        None
    };
    let quiet_run_stop = run_stopped
        .inspect(|skill| {
            eprintln!(
                "pai-voice second: request {request}: a stop said to the lamp while it is quiet, the run of {skill} under way: it ends the run (#8475)"
            );
        })
        .is_some();
    // The request whose answer the line cut or followed (#7912).
    let over = shared.lamp_said.lock().map_or(0, |said| said.0);
    // A cut reply includes skill sounds and rings. Only a bare stop
    // bypasses a caller hold here, never an idle follow-up or a new ask.
    // One `pai-call` judged a pause is no stop: the mind holds its answer, and
    // nothing is said back.
    let playback_stop = marks.over_the_lamps_voice
        && caller_hold
        && crate::wait_words::only_a_stop(&text)
        && !crate::pause_in::just_judged(pai_bus::monotonic_us());
    if stop_judged
        || (!settles
        && shared.spoken_stop_ends
        && !echoed
        && !held
        && !went_on
        && (playback_stop
            || (heeded.is_none()
                && (marks.over_the_lamps_voice || just_after || stopped_again)
                && crate::spoken_stop::is_stop_request(&text)))
        // A take-back with more in it over the make's own answer ("Never
        // mind, make it blue.") is a change: the model is asked, its round
        // forced to make_skill (#7912, the Reviewer-lead's HOLD on #9405).
        && !crate::make_skill_local::more_than_a_take_back(request, &text, over)
        && !(shared.task_stops
            && crate::agent_tasks::work_handed()
            && crate::spoken_stop::names_agent_work(&text))
        && !could_be_echo())
        || quiet_run_stop
    {
        // Said to the lamp, so told as answered.
        if let Some(told) = shared.verdicts.as_ref() {
            told(request, pai_msgs::TurnVerdict::Answered);
        }
        // A stop whose words decline the make under way ends it too, by
        // the model's no's path, and says so (#7912, First on #7570); a
        // bare stop ends the speech only.
        let (own, line) = if !quiet_run_stop
            && crate::make_skill_local::declined_over_speech(request, &text, scope.as_ref(), over)
        {
            (
                pai_msgs::OwnLine::MakeLetGo,
                crate::make_skill_local::WONT_MAKE_LINE,
            )
        } else {
            (pai_msgs::OwnLine::Stopped, crate::spoken_stop::LINE)
        };
        // A stop that ends the lamp's own speech says nothing: the quiet is
        // its answer (the product owner's session, 23 Dec). A run stopped
        // while the lamp is quiet is still told, as nothing else shows it,
        // and so is a make let go.
        let silent = !quiet_run_stop && line == crate::spoken_stop::LINE;
        // In the owner's language, as its other fixed lines (#4473).
        eprintln!(
            "pai-voice second: request {request}: a stop said {}: {}, the model not asked ({})",
            if quiet_run_stop {
                "to the lamp while a run is under way"
            } else if just_after {
                "just after the lamp's answer"
            } else if stopped_again {
                "again, the lamp quiet since the last"
            } else {
                "over the lamp's answer"
            },
            if silent {
                "nothing said".to_owned()
            } else {
                format!("answered \"{}\"", shared.fixed(line))
            },
            if quiet_run_stop {
                "#8475"
            } else {
                "PAI_SPOKEN_STOP_ENDS"
            }
        );
        // The person stopped the lamp: the conversation is over, as after
        // the button's Stop or a computer's `turn.end`. The line stays in the
        // thread but keeps none going, so a room line said next needs a name,
        // a turn or a tap (the local leader, 4 Nov: else it started a fresh
        // 45 s of conversation).
        // Its own exchange is covered however late the line is written.
        crate::thread::close_now(Some(request));
        // A reminder's ring this line cut is held, not rung once more.
        let _ = shared.emit(ProviderOutput::StopAnswered { request }).await;
        // `PAI_SIMPLE_CALL`: the rule hears of the stop as of a hand's, at
        // the stop, and the stop's own line counts from it.
        shared.stop_said();
        if silent {
            shared.stopped_until_us.store(
                shared.said_until_us.load(Ordering::Relaxed),
                Ordering::Relaxed,
            );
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
        say_fixed(
            &shared,
            request,
            (own, line),
            if quiet_run_stop {
                "#8475"
            } else {
                "PAI_SPOKEN_STOP_ENDS"
            },
        )
        .await;
        return;
    }
    // Only the lamp's name, answered as a call, while the lamp is asleep
    // for the night and rests through sounds (`PAI_REST_THROUGH_SOUNDS`,
    // #4285): held back, so the name only stirs it, and a TV's "Lamp." or a
    // name with nobody going on never wakes it. A line that goes on from
    // the name is said by it and answered as before, and wakes it.
    if heeded.is_none()
        && !echoed
        && !held
        && !empty
        && (called || name_alone(&text))
        && let Some(why) = name_alone_held(&shared)
    {
        heeded = Some(why);
    }
    // A held echo's journal line, with its counts, is said above.
    if let Some(why) = heeded.filter(|_| !echoed) {
        eprintln!("pai-voice second: request {request}: its answer is held back: {why}");
    }
    // Words cut short by this line: answered in its place if it is held,
    // dropped if it is answered itself (#1712).
    let carried = shared
        .cut
        .lock()
        .ok()
        .and_then(|mut cut| cut.take())
        .filter(|carried| carried.request < request && carried.at.elapsed() <= CARRY_WITHIN)
        // A stop or "never mind" withdraws them: never asked again, in its
        // place or joined to it.
        .filter(|carried| {
            let stop = asked_quiet(&text);
            if stop {
                eprintln!(
                    "pai-voice second: request {}'s words, cut short, are let go: request {request} says stop or never mind",
                    carried.request
                );
            }
            !stop
        })
        // Talk between people (`PAI_NAME_SAID_TO_A_PERSON=on`, #3945):
        // never answered in a held line's place.
        .filter(|carried| {
            let in_its_place = empty || held || heeded.is_some();
            let to_a_person = cut_said_to_a_person(
                shared.cut_to_a_person && in_its_place,
                &carried.text(),
                &text,
            );
            if let Some(word) = to_a_person {
                // Never played, so never the lamp's words (Sixth on #4507).
                let unsaid = unsay_pieces(&shared, request, carried).unwrap_or(0);
                eprintln!(
                    "pai-voice second: request {}'s words, cut short, are let go: they or request {request} open with {word:?}, said to a person; their unplayed answers are not kept as the lamp's words ({unsaid} requests, PAI_NAME_SAID_TO_A_PERSON)",
                    carried.request
                );
            }
            to_a_person.is_none()
        });
    // A line with no words of its own, carried, that the rule never heard
    // (above): it asks nothing of its own, so it adds no doubt to whose
    // words it answers in its place. Words cut short whose every part was
    // settled as the person it is carried for (`said_saying`) are answered
    // in that scope, theirs as their own line was; any other, or none, and
    // it is the room's, as before (lamp-0c4e, 10 Nov, requests 238 and 239:
    // a carried ask read with 3 hits, cut by a 0-word line, was answered
    // as the room's: "nothing in my memory says that"). A later narrow
    // still makes it the room's.
    if let Some(switch) = unheard_empty
        && let Some(lease) = scope.as_ref()
        // Narrowed since by a real sign (another voice): the room's already.
        && lease.scope().is_some_and(|scope| scope.person().is_some())
    {
        let theirs = carried
            .as_ref()
            .and_then(|carried| said_saying(&carried.parts).map(|person| (carried, person)))
            .filter(|(_, person)| {
                lease.carried_for() == Some(person.as_str())
                    && lease
                        .scope()
                        .is_some_and(|scope| scope.person() == Some(person.as_str()))
            });
        if let Some((carried, _)) = theirs {
            eprintln!(
                "pai-voice second: request {request}: carried, no words of its own: request {}'s words, cut short, keep the scope they were settled in, the person's ({switch})",
                carried.request
            );
        } else {
            lease.narrow_to_room();
            eprintln!(
                "pai-voice second: request {request}: carried, then the rule never heard its voice: told and kept as the room's ({switch})"
            );
        }
    }
    // The turn's verdict, as the journal says it above (#1155): only for a
    // turn something judged, and never for one with nothing heard.
    if let Some(told) = shared.verdicts.as_ref().filter(|_| !empty) {
        if held || heeded.is_some() {
            told(request, pai_msgs::TurnVerdict::HeldBack);
        } else if shared.heed.is_some() || marked {
            told(request, pai_msgs::TurnVerdict::Answered);
        }
    }
    if empty || held || heeded.is_some() || agent_words.trim().is_empty() {
        // Not asked itself, whatever begins from here on.
        shared.overtaken.not_asked(request);
        // A line called before this one began, and never asked, is asked in
        // its place ([`overtaken`]).
        if settles && let Some(line) = asked_in_its_place(&shared, request).await {
            ask_mind(&shared, (request, scope), line.words, times, line.harm).await;
            return;
        }
        if let Ok(mut last) = shared.held_last.lock() {
            *last = Some(request);
        }
        // Left unanswered: a line held by the rule is not talk, nor are no
        // words at all, which are a sound (as a short sound already is).
        room(|room| {
            if empty {
                room.ended_as_sound(request, monotonic_us());
            }
            room.unanswered(request, monotonic_us());
        });
        // How much of it was speech, for telling a person's lost words from a
        // room sound or the lamp's own echo (#12464, 24 Dec 05:01: a person's
        // came back with none, and the lamp said the rest of its answer).
        if empty && marks.over_the_lamps_voice {
            eprintln!(
                "pai-voice second: request {request}: no words came back from a line over the lamp's voice, voiced {} ms",
                shared.voiced_ms(request)
            );
        }
        // A line not answered (no words, or words held back as not said to
        // the lamp) that began before the agent's answer to the line just
        // before it was heard: the answer, read on past this line's start,
        // is said in its place once this line is judged, never asked again
        // (the main test lamp, 21 Dec: 11 of 74 answers dropped for a line
        // of room sound; pass 29's "look", 250 dropping 249, held with
        // words: Scholes's P2-a on #12151). Only a line the voice answers
        // replaces it, and a stop or a never mind lets it go. A line with no
        // words that has words on the way (begun over the lamp's voice: a
        // person may be trying to cut in) lets it go too. Words heard before
        // a final that came back empty, and thrown away there (#6840), are
        // no answer: the line is not answered, and says it (the main test
        // lamp, 22 Dec 02:06: request 611's answer dropped by request 612,
        // its words on the way thrown away, and the journal said nothing).
        let says_kept = if empty {
            heeded.is_none() && on_the_way.is_none() && !asked_quiet("")
        } else {
            // Its words end an answer it cut in its middle.
            !asked_quiet(&text) && !kept_round::is_the_rest(&shared, request)
        };
        if says_kept {
            // A sound with no words that cut the agent's answer in its middle
            // is the agent's to answer: it is told how much was heard, and
            // goes on, asks, or stays quiet (`mind/hear`, contract 0.110).
            if empty
                && line_words.is_none()
                && let Some(of) = kept_round::cut_in_part(&shared, request)
            {
                eprintln!(
                    "pai-voice second: request {request}: a line with no words cut request {of}'s answer from the agent: the agent is asked what is said now"
                );
                agent_reply::answer(
                    &shared,
                    (request, scope),
                    String::new(),
                    Asker::Spoken,
                    times,
                )
                .await;
                return;
            }
            match kept_round::take_answer(&shared, request) {
                Ok(kept) => {
                    if agent_reply::say_kept(&shared, request, kept).await {
                        return;
                    }
                }
                Err(why) if why != kept_round::NONE_KEPT => eprintln!(
                    "pai-voice second: request {request}: no kept answer of the agent's is said for it: {why}"
                ),
                Err(_) => {}
            }
        } else if let Ok(mut kept) = shared.kept_answer.lock()
            && let Some(kept) = kept.take_if(|kept| kept.request() < request)
        {
            eprintln!(
                "pai-voice second: request {request}: request {}'s kept answer from the agent is let go: this line said stop, or had words on the way",
                kept.request()
            );
        }
        // A held agent turn neither runs a local tool nor replays a
        // previous request. Replaying could perform the same action twice.
        // But a line with no words that cut a line the mind said of its
        // own (`voice/say`), of which it is told no such cut, or an
        // answer no longer kept, has the rest of it said (#11514).
        if empty
            && heeded.is_none()
            && on_the_way.is_none()
            && line_words.is_none()
            && !asked_quiet("")
            && let (Some(cut), Some(rest)) = (marks.cut_of, marks.rest_of_cut.clone())
        {
            say_rest_in_place(&shared, request, cut, rest).await;
            return;
        }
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
    // Past ordinary admission, echo, rest and stop handling. A bare
    // call is answered in place above. No model, service note or tool
    // gets the pending details. Real carried words keep their own path.
    if acknowledge_call && carried.is_none() {
        let line = (pai_msgs::OwnLine::CallAnswered, CALL_ACK);
        say_fixed(&shared, request, line, "#10573").await;
        return;
    }
    // `PAI_SHORT_LINE_TEXT` (#9784): only a line that is answered, past
    // every hold above (the stir's, its own echo, not for the lamp), and not
    // one held as the name alone, journals its heard words.
    if !name_waits
        && shared.short_line_text
        && let Some(heard) = short_line_text(&text)
    {
        eprintln!(
            "pai-voice second: request {request}: a short line is answered: heard {heard:?}, called {called}, said by a name {}, whole {} (PAI_SHORT_LINE_TEXT)",
            name_of.is_some(),
            whole_already(&text)
        );
        #[cfg(test)]
        SHORT_LINES_JOURNALED.with(|journaled| journaled.borrow_mut().push(heard.clone()));
    }
    // This route's speech checks are necessary but do not prove capture was
    // outside playback. Join the coordinator's exact original read span too.
    let setup_capture = setup_words.as_ref().and_then(|_| {
        marks
            .setup_input
            .lock()
            .ok()
            .and_then(|proof| *proof)
            .filter(|capture| {
                turn.captured
                    && began_clear
                    && said
                        .lock()
                        .is_ok_and(|said| *said == (capture.first_read_us, capture.last_read_us))
                    && setup_authorized(&shared, turn)
            })
    });
    if let (Some(capture), Some(setup_words)) = (setup_capture, setup_words) {
        turn.setup_words = Some(setup_words_digest(&setup_words));
        if !shared
            .emit(ProviderOutput::PersonTranscript {
                request,
                privacy_generation: turn.privacy_generation,
                capture,
                text: setup_words,
            })
            .await
        {
            return;
        }
    }
    // A Parakeet line answered was called: Nova reads it again, whole, before it is.
    let again = match keep_sound {
        true => reread(&shared, request, &kept_sound, kept_from_us).await,
        false => None,
    };
    if again.is_some() {
        crate::hearing::read_whole(request);
    }
    let words = again.unwrap_or(agent_words);
    // Words of self-harm in either reading.
    let harm = care_caught || harm_said(&shared, &words);
    // And the lines called before it that were never asked, beside it
    // ([`overtaken`]).
    if settles {
        // Read again, and kept while the older ones are waited for: overtaken
        // meanwhile, the next line's turn asks them all.
        shared.overtaken.read_again(request, &words, harm);
        let older = shared.overtaken.take(request).await;
        if !shared.overtaken.asked(request) {
            shared.overtaken.put_back(older);
            return;
        }
        for line in &older {
            eprintln!(
                "pai-voice second: request {request}: request {} was called and never asked: asked with this line",
                line.request
            );
        }
        shared.overtaken.ask_beside(request, older);
    }
    ask_mind(&shared, (request, scope), words, times, harm).await;
}

/// How long a listener kept for the next line is kept: a conversation's
/// lines come seconds apart, and after this the lamp keeps nothing open
/// (#1712, the first builder at 00:31: "at most a few minutes").
pub const KEPT_FOR: Duration = Duration::from_secs(180);

/// Whether a line's words are a stop, not a request going on: "never mind"
/// anywhere in them, or a stop word or pair of the stop words' one list
/// ([`crate::stop_words::stop_phrase`]: "Stop.", "Lamp, hold on.") in a
/// line of three words or fewer. The words it cut short are then let go,
/// held or let out (a reviewer's P2 on the join, 22 Oct).
fn says_stop(text: &str) -> bool {
    let words = crate::not_speech::plain_words(text);
    words
        .windows(2)
        .any(|pair| pair[0] == "never" && pair[1] == "mind")
        || words.iter().any(|word| word == "nevermind")
        || (words.len() <= 3 && crate::stop_words::stop_phrase(text))
}

/// The word said to a person ([`crate::attention::SAID_TO_A_PERSON`]) that
/// opens words `cut` short, or the line `held` that cut them, when `on`
/// (`PAI_NAME_SAID_TO_A_PERSON=on`): they are then let go, not answered in
/// the held line's place. Words that call the lamp ([`crate::attention::called`])
/// are said to it, whoever the held line after them was said to
/// (Reviewer-three on #4507: "Lamp, what time is it in London right now?"
/// cut by "Sir, what time is this?").
fn cut_said_to_a_person(on: bool, cut: &str, held: &str) -> Option<&'static str> {
    if !on {
        return None;
    }
    crate::attention::said_to_a_person_in_a_cut_line(cut).or_else(|| {
        if crate::attention::called(cut) {
            None
        } else {
            crate::attention::said_to_a_person(held)
        }
    })
}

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

/// What `same` says of whether one person said `before` and `request`, a
/// voice print still to come waited for until `bound`, then what is known
/// without it ([`Joined::Coming`]): for a join ([`joined_with_cut`]), a
/// chain's later-judged links ([`settled`]) and the lamp's name
/// ([`said_by_the_name`]).
async fn said_by_one(
    same: &SameSpeaker,
    (before, request): (u64, u64),
    bound: tokio::time::Instant,
) -> Joined {
    loop {
        match same(before, request) {
            Joined::Coming(without) if tokio::time::Instant::now() >= bound => {
                break match *without {
                    Joined::Not(why) => Joined::Not(format!(
                        "a voice print did not come in {} ms; {why}",
                        JOIN_WAIT.as_millis()
                    )),
                    without => without,
                };
            }
            Joined::Coming(_) => tokio::time::sleep(JOIN_POLL).await,
            said => break said,
        }
    }
}

/// The name `request` is said by (`PAI_SECOND_NAME_CARRIES`): `name`'s
/// words, once back (waited for up to its 2.5 s), and only when one person
/// said both ([`Engine::telling_one_speaker`]: one face seen speaking each,
/// the same voice, or no sign of a second person in a quiet room). `own`
/// is `request`'s window, for the rule to keep it before it is judged.
/// Not carried, `request` is judged as its own, and the name's words wait
/// where words cut short do: answered in its place if it is held.
async fn said_by_the_name(
    shared: &Shared,
    request: u64,
    name: NameWait,
    own: (u64, u64),
    wordless: bool,
) -> Option<SaidBy> {
    // Taken past its wait (`PAI_NAME_ALONE_LOOKS`): only a line whose first
    // sound began inside it.
    if name.late_until.is_some() && (own.0 == 0 || own.0 > name.until_us) {
        eprintln!(
            "pai-voice second: request {request}: begun after request {}'s held name's wait, its Start late: not carried (PAI_NAME_ALONE_LOOKS)",
            name.request
        );
        return None;
    }
    if name.late_until.is_some() {
        eprintln!(
            "pai-voice second: request {request}: begun inside request {}'s held name's wait, its Start late: carried (PAI_NAME_ALONE_LOOKS)",
            name.request
        );
    }
    let heard_before = name.heard;
    let mut came = None;
    let (words, called) = match name.words {
        NameWords::Known(said) => said,
        // A line with words of its own waits only the call's 2.5 s for them,
        // as before; a line with none, up to WORDS_OUT_FOR (#9697).
        NameWords::Coming(coming) => match tokio::time::timeout_at(
            name.words_late_after
                .filter(|_| !wordless)
                .unwrap_or(name.until),
            coming,
        )
        .await
        {
            Ok(Ok(Some((said, at)))) => {
                came = Some(at);
                said
            }
            _ => {
                eprintln!(
                    "pai-voice second: request {request}: request {}'s words did not come back in time: its name is not carried (PAI_SECOND_NAME_CARRIES)",
                    name.request
                );
                return None;
            }
        },
    };
    // Past the call's 2.5 s (#9697): its words go only to a line with no
    // words of its own, which then is the call's; nothing of a second
    // person's can be joined to them, so no sign of one speaker is asked.
    // A line with words of its own is judged here once it's over, so by when
    // it began and when the call's words came, never by now: "are you there?"
    // takes about 2.4 s, and was past the 2.5 s though it began at once
    // (lamp-dbda, 24 Dec, 07:26:43 and 07:38:24).
    let late = name.words_late_after.is_some_and(|late_after| {
        if wordless {
            tokio::time::Instant::now() > late_after
        } else {
            name.begun_late || came.is_some_and(|came| came > late_after)
        }
    });
    if late {
        if !wordless {
            eprintln!(
                "pai-voice second: request {request}: request {}'s words came, or this line began, past 2.5 s of its end, and this line has words of its own: not carried (#9697)",
                name.request
            );
            return None;
        }
        eprintln!(
            "pai-voice second: request {request}: no words of its own, it is request {}'s call, its words back past 2.5 s of its end (#9697)",
            name.request
        );
        return Some(SaidBy {
            said_from: name.said_from,
            heard: heard_before.clone().unwrap_or_else(|| words.clone()),
            words,
            called,
            put_in: false,
            late: true,
        });
    }
    let said = match &shared.one_speaker {
        Some((same, kept)) => {
            kept(request, own);
            said_by_one(
                same,
                (name.request, request),
                tokio::time::Instant::now() + JOIN_WAIT,
            )
            .await
        }
        None => Joined::Not(NOTHING_TELLS_ONE_SPEAKER.to_owned()),
    };
    // Not one person only for want of a sign, with no sign of a second
    // (`PAI_CALLED_NAME_JOINS`, below).
    let no_sign = said.for_want_of_a_sign();
    let why = match said {
        Joined::Same(why) => Ok(why.to_owned()),
        Joined::NoSecond(why) => Ok(why),
        Joined::Not(why) => Err(why),
        Joined::Coming(_) => Err("a voice print still to come past the wait".to_owned()),
    };
    match why {
        Ok(why) => {
            eprintln!(
                "pai-voice second: request {request} is said by the name of request {}: {why} (PAI_SECOND_NAME_CARRIES)",
                name.request
            );
            let put_in = shared.wordless_by_own_words
                && (name.put_in || (called && words.trim().is_empty()));
            // Still coming, its words are the speech to text's own.
            let heard = heard_before.unwrap_or_else(|| words.clone());
            Some(SaidBy {
                said_from: name.said_from,
                words,
                called,
                put_in,
                late: false,
                heard,
            })
        }
        Err(why) => {
            eprintln!(
                "pai-voice second: request {request} is not said by the name of request {}: {why}; it is judged as its own (PAI_SECOND_NAME_CARRIES)",
                name.request
            );
            // Asleep for the night, resting through sounds (#4285): the
            // name is not answered in the held line's place either, as the
            // name alone is not: that answer would wake the lamp for a line
            // not shown to be its caller's. By day, with
            // `PAI_NAME_ALONE_LOOKS`, a line did come after the name: the
            // look holds only a name nothing came after, so this one is
            // answered as without the switch (Seventh's ROW FAIL on Finn,
            // #9784, 10 Dec: a voice with no face seen, 6 of 40 answered).
            if (called || name_alone(&words)) && name_alone_held(shared) == Some(NIGHT_REST_HELD) {
                eprintln!(
                    "pai-voice second: request {}'s name is not answered in request {request}'s place: the lamp is asleep for the night (PAI_REST_THROUGH_SOUNDS)",
                    name.request
                );
                return None;
            }
            let asked = if name_first(&words) {
                words.clone()
            } else {
                called_words()
            };
            // A second speaker cannot make an unaddressed name a
            // standalone request. Keep the original call mark instead
            // of judging the saved name against a new time window.
            if shared.simple_call && !called {
                return None;
            }
            shared.let_out_by_the_rule(name.request);
            // `PAI_CALLED_NAME_JOINS` (#9784): the name's own line is a call,
            // and nothing tells this line apart from it: it is the call's
            // question, as the rule carries any line begun within 15 s of a
            // call let out, so it is said by the name rather than held, with
            // only "Yes?" answered in its place (Finn, 10 Dec, scene B).
            if shared.called_name_joins && shared.simple_call && no_sign {
                eprintln!(
                    "pai-voice second: request {request} is said by the name of request {}: its own line is a call and nothing shows a second person (PAI_CALLED_NAME_JOINS)",
                    name.request
                );
                let put_in = shared.wordless_by_own_words
                    && (name.put_in || (called && words.trim().is_empty()));
                return Some(SaidBy {
                    said_from: name.said_from,
                    heard: heard_before.clone().unwrap_or_else(|| words.clone()),
                    words,
                    called,
                    put_in,
                    late: false,
                });
            }
            if let Ok(mut cut) = shared.cut.lock()
                && cut.is_none()
            {
                *cut = Some(Carried::own(name.request, asked, name.request));
                if let Ok(mut refused) = shared.name_refused.lock() {
                    *refused = Some(name.request);
                }
            }
            None
        }
    }
}

/// Unsays `carried`'s pieces other than `request`, newest first: none of
/// their answers was played ([`Engine::unsaying_joined`]). How many, or
/// none without the unsaying.
fn unsay_pieces(shared: &Shared, request: u64, carried: &Carried) -> Option<usize> {
    let unsay = shared.unsay_joined.as_ref()?;
    let mut unsaid: Vec<u64> = carried
        .parts
        .iter()
        .map(|part| part.request)
        .chain([carried.request])
        .filter(|piece| *piece != request)
        .collect();
    unsaid.sort_unstable_by(|a, b| b.cmp(a));
    unsaid.dedup();
    for piece in &unsaid {
        unsay(*piece);
    }
    Some(unsaid.len())
}

/// Opens a listener for the next line under privacy `generation` and keeps
/// it, in place of any kept before, at most [`KEPT_FOR`]: a lamp nobody
/// talks to keeps nothing open ([`Engine::keeping_a_listener_ready`]). None
/// under the speech split, where the next line's model is not known until it
/// begins.
fn keep_a_listener(shared: &Arc<Shared>, generation: u64) {
    if shared.services.splits() {
        return;
    }
    let number = shared.spares.fetch_add(1, Ordering::Relaxed) + 1;
    if let Ok(mut spare) = shared.spare.lock()
        && let Some(old) = spare.replace(Kept {
            number,
            generation,
            opening: tokio::spawn(shared.services.listen()),
        })
    {
        old.opening.abort();
    }
    let expiring = Arc::downgrade(shared);
    tokio::spawn(async move {
        tokio::time::sleep(KEPT_FOR).await;
        if let Some(shared) = expiring.upgrade()
            && let Ok(mut spare) = shared.spare.lock()
            && spare.as_ref().is_some_and(|kept| kept.number == number)
            && let Some(kept) = spare.take()
        {
            kept.opening.abort();
        }
    });
}

/// A listener opening, or open, for the next line
/// ([`Engine::keeping_a_listener_ready`]): which one it is, the privacy
/// generation it was opened under, and its connection.
struct Kept {
    number: u64,
    generation: u64,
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

/// `words` as letters, digits and single spaces, lower case: what the early
/// and the final words are compared as.
/// How many of `heard`'s words are among `other`'s, each word as its letters
/// and digits in lower case ("It's" is "its"), so the count is never more
/// than the line's own words.
fn shared_words(heard: &str, other: &str) -> usize {
    let others: std::collections::HashSet<String> =
        other.split_whitespace().map(word_key).collect();
    heard
        .split_whitespace()
        .map(word_key)
        .filter(|word| !word.is_empty() && others.contains(word))
        .count()
}

/// A word as [`shared_words`] matches it: its letters and digits, lower case.
fn word_key(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The journal's count, never the words, of how many of a line's words were
/// in the line it cut short and in the lamp's latest answer so far (#1712,
/// the first builder at 03:48: on lamp-4ace one line said once became two
/// requests of 6 words each, the second begun with nothing played; the same
/// words again read as a replay, the lamp's own as an echo).
fn tell_whose_words(shared: &Shared, request: u64, heard: &str) {
    let cut = shared
        .cut
        .lock()
        .ok()
        .and_then(|cut| {
            cut.as_ref()
                .map(|carried| (carried.request, carried.text()))
        })
        .filter(|(of, _)| *of < request);
    let said = shared
        .lamp_said
        .lock()
        .ok()
        .map(|said| said.clone())
        .filter(|(of, said)| *of != 0 && *of < request && !said.trim().is_empty());
    if let Some(line) = whose_words(request, heard, cut, said) {
        eprintln!("{line}");
    }
}

/// Why a line held as the lamp's own echo is held ([`own_echo`]).
const OWN_ECHO_HELD: &str = "the lamp's own echo (PAI_SECOND_OWN_ECHO)";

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
        own_echo::Echo::Stripped(kept, _) if !crate::onboarding::walk_v2::try_words(heard) => kept,
        _ => heard.to_owned(),
    }
}

/// [`own_echo::in_tail_with_its_words`] for `request`'s words `heard`, as
/// [`own_echo_of`] reads the line and the lamp's latest answer.
fn in_echo_tail_of(
    shared: &Shared,
    request: u64,
    heard: &str,
    said: &Mutex<(u64, u64)>,
    marks: &Marks,
) -> bool {
    against_the_lamps_answer(
        shared,
        request,
        heard,
        said,
        marks,
        own_echo::in_tail_with_its_words,
    )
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

/// The journal's line for [`tell_whose_words`]: `request`'s words counted
/// against the line it cut short (`cut`) and the lamp's answer so far
/// (`said`), each with its request, counts only. None with no words, or
/// nothing to compare them with.
fn whose_words(
    request: u64,
    heard: &str,
    cut: Option<(u64, String)>,
    said: Option<(u64, String)>,
) -> Option<String> {
    let words = heard.split_whitespace().count();
    if words == 0 || cut.is_none() && said.is_none() {
        return None;
    }
    let cut = cut.map_or(String::new(), |(of, text)| {
        format!(
            ", {} in request {of}'s words it cut short",
            shared_words(heard, &text)
        )
    });
    let said = said.map_or(String::new(), |(of, text)| {
        format!(
            ", {} in the lamp's answer to request {of} so far",
            shared_words(heard, &text)
        )
    });
    Some(format!(
        "pai-voice second: request {request}: of its {words} words{cut}{said}"
    ))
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

/// The words speech to text had on the way for a line said over the lamp's
/// answer (`over`) whose final words (`text`) came back empty: `interim`,
/// the last of them that had any. None for a line with final words, or one
/// begun in the clear (#4938).
fn words_on_the_way(text: &str, interim: Option<String>, over: bool) -> Option<String> {
    interim.filter(|words| over && text.trim().is_empty() && !words.trim().is_empty())
}

/// The words speech to text had on the way for a line in the clear whose
/// final words (`text`) came back empty, while a read-back awaits its
/// answer (`awaited`: a services write's, [`crate::services::answer_awaited`],
/// a skill's yes, [`crate::skill_write_yes::answer_awaited`], or an agent
/// task's, [`crate::agent_tasks::awaits_yes`], #7027): `line`,
/// the whole line's words on the way ([`add_line_words`]), only when all of
/// them are a plain yes or no ([`crate::services::plain_yes`],
/// [`crate::services::plain_no`]). None otherwise, so nothing changes with
/// no answer awaited (#6840), and other words anywhere in the line keep it
/// from being an answer (Heron's P2 on #6992).
/// The score pai-name heard the lamp's name at, at the start of the line
/// `window` (from [`crate::attention::NAME_BEFORE_US`] before it began to
/// [`crate::attention::HEY_AT_THE_START_US`] after, the reach of "Hey Lamp"
/// at a line's start), when at least [`crate::called::LEAST_SCORE`]; none
/// for a line not begun clear of the lamp's own voice (`clear`), whose
/// hearing may be the lamp's own words, or with no hearings to read.
fn called_at_its_start(
    best: Option<&wordless_call::BestHeard>,
    window: (u64, u64),
    clear: bool,
) -> Option<f32> {
    let best = best.filter(|_| clear)?;
    best((window.0, window.0 + crate::attention::HEY_AT_THE_START_US))
        .filter(|score| *score >= crate::called::LEAST_SCORE)
}

fn answer_on_the_way(text: &str, line: Option<String>, awaited: bool) -> Option<String> {
    line.filter(|words| {
        awaited
            && text.trim().is_empty()
            && (crate::services::plain_yes(words) || crate::services::plain_no(words))
    })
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

/// The next of a listener's early words; never, once there are none.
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
    /// The lamp wrote it (a hello, a "Sorry?", a skill's say), or a look
    /// with `looking`; with `search`, a skill's search's own turn
    /// (`ProviderInput::Written`'s `search`); with `quoted`, an add-on's
    /// line, asked with no functions and running none (#2530 part 2); with
    /// `news`, a finished task's news (`ProviderInput::Written`'s `news`),
    /// whose first round waits [`WRITTEN_NEWS_BEGIN_WITHIN`] (#10162); with
    /// `moment`, a skill's own note marked so (#10683), framed as a moment
    /// and offered `stay_quiet`.
    Written {
        looking: bool,
        search: bool,
        quoted: bool,
        news: bool,
        moment: bool,
        /// A person's line typed on the lamp itself (`crate::typed_line`), not the lamp's:
        /// told to the mind as called for `typed`, and never one of the walk's fixed lines.
        typed: bool,
    },
}

/// A request's times for [`ProviderOutput::Stages`], from `from` (a spoken
/// request's line end as this route got it, a written one's start).
struct Times {
    from: Instant,
    stt_final_ready_us: Option<u64>,
    wire: Option<stage_clocks::Wire>,
    words: Option<u64>,
    cue: Option<u64>,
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
            cue: None,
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
            cue_ms: times.cue,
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

impl Shared {}

/// What a turn's journal line says of its tools
/// ([`Engine::noting_turn_tools`]): names and counts, never words.
#[derive(Default)]
struct TurnTools {
    /// Each function called in any round, by name, and how many times.
    calls: std::collections::BTreeMap<String, usize>,
    /// Whether the turn's words are kept for its exchange (#9211): with
    /// exchanges said and pai-peek in monitor mode when it began.
    words: bool,
    /// Round 1's person's line as sent, kept with [`TurnTools::words`].
    sent: Option<pai_msgs::ExchangeWords>,
    /// Each call in the order called, at most
    /// [`pai_msgs::EXCHANGE_MOST_CALLS`]: its id, and the call as the
    /// exchange says it, its words only with [`TurnTools::words`].
    called: Vec<(String, pai_msgs::ExchangeCall)>,
}

impl TurnTools {
    /// The turn's exchange (#9211): its calls, `reply` (the model's whole
    /// answer) and the line sent only with words kept, and its stages'
    /// times (`words`, `cue`, `chat`, `audio`, in ms).
    fn exchange(
        &self,
        request: u64,
        reply: Option<&str>,
        (words_ms, cue_ms, chat_first_ms, first_answer_audio_ms): (
            Option<u64>,
            Option<u64>,
            Option<u64>,
            Option<u64>,
        ),
    ) -> pai_msgs::VoiceExchange {
        pai_msgs::VoiceExchange {
            request,
            calls: self.called.iter().map(|(_, call)| call.clone()).collect(),
            words_ms,
            cue_ms,
            chat_first_ms,
            first_answer_audio_ms,
            sent: self.sent.clone().filter(|_| self.words),
            reply: reply
                .filter(|_| self.words)
                .map(pai_msgs::ExchangeWords::of),
        }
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

/// How many lines the one rule let out are kept for
/// [`Shared::words_let_out`] (`PAI_SIMPLE_CALL`): words are carried for a
/// held line only within [`CARRY_WITHIN`] of being cut, a few lines at most.
const LET_OUT_KEPT: usize = 16;

/// Whether a yes of any kind is held for the person's next words: a skill's write or task
/// yes (`skill_write_yes::awaited`, which `skill_task_yes` waits through),
/// a made skill's clash waiting for their choice, an agent task read back
/// for `confirm_agent_task` (`agent_tasks::awaits_yes`), or a write waiting
/// for its send: the voice's own mail read back (#6009) or a skill run's
/// held write (`run_write_yes`, `services::write_waits`; Heron's P2 on
/// #6842). A line said then is
/// never read for a skill by its name or its asks
/// ([`crate::skill_named`], Thirteen's P1 on #6842).
fn a_yes_held() -> bool {
    let now = std::time::Instant::now();
    crate::skill_write_yes::awaited(now)
        || crate::made_clash::awaited(now)
        || crate::agent_tasks::awaits_yes(now)
        || crate::services::write_waits(now)
}

/// Whether a look's asker, `asked` (their scope as they asked), is still the
/// one at the lamp as the look begins (the memory owner's ruling on #8019,
/// privacy first): the face cache names them now (`now`: seen, or held by
/// their gap with no face in view), and, with the eyes' view (`eyes`, with
/// the known face's id), no other face, known or not, was in the eyes' looks
/// from `from` to `to`: only theirs when seen, none when held. A room's ask
/// has nobody to keep from: always.
pub(crate) fn asker_still_alone(
    asked: &crate::memory_scope::ScopeSnapshot,
    now: &crate::memory_scope::ScopeSnapshot,
    eyes: Option<(&crate::speaking_faces::SpeakingFaces, Option<&str>)>,
    from: Instant,
    to: Instant,
) -> bool {
    let Some(person) = asked.person() else {
        return true;
    };
    if now.person() != Some(person) {
        return false;
    }
    match eyes {
        None => true,
        Some((eyes, _)) if now.held() => eyes.no_other_face_in_view(None, from, to),
        Some((eyes, face)) => face.is_some() && eyes.no_other_face_in_view(face, from, to),
    }
}

/// `PAI_SESSION_PERSON` (proposal §8): a look asked by `asked`, the asking
/// line's scope, stays theirs while their session is still open at `now`
/// (`session_person::SessionPerson::looks_for`: the same face cache
/// generation, not closed, not quiet), whatever other face is in view. A
/// room's ask, or no session, is [`asker_still_alone`]'s alone.
pub(crate) fn look_in_session(
    session: Option<&crate::session_person::SessionPerson>,
    asked: &crate::memory_scope::ScopeSnapshot,
    now: Instant,
) -> bool {
    let (Some(session), Some(person)) = (session, asked.person()) else {
        return false;
    };
    let closed_at = crate::thread::THREAD
        .lock()
        .ok()
        .and_then(|thread| thread.closed_at());
    session.looks_for(person, now, closed_at)
}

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

/// Ready once `due` has passed with a further chat round asked
/// (`round_out` true, [`GAP_CUE_AFTER`]); never once the answer's writing
/// is over. Raced against the next audio: the next piece, then its first
/// packet.
async fn round_still_out(
    due: tokio::time::Instant,
    round_out: &mut tokio::sync::watch::Receiver<bool>,
) {
    tokio::time::sleep_until(due).await;
    if round_out.wait_for(|out| *out).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// The gap's wait sound ([`GAP_CUE_AFTER`]): none over a newer line, nor
/// right after another wait sound with no words between. It marks the
/// request cued, so no other wait sound follows it in the same wait
/// (`PAI_BUSY_FOLLOW_UP_RENEWS`'s, or a connected service's).
async fn gap_cue(shared: &Shared, request: u64, cues: &Cues) -> Result<(), Stop> {
    if shared.newer_line_began(request) || shared.only_its_wait_sound(request) {
        return Ok(());
    }
    let Some(clip) = cues.next() else {
        return Ok(());
    };
    shared.mark_tool_cued(request);
    eprintln!(
        "pai-voice second: request {request} made a sound: its next chat round was still out {} ms after its lead-in's audio ended",
        GAP_CUE_AFTER.as_millis()
    );
    cue(shared, request, clip).await
}

/// One wait sound for `request`, as audio only: no words, so nothing of it
/// is kept in the thread, and it does not count as an answer for the
/// announcement's spell.
async fn cue(shared: &Shared, request: u64, clip: Vec<i16>) -> Result<(), Stop> {
    unspoken(shared, request, clip, true).await
}

/// `clip` for `request` as audio the coordinator never counts as its
/// answer (`spoken: false`), as a wait sound is: a wait sound
/// (`wait_sound`, [`cue`]), or a look's holding line
/// (`PAI_LOOK_WAITS_LONGER`'s "Still looking."), so a line that cuts the
/// look's turn after it alone finds none of the look's answer played and
/// the look is parked (`PAI_LOOK_ANSWER_OUTLASTS`; the Reviewer-lead's P2
/// on #9930). Nothing of it is kept in the thread.
async fn unspoken(
    shared: &Shared,
    request: u64,
    clip: Vec<i16>,
    wait_sound: bool,
) -> Result<(), Stop> {
    // Its time counts in what was heard of the answer, with no words.
    shared.said_piece(request, None);
    if wait_sound && let Ok(mut only) = shared.wait_sound_only.lock() {
        *only = Some(request);
    }
    for part in clip.chunks(PACKET_SAMPLES) {
        let audio = ProviderOutput::Audio {
            spoken: false,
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
    }
    Ok(())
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
    agent: bool,
    shared: &'a Shared,
    request: u64,
    asked: Asker,
    heard_at: Instant,
    began: Instant,
    times: &'a Mutex<Times>,
    spoke: &'a AtomicBool,
    answered: &'a AtomicBool,
    words_out: &'a AtomicUsize,
    first_reply_ms: &'a Mutex<Option<u32>>,
}

impl Playback<'_> {
    async fn say(
        &self,
        mut queued: mpsc::Receiver<(String, Packets, bool)>,
        mut round_waited: tokio::sync::watch::Receiver<bool>,
    ) -> Result<String, Stop> {
        let Self {
            shared,
            request,
            asked,
            heard_at,
            began,
            times,
            spoke,
            answered,
            words_out,
            first_reply_ms,
            agent,
        } = *self;
        let mut after = false;
        // The answer's words, for a holding answer's check.
        let mut whole = String::new();
        // A piece the voice could not start (`services::UNSAID`,
        // #4338): said with the next piece, as one, so no sentence of the
        // answer is silently dropped.
        let mut carried: Option<String> = None;
        // When the answer's audio given so far ends, for the gap's wait
        // sound ([`GAP_CUE_AFTER`]); spent once it sounded, once a reply.
        let gap_cues = shared
            .cues
            .as_deref()
            .filter(|_| asked == Asker::Spoken && !agent);
        let mut audio_end: Option<tokio::time::Instant> = None;
        let mut gap_spent = false;
        // The answer's pieces handed to the speaker, for their journal line.
        let mut pieces_said = 0;
        loop {
            let next = match (gap_cues, audio_end.filter(|_| !gap_spent)) {
                (Some(cues), Some(end)) => tokio::select! {
                    next = queued.recv() => next,
                    () = round_still_out(end + GAP_CUE_AFTER, &mut round_waited) => {
                        gap_spent = true;
                        gap_cue(shared, request, cues).await?;
                        continue;
                    }
                },
                _ => queued.recv().await,
            };
            let Some((text, packets, ends)) = next else {
                break;
            };
            if let Ok(mut unstarted) = shared.unstarted.lock()
                && unstarted.0 == request
            {
                unstarted.1.pop_front();
            }
            // Its words, kept for a piece said with the next (#4338).
            let own = text.clone();
            // The announcement is heard, not written: the coordinator reads
            // an answer's opening words for its look ("Let me look.") and
            // for the body's gesture, and they are the model's (#1075 on
            // lamp-52e6: "My voice sounds… Let me look." took no look).
            // Sentences come trimmed: each after the first is said after a
            // space, so the lamp's words read "just now. Hmm," (#1014).
            let answering = agent || text != ANNOUNCEMENT;
            // The announcement's time counts in what was heard, its words
            // don't: they are never kept as the lamp's. Nor are the make's
            // opening's (#7554, [`crate::make_skill_agent::is_opening`]).
            shared.said_piece(
                request,
                (answering && (agent || !crate::make_skill_agent::is_opening(&text)))
                    .then_some(text.as_str()),
            );
            if answering {
                words_out.fetch_add(text.split_whitespace().count(), Ordering::Relaxed);
                if !agent {
                    whole.push(' ');
                }
                whole.push_str(&text);
                let words = ProviderOutput::Transcript {
                    request: Some(request),
                    text: if std::mem::replace(&mut after, true) && !agent {
                        format!(" {text}")
                    } else {
                        text
                    },
                    finished: false,
                };
                if !shared.emit(words).await {
                    return Err(Stop::Gone);
                }
            }
            // After a piece not said, this one is said with it, in order
            // (#4338): its own speech, already started, is let go. The two
            // go to the voice as the lamp's words, without the speech tags
            // (`PAI_SECOND_SPEECH_TAGS`) the pieces were given apart.
            let (piece, mut packets) = match carried.take().filter(|_| answering) {
                Some(unsaid) => {
                    let joined = if agent {
                        format!("{unsaid}{own}")
                    } else {
                        format!("{unsaid} {own}")
                    };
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
            loop {
                // Its first audio, too, is the next audio the gap's sound
                // waits for: the piece's words may come in time and its
                // audio not (row-8646).
                let packet = match (gap_cues, audio_end.filter(|_| !gap_spent && !played)) {
                    (Some(cues), Some(end)) => tokio::select! {
                        packet = packets.next() => packet,
                        () = round_still_out(end + GAP_CUE_AFTER, &mut round_waited) => {
                            gap_spent = true;
                            gap_cue(shared, request, cues).await?;
                            continue;
                        }
                    },
                    _ => packets.next().await,
                };
                let Some(packet) = packet else {
                    break;
                };
                let samples = match packet {
                    // Not started, and none of it played: kept for the
                    // next piece (#4338). The announcement is never carried.
                    Err(error) if services::unsaid(&error) && !played => {
                        if answering {
                            eprintln!(
                                "pai-voice second: request {request}: a piece of the answer could not be started; it is said with the next piece"
                            );
                            carried = Some(piece);
                        }
                        break;
                    }
                    packet => packet.map_err(|error| Stop::Failed(fault(&error)))?,
                };
                played = true;
                if answering {
                    piece_samples += samples.len();
                    let now = tokio::time::Instant::now();
                    let length = Duration::from_micros(
                        samples.len() as u64 * 1_000_000 / u64::from(net::TTS_SAMPLE_RATE),
                    );
                    audio_end = Some(audio_end.map_or(now, |end| end.max(now)) + length);
                }
                for part in samples.chunks(PACKET_SAMPLES) {
                    let audio = ProviderOutput::Audio {
                        spoken: answering,
                        request,
                        sequence: shared.sequence.fetch_add(1, Ordering::Relaxed) + 1,
                        provider_event_at_us: monotonic_us(),
                        source_frames: part.len(),
                        source_offset: 0,
                        samples: part.to_vec(),
                    };
                    // Its answer's first sound is handed on now: its words
                    // are no longer carried, before the await a newer line's
                    // cut could take them in, so words carried, joined and
                    // unsaid never had a sample at the speaker (El's and
                    // Fourteen's P3 on #3129).
                    if answering
                        && !answered.load(Ordering::Relaxed)
                        && let Ok(mut in_flight) = shared.in_flight.lock()
                    {
                        in_flight.take_if(|carried| carried.request == request);
                    }
                    if !shared.emit(audio).await {
                        return Err(Stop::Gone);
                    }
                    shared.said_samples(request, part.len());
                    spoke.store(true, Ordering::Relaxed);
                    // The answer's, never the announcement's or a cue's.
                    if answering && !answered.swap(true, Ordering::Relaxed) {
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
                    if let Ok(mut at) = shared.answered_at.lock() {
                        *at = Some((shared.clock)());
                    }
                }
                // Each packet's words, as long as it plays, after the one
                // before it or from now.
                // Also kept for the echo's tail (`PAI_SECOND_OWN_ECHO`).
                // And for a stop said just after it (`PAI_SPOKEN_STOP_ENDS`).
                if answering && (shared.did.is_some() || shared.own_echo || shared.spoken_stop_ends)
                {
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
            if answering && played {
                pieces_said += 1;
                eprintln!("{}", piece_audio_line(request, pieces_said, piece_samples));
            }
            // A make's waiting line on the one run path (#7371), played
            // whole: its generation is over, after its last audio, so the
            // lamp's playback ends and it thinks until the make's answer.
            // One carried unsaid ends nothing: it is said with the next.
            if ends
                && played
                && (!shared
                    .emit(ProviderOutput::GenerationComplete { request })
                    .await
                    || !shared.emit(ProviderOutput::MakeWaiting { request }).await)
            {
                return Err(Stop::Gone);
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
    turn_tools: &Mutex<TurnTools>,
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
    // The turn's decision (`voice/decision`, #7267): answered, with the
    // names its tools tally holds, once the mind finished; or failed, with
    // the fault's category. With its first answer audio's time and the line
    // it goes on from, when known.
    if let Some(told) = shared.decisions.as_ref() {
        let decision = match ended {
            Err(Stop::Failed(fault)) => {
                Some(pai_msgs::VoiceDecision::failed(request, &fault_code(fault)))
            }
            Ok(_) => turn_tools.lock().ok().map(|noted| {
                pai_msgs::VoiceDecision::answered(request, noted.calls.keys().map(String::as_str))
            }),
            _ => None,
        };
        if let Some(mut decision) = decision {
            decision.first_reply_ms = first_reply_ms.lock().ok().and_then(|first| *first);
            decision.host_request = shared
                .hosted
                .lock()
                .ok()
                .and_then(|hosted| *hosted)
                .filter(|(of, _)| *of == request)
                .map(|(_, host)| host);
            told(decision);
        }
    }
    // The turn's exchange with the model (`voice/exchange`, #9211), once a
    // turn the lamp answered or that failed on its way, as its decision
    // is: its calls and stages' times, its words if they were kept. A line
    // held has none, so its words go nowhere; only an answered
    // turn's words may (the first builder's condition 3 on #9211).
    if let Some(told) = shared.exchanges.as_ref() {
        let answered_here = ended.is_ok();
        let failed = matches!(ended, Err(Stop::Failed(_)));
        if (answered_here || failed)
            && let Ok(noted) = turn_tools.lock()
        {
            let stages = times
                .lock()
                .ok()
                .map(|times| (times.words, times.cue, times.chat, times.audio))
                .unwrap_or_default();
            let reply = ended.as_ref().ok().map(|(_, whole)| whole.as_str());
            told(noted.exchange(request, reply, stages), answered_here);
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
    // Its turn over: nothing of it is carried.
    if let Ok(mut in_flight) = shared.in_flight.lock() {
        in_flight.take_if(|carried| carried.request == request);
    }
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
    // Rendered after a turn is out, never beside its chat and speech on a
    // slow relay (Nine on #1195).
    if let Some(down) = &shared.down {
        down.render(&shared.services, shared.language);
    }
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

#[cfg(test)]
mod requested_audio_tests {
    use super::*;
    use futures_util::stream::{self, BoxStream};
    use serde_json::json;

    pub(super) struct RecordingScript {
        pub(super) chats: Mutex<VecDeque<Vec<net::Result<ChatEvent>>>>,
        pub(super) messages: Mutex<Vec<Vec<Message>>>,
    }

    struct RecordedWords;
    impl Listener for RecordedWords {
        fn send(&self, _samples: &[i16]) -> net::Result<()> {
            Ok(())
        }
        fn finish(self: Box<Self>, _request: u64) -> BoxFuture<'static, net::Result<String>> {
            Box::pin(async { Ok("Please play relaxing music.".into()) })
        }
    }

    impl Services for RecordingScript {
        fn listen(&self) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
            Box::pin(async { Ok(Box::new(RecordedWords) as Box<dyn Listener>) })
        }
        fn chat(&self, messages: Vec<Message>) -> BoxStream<'static, net::Result<ChatEvent>> {
            self.messages.lock().unwrap().push(messages);
            stream::iter(self.chats.lock().unwrap().pop_front().unwrap()).boxed()
        }
        fn speak(&self, _text: String) -> BoxStream<'static, net::Result<Vec<i16>>> {
            stream::iter([Ok(vec![1; PACKET_SAMPLES])]).boxed()
        }
    }

    pub(super) fn offered(
        context: pai_msgs::RequestedAudioContext,
    ) -> pai_msgs::RequestedAudioOffer {
        pai_msgs::RequestedAudioOffer {
            skills_boot: "skills-test".into(),
            definition_generation: 1,
            offer_id: 1,
            skill: "relaxing-music".into(),
            asset: "/local/relaxing.wav".into(),
            sha256: "a".repeat(64),
            frames: 24_000,
            issued_us: context.issued_us,
            start_before_us: context.issued_us + pai_msgs::REQUESTED_AUDIO_START_US,
            finish_before_us: context.issued_us + pai_msgs::REQUESTED_AUDIO_START_US + 1_000_000,
            context,
        }
    }

    #[tokio::test]
    async fn requested_audio_switch_keeps_the_admitted_identity() {
        for (requested_audio, written, scoped_context) in [false, true]
            .into_iter()
            .flat_map(|audio| [false, true].map(move |written| (audio, written)))
            .flat_map(|(audio, written)| [false, true].map(move |scoped| (audio, written, scoped)))
        {
            let directory = crate::process::SessionDirectory::create().unwrap();
            let face = directory.path.join("face");
            let cache = Arc::new(crate::memory_scope::FaceCache::default());
            let observe = |name: &str| {
                crate::eyes_known::text(&face, name);
                assert!(cache.replace(
                    cache.begin_refresh(),
                    crate::known_faces::FaceObservation::read(&face)
                ));
            };
            let expected_person = (!written).then(|| crate::remember::person_id("admitted-face"));
            let script = Arc::new(RecordingScript {
                chats: Mutex::new(
                    [
                        vec![
                            Ok(ChatEvent::ToolCalls(vec![net::ToolCall {
                                extra: None,
                                id: "original-scoped-call".into(),
                                name: "play_relaxing_music".into(),
                                args: json!({}),
                            }])),
                            Ok(ChatEvent::Done),
                        ],
                        vec![Ok(ChatEvent::Done)],
                    ]
                    .into(),
                ),
                messages: Mutex::default(),
            });
            let ordinary_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let scoped_runner: ScopedToolRunner = {
                let calls = ordinary_calls.clone();
                let expected_person = expected_person.clone();
                Arc::new(move |request, heard, name, _, scope| {
                    assert_eq!(request, 7);
                    assert_eq!(heard, !written);
                    assert_eq!(name, "play_relaxing_music");
                    assert_eq!(scope.scope().unwrap().person(), expected_person.as_deref());
                    calls.fetch_add(1, Ordering::Relaxed);
                    Box::pin(async { json!({"next":"Confirm."}) })
                })
            };
            let contexts: Arc<Mutex<Vec<pai_msgs::RequestedAudioContext>>> = Arc::default();
            let audio_runner: RequestedAudioRunner = {
                let contexts = contexts.clone();
                let expected_person = expected_person.clone();
                Arc::new(move |context, call, scope| {
                    assert_eq!(call.id, "original-scoped-call");
                    assert_eq!(call.name, "play_relaxing_music");
                    assert_eq!(call.args, json!({}));
                    assert!(audio_scope_current(&scope, &context));
                    assert_eq!(scope.scope().unwrap().person(), expected_person.as_deref());
                    contexts.lock().unwrap().push(context.clone());
                    Box::pin(async move {
                        crate::tools::ToolAnswer {
                            sleep: false,
                            told: json!({"next":"Confirm."}),
                        }
                    })
                })
            };
            let boot = pai_turn_owner::BootId::new([9; 16]).unwrap();
            let mut engine = Engine::new(
                script.clone(),
                || Told::from("legacy context".to_owned()),
                Arc::new(|_, _, _, _| panic!("scope remains mandatory with either option off")),
            )
            .with_memory_scope(
                boot,
                cache.clone(),
                scoped_runner,
                scoped_context.then(|| {
                    Arc::new(|lease: &crate::memory_scope::ScopeLease| {
                        let scope = lease.scope().unwrap();
                        Told {
                            text: format!("context {:?}", scope.person()),
                            history: vec![Message::assistant(format!(
                                "history {:?}",
                                scope.person()
                            ))],
                            after: None,
                        }
                    }) as ScopedSystem
                }),
            )
            .announcing(false);
            if requested_audio {
                engine = engine.requesting_audio(boot, audio_runner);
            }
            engine.memory_camera(true, 1);
            observe("admitted-face");
            if written {
                engine.submit(ProviderInput::Written {
                    moment: false,
                    request: 7,
                    session: 3,
                    privacy_generation: 5,
                    text: "Please play relaxing music.".into(),
                    search: false,
                    quoted: false,
                    news: false,
                    look_of: None,
                    typed: false,
                });
            } else {
                engine.submit(ProviderInput::Start {
                    request: 7,
                    session: 3,
                    privacy_generation: 5,
                    continues: false,
                    continues_cut_off: false,
                    over_the_lamp: false,
                    after_stop: false,
                    follows_on: false,
                    over_the_lamps_voice: false,
                    heard_of_cut: None,
                    soft_lead_us: 0,
                });
                engine.submit(ProviderInput::Audio {
                    request: 7,
                    privacy_generation: 5,
                    sequence: 1,
                    read_completed_at_us: monotonic_us(),
                    samples: vec![1; 160],
                });
                // Context and the later tool must retain the identity admitted
                // at Start, even though another face is present before End.
                observe("later-face");
                engine.submit(ProviderInput::End {
                    request: 7,
                    privacy_generation: 5,
                    sound: false,
                    cut_in: false,
                });
            }
            let mut offers = Vec::new();
            loop {
                match tokio::time::timeout(Duration::from_secs(2), engine.next())
                    .await
                    .unwrap()
                {
                    ProviderOutput::RequestedAudio {
                        request,
                        session,
                        offer,
                    } => {
                        assert_eq!((request, session), (7, 3));
                        offers.push(offer);
                    }
                    ProviderOutput::TurnComplete { .. } => break,
                    ProviderOutput::TurnFailed { .. } => panic!("the scripted turn failed"),
                    _ => (),
                }
            }
            let has_audio = requested_audio && !written;
            assert_eq!(offers.len(), usize::from(has_audio));
            assert_eq!(
                ordinary_calls.load(Ordering::Relaxed),
                usize::from(!has_audio)
            );
            let contexts = contexts.lock().unwrap();
            assert_eq!(contexts.len(), usize::from(has_audio));
            if let Some(context) = contexts.first() {
                assert_eq!(context.worker_boot, crate::process::boot_text(boot));
                assert_eq!(
                    (
                        context.request,
                        context.provider_session,
                        context.privacy_generation
                    ),
                    (7, 3, 5)
                );
                assert_eq!(context.call_id, "original-scoped-call");
                assert!(context.issued_us > 0);
                assert_eq!(offers[0].context, *context);
            }
            let messages = script.messages.lock().unwrap();
            assert_eq!(messages.len(), 2);
            if scoped_context {
                let system = Message::system(format!("context {:?}", expected_person.as_deref()));
                let history =
                    Message::assistant(format!("history {:?}", expected_person.as_deref()));
                assert!(
                    messages
                        .iter()
                        .all(|round| round[0] == system && round[1] == history)
                );
                assert_eq!(messages[0].len(), 3);
            } else {
                assert_eq!(messages[0][0], Message::system("legacy context"));
                assert_eq!(messages[0].len(), 2);
            }
            let sent = format!("{messages:?}");
            assert!(!sent.contains(&crate::remember::person_id("later-face")));
            assert!(!sent.contains("requested_audio"));
            assert!(!sent.contains("/local/relaxing.wav"));
            let lease = engine
                .turn
                .as_ref()
                .unwrap()
                .memory_scope
                .as_ref()
                .unwrap()
                .lease();
            assert!(
                lease.is_current(),
                "generation completion retains the admitted owner"
            );
            engine.retire_through(7);
            assert!(!lease.is_current());
        }
    }

    #[tokio::test]
    async fn requested_audio_uses_only_the_spoken_runner_and_preserves_the_call_binding() {
        for mode in [
            "spoken",
            "written",
            "empty-input",
            "off",
            "changed-binding",
            "missing-scope",
            "wrong-worker",
        ] {
            let script = Arc::new(RecordingScript {
                chats: Mutex::new(
                    [
                        vec![
                            Ok(ChatEvent::ToolCalls(vec![net::ToolCall {
                                extra: None,
                                id: "call-original".into(),
                                name: "play_relaxing_music".into(),
                                args: json!({}),
                            }])),
                            Ok(ChatEvent::Done),
                        ],
                        vec![
                            Ok(ChatEvent::Text("A quiet piece is ready.".into())),
                            Ok(ChatEvent::Done),
                        ],
                    ]
                    .into(),
                ),
                messages: Mutex::default(),
            });
            let runner: ToolRunner = Arc::new(|_, _, _, _| {
                panic!("a configured request never falls back to unscoped tools")
            });
            let scoped: Arc<Mutex<Vec<(u64, bool)>>> = Arc::default();
            let seen_scoped = scoped.clone();
            let scoped_runner: ScopedToolRunner = Arc::new(move |request, heard, _, _, scope| {
                assert_eq!(scope.key().request, request);
                assert!(scope.is_current());
                seen_scoped.lock().unwrap().push((request, heard));
                Box::pin(async { json!({"next":"Confirm."}) })
            });
            let seen: Arc<Mutex<Vec<pai_msgs::RequestedAudioContext>>> = Arc::default();
            let captured = seen.clone();
            let typed: RequestedAudioRunner = Arc::new(move |context, call, scope| {
                assert_eq!(context.call_id, call.id);
                assert_eq!(scope.key().request, context.request);
                assert_eq!(scope.key().session, context.provider_session);
                assert_eq!(
                    crate::process::boot_text(scope.key().worker),
                    context.worker_boot
                );
                assert!(scope.is_current());
                captured.lock().unwrap().push(context.clone());
                Box::pin(async move {
                    let mut offer = offered(context);
                    if mode == "changed-binding" {
                        offer.context.privacy_generation += 1;
                    }
                    crate::tools::ToolAnswer {
                        sleep: false,
                        told: json!({"next":"Confirm."}),
                    }
                })
            });
            let boot = pai_turn_owner::BootId::new([9; 16]).unwrap();
            let memory_boot = if mode == "wrong-worker" {
                pai_turn_owner::BootId::new([8; 16]).unwrap()
            } else {
                boot
            };
            let mut engine = Engine::new(script.clone(), Told::default, runner)
                .with_memory_scope(memory_boot, Arc::default(), scoped_runner, None)
                .announcing(false);
            if mode == "missing-scope" {
                engine.memory = None;
            }
            if mode != "off" {
                engine = engine.requesting_audio(boot, typed);
            }
            if mode == "written" {
                engine.submit(ProviderInput::Written {
                    moment: false,
                    request: 7,
                    session: 3,
                    privacy_generation: 5,
                    text: "Please play relaxing music.".into(),
                    search: false,
                    quoted: false,
                    news: false,
                    look_of: None,
                    typed: false,
                });
            } else {
                engine.submit(ProviderInput::Start {
                    request: 7,
                    session: 3,
                    privacy_generation: 5,
                    continues: false,
                    continues_cut_off: false,
                    over_the_lamp: false,
                    after_stop: false,
                    follows_on: false,
                    over_the_lamps_voice: false,
                    heard_of_cut: None,
                    soft_lead_us: 0,
                });
                if mode != "empty-input" {
                    engine.submit(ProviderInput::Audio {
                        request: 7,
                        privacy_generation: 5,
                        sequence: 1,
                        read_completed_at_us: monotonic_us(),
                        samples: vec![1; 160],
                    });
                }
                engine.submit(ProviderInput::End {
                    request: 7,
                    privacy_generation: 5,
                    sound: false,
                    cut_in: false,
                });
            }
            let mut offers = Vec::new();
            loop {
                let output = tokio::time::timeout(Duration::from_secs(2), engine.next())
                    .await
                    .unwrap();
                match output {
                    ProviderOutput::RequestedAudio {
                        request: 7,
                        session: 3,
                        offer,
                    } => offers.push(offer),
                    ProviderOutput::TurnComplete { .. } => break,
                    ProviderOutput::TurnFailed { .. } => panic!("the scripted turn failed"),
                    _ => (),
                }
            }
            assert_eq!(offers.len(), usize::from(mode == "spoken"), "{mode}");
            if matches!(mode, "spoken" | "changed-binding") {
                assert!(scoped.lock().unwrap().is_empty());
                let contexts = seen.lock().unwrap();
                assert_eq!(contexts.len(), 1);
                let context = &contexts[0];
                assert_eq!(context.worker_boot, crate::process::boot_text(boot));
                assert_eq!(
                    (
                        context.request,
                        context.provider_session,
                        context.privacy_generation
                    ),
                    (7, 3, 5)
                );
                assert!(context.issued_us > 0);
            } else {
                assert!(seen.lock().unwrap().is_empty(), "{mode}");
                if matches!(mode, "missing-scope" | "wrong-worker") {
                    assert!(scoped.lock().unwrap().is_empty());
                } else {
                    assert_eq!(*scoped.lock().unwrap(), [(7, mode != "written")]);
                }
            }
            let messages = script.messages.lock().unwrap();
            let told = serde_json::to_string(&messages[1]).unwrap();
            assert!(!told.contains("requested_audio") && !told.contains("relaxing.wav"));
            if matches!(mode, "missing-scope" | "wrong-worker") {
                let tool = Message::tool("call-original", crate::tools::unavailable().to_string());
                assert_eq!(
                    serde_json::to_value(messages[1].last().unwrap()).unwrap(),
                    serde_json::to_value(tool).unwrap(),
                    "{mode}",
                );
            }
        }
    }

    #[tokio::test]
    async fn requested_audio_scope_is_checked_after_the_runner_and_before_queued_delivery() {
        for revoked in [false, true] {
            let script = Arc::new(RecordingScript {
                chats: Mutex::new(
                    [
                        vec![
                            Ok(ChatEvent::ToolCalls(vec![net::ToolCall {
                                extra: None,
                                id: "call-original".into(),
                                name: "play_relaxing_music".into(),
                                args: json!({}),
                            }])),
                            Ok(ChatEvent::Done),
                        ],
                        vec![Ok(ChatEvent::Done)],
                    ]
                    .into(),
                ),
                messages: Mutex::default(),
            });
            let entered = Arc::new(tokio::sync::Notify::new());
            let release = Arc::new(tokio::sync::Notify::new());
            let typed: RequestedAudioRunner = {
                let entered = entered.clone();
                let release = release.clone();
                Arc::new(move |context, call, scope| {
                    let entered = entered.clone();
                    let release = release.clone();
                    assert_eq!(call.id, "call-original");
                    assert!(audio_scope_current(&scope, &context));
                    Box::pin(async move {
                        entered.notify_one();
                        release.notified().await;
                        // Deliberately return even after revocation: the provider's
                        // final fence, not a cooperative runner, must suppress it.
                        crate::tools::ToolAnswer {
                            sleep: false,
                            told: json!({"next":"Confirm."}),
                        }
                    })
                })
            };
            let legacy: ToolRunner = Arc::new(|_, _, _, _| panic!("unscoped fallback"));
            let scoped: ScopedToolRunner = Arc::new(|_, _, _, _, _| panic!("lost audio context"));
            let boot = pai_turn_owner::BootId::new([9; 16]).unwrap();
            let mut engine = Engine::new(script.clone(), Told::default, legacy)
                .with_memory_scope(boot, Arc::default(), scoped, None)
                .requesting_audio(boot, typed)
                .announcing(false);
            engine.submit(ProviderInput::Start {
                request: 7,
                session: 3,
                privacy_generation: 5,
                continues: false,
                continues_cut_off: false,
                over_the_lamp: false,
                after_stop: false,
                follows_on: false,
                over_the_lamps_voice: false,
                heard_of_cut: None,
                soft_lead_us: 0,
            });
            engine.submit(ProviderInput::Audio {
                request: 7,
                privacy_generation: 5,
                sequence: 1,
                read_completed_at_us: monotonic_us(),
                samples: vec![1; 160],
            });
            engine.submit(ProviderInput::End {
                request: 7,
                privacy_generation: 5,
                sound: false,
                cut_in: false,
            });
            tokio::time::timeout(Duration::from_secs(2), entered.notified())
                .await
                .unwrap();
            if revoked {
                engine
                    .turn
                    .as_ref()
                    .unwrap()
                    .memory_scope
                    .as_ref()
                    .unwrap()
                    .revoke();
            }
            release.notify_one();
            if revoked {
                tokio::time::timeout(
                    Duration::from_secs(2),
                    &mut engine.turn.as_mut().unwrap().task,
                )
                .await
                .unwrap()
                .unwrap();
                assert_eq!(script.messages.lock().unwrap().len(), 1);
                while let Some(event) = engine.try_output() {
                    assert!(!matches!(event, ProviderOutput::RequestedAudio { .. }));
                }
            } else {
                let mut offer = None;
                loop {
                    match tokio::time::timeout(Duration::from_secs(2), engine.next())
                        .await
                        .unwrap()
                    {
                        ProviderOutput::RequestedAudio { offer: got, .. } => {
                            assert!(offer.replace(got).is_none(), "one private offer only");
                        }
                        ProviderOutput::TurnComplete { .. } => break,
                        ProviderOutput::TurnFailed { .. } => panic!("the scripted turn failed"),
                        _ => (),
                    }
                }
                let offer = offer.expect("the valid scoped reply is handed on");
                assert_eq!(offer.context.call_id, "call-original");
                assert_eq!(script.messages.lock().unwrap().len(), 2);
                let event = || ProviderOutput::RequestedAudio {
                    request: 7,
                    session: 3,
                    offer: offer.clone(),
                };
                // Generation completion does not drop the request's owner. A
                // still-queued offer can be delivered until that owner is revoked.
                engine.shared.out.try_send(event()).unwrap();
                assert!(matches!(
                    engine.try_output(),
                    Some(ProviderOutput::RequestedAudio { .. })
                ));
                engine.shared.out.try_send(event()).unwrap();
                engine
                    .turn
                    .as_ref()
                    .unwrap()
                    .memory_scope
                    .as_ref()
                    .unwrap()
                    .revoke();
                assert!(engine.try_output().is_none());
            }
        }
    }

    #[tokio::test]
    async fn requested_audio_queued_for_a_retired_or_replaced_turn_is_dropped() {
        let script = Arc::new(RecordingScript {
            chats: Mutex::default(),
            messages: Mutex::default(),
        });
        let runner: ToolRunner = Arc::new(|_, _, _, _| Box::pin(async { json!({}) }));
        let mut engine = Engine::new(script, Told::default, runner);
        let event = || ProviderOutput::RequestedAudio {
            request: 7,
            session: 3,
            offer: offered(pai_msgs::RequestedAudioContext {
                worker_boot: "a".repeat(32),
                provider_session: 3,
                request: 7,
                privacy_generation: 5,
                call_id: "call-original".into(),
                issued_us: monotonic_us(),
            }),
        };
        engine.begin(7, 3);
        engine.urgent.clear();
        engine.shared.out.try_send(event()).unwrap();
        assert!(matches!(
            engine.try_output(),
            Some(ProviderOutput::RequestedAudio { .. })
        ));
        engine.shared.out.try_send(event()).unwrap();
        engine.begin(8, 3);
        engine.urgent.clear();
        assert!(engine.try_output().is_none());
        engine.shared.out.try_send(event()).unwrap();
        engine.begin(7, 4);
        engine.urgent.clear();
        assert!(engine.try_output().is_none());
        engine.begin(7, 3);
        engine.urgent.clear();
        engine.shared.out.try_send(event()).unwrap();
        engine.retire_through(7);
        assert!(engine.try_output().is_none());
    }
}

#[cfg(test)]
mod carryover_reply_tests {
    use super::walk_reply_piece;
    use crate::onboarding::{
        Step,
        walk_v2::{self, StateLines},
    };

    #[test]
    fn default_off_own_speech_keeps_existing_guards_and_model_rewriting() {
        walk_v2::set_on_for_test(false);
        crate::onboarding::set_under_way(true);
        let text = "Lovely, Walter. Step three: I'd like to remember your face.";
        let line = "Walter.";
        assert!(!super::walk_owns_reply(line, text, true));
        let expected = crate::onboarding::model_words(text.into(), line, true);
        assert_ne!(expected, text, "the existing rewrite is exercised");
        let mut closed = false;
        assert_eq!(
            walk_reply_piece(text.into(), line, "", true, &mut closed),
            Some(expected.clone())
        );
        // The disabled path also ignores any residual new suppression flag.
        closed = true;
        assert_eq!(
            walk_reply_piece(text.into(), line, "", true, &mut closed),
            Some(expected)
        );
        crate::onboarding::set_under_way(false);
        assert_eq!(
            walk_reply_piece(text.into(), line, "", true, &mut closed),
            Some(text.into())
        );
    }

    #[test]
    fn run_11_closed_number_stops_remaining_reply_but_own_ask_is_unchanged() {
        walk_v2::set_on_for_test(true);
        walk_v2::set_state(Some(StateLines {
            step: Step::TrySkill.name().into(),
            step_closed: true,
            ..Default::default()
        }));
        let mut closed = false;
        assert_eq!(
            walk_reply_piece(
                "Step 6 of 7: try a skill — say 'Hey Lamp, turn blue.'".into(),
                "Turn blue.",
                "",
                false,
                &mut closed
            ),
            None
        );
        assert!(closed);
        assert_eq!(
            walk_reply_piece(
                "Blue, as asked.".into(),
                "Turn blue.",
                "",
                false,
                &mut closed
            ),
            None
        );
        let own = "Want to see something fun? Say 'Hey Lamp, turn blue.'";
        assert_eq!(
            walk_reply_piece(own.into(), "", "", true, &mut closed),
            Some(own.into())
        );
        assert_eq!(
            walk_reply_piece(own.into(), "", walk_v2::TRY_FIRST, false, &mut closed),
            Some(own.into())
        );
        walk_v2::set_state(None);
        walk_v2::set_on_for_test(false);
    }

    #[test]
    fn runs_21_22_required_face_own_success_never_substitutes_next_ask() {
        walk_v2::set_on_for_test(true);
        let mut closed = false;
        walk_v2::set_state(Some(StateLines {
            step: Step::WhoYouAre.name().into(),
            ..Default::default()
        }));
        let ack = "Got it, I'll know you now.";
        assert_eq!(
            walk_reply_piece(ack.into(), "", "", true, &mut closed),
            Some(ack.into())
        );
        for (step, note) in [
            (Step::Touch, walk_v2::TOUCH_FIRST),
            (Step::HowYouSound, walk_v2::NEAR_FIRST),
            (Step::TrySkill, walk_v2::TRY_FIRST),
        ] {
            walk_v2::set_state(Some(StateLines {
                step: step.name().into(),
                ..Default::default()
            }));
            let marked = crate::onboarding::own_line(note.to_owned());
            let own = crate::onboarding::own_words(&marked).unwrap();
            assert_eq!(
                walk_reply_piece(own.into(), "", note, false, &mut closed),
                Some(own.into())
            );
        }
        walk_v2::set_state(None);
        walk_v2::set_on_for_test(false);
    }
}
