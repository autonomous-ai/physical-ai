//! Was the lamp called? (Brain v3, `docs/call.md`). It was `pai-call`, a program of its own.
//!
//! For each line a person begins (`hearing/turn`), one verdict on
//! `call/verdict`. Two facts call a line at once, and nobody is asked:
//!
//! - a **hand** on it: a tap of the head or a press of the main button let go no
//!   more than [`TAPPED_BEFORE_US`] before the line began, or while it is
//!   still being judged; one that stopped the lamp's speech is no call, and
//!   one read more than [`TAP_FRESH_US`] after it was let go is not taken. A
//!   line typed on the lamp or by a paired computer is the same;
//! - its **name**: `pai-name` heard it at [`LEAST_SCORE`] or more, begun
//!   during the line or up to [`NAME_BEFORE_US`] before it. That is the first sign, for as long
//!   as its words aren't in: a line that has none with the name is asked about as any other, and
//!   one without a word gets no answer. Its words can also open with "Hey Lamp", or
//!   with nearly that where the name was nearly heard ([`NEAR_SCORE`]).
//!
//! Any other line is **asked about** once, when its words are in ([`Call::to_ask`]): was it said
//! to the lamp? The model says ([`Call::answered`]), and no rule of this program's weighs it. How
//! long ago the lamp spoke, or was called, is for the model to weigh, and calls nothing by itself.
//! No answer is told apart from a no ([`Answer::NobodyKnows`]). What it says settles the line.
//! A line over with no word in it is never asked about. A name written nearly right, with its sound, settles the call, but not the spelling.
//! The talk can ask which word in a greeting, if any, stands for that name.
//!
//! At a **pause** in a line still open (`hearing/line`'s `until_us`) the same is asked of the words
//! so far, and beside it whether they have finished ([`Call::pauses_to_ask`]). Whether they have
//! goes to the voice, which ends the line there or lets it stay open ([`CallPause`]). Whom it was
//! said to is provisional until the final words, speaker and room agree with what was judged.
//!
//! Each line is judged exactly once, and a line first seen already ended is not judged:
//! its sound is gone.
//!
//! It also says what was meant (`kind`): **start**, a call by its name;
//! **stop** or **pause**, said while the lamp speaks, moves or runs a skill. Each is heard by a
//! model first (`name/heard`, `stop/heard`), and by the line's words
//! (`hearing/line`) when no model heard it. A stop or a pause is a verdict of
//! its own, said at once, and is not a line to answer.
//!
//! Last, one **settled** verdict for every line whose final `hearing/line` came
//! (contract 0.114): what the line was, for good. A line a paired computer
//! opened has that one alone.
mod asked;
pub mod run;
mod saying;
pub(crate) use asked::{address, from_the_call, opening, within};
pub use asked::{addressed, opens_with};

use crate::{
    aloud::same_words,
    for_me::{Room, Sounds, noise_likelier},
};
use pai_msgs::{
    CallKind, CallPause, CallVerdict, Called, CalledWhy, EarOpen, Finished, HearingLine,
    HearingWord, NameHeard, OpenedBy, OverWhat, ReadAgain, StopOver, TurnState, Voice,
};
use std::collections::VecDeque;
use std::time::Duration;

/// The bus name the judge publishes under.
pub const PUBLISHER: &str = "call";
/// The bus name it reads its topics under.
pub const SUBSCRIBER: &str = "call";
/// Every name the judge publishes under.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
/// Every name it subscribes under.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// The least a hearing scores to call the lamp: the voice's bar.
pub const LEAST_SCORE: f32 = NameHeard::ITS_NAME;
/// A hearing under the bar, but this high, calls a line whose words are a
/// greeting and a word begun as the name is ("Hey, Lap"): the sound and the words each nearly have the call. On lamp-dbda on
/// 24 Dec, 4 of 16 "Hey Lamp"s scored 0.850 to 0.869, and only one was
/// written as such. With any word after the greeting, "Hey man" and "Hello
/// Max" called too, 4 of 112 such lines (hear-m2, #12464). A greeting alone
/// did until 30 December: it won none of 542 played calls, and took "Hello?"
/// from people (hear-m2, #13196). It goes with the words' bridge.
pub const NEAR_SCORE: f32 = NameHeard::NEARLY;
/// A stop word heard no more than this before the name's start is the name
/// itself: "Hey Lamp" sets the stop model off. On the test lamp on 24 Dec it
/// did in 4 of 8 calls, and 3 were never answered (hear-m2, #12464): the stop
/// 0.2 to 0.3 s into those lines, and the name's start told as 0.4 to 0.5 s
/// into them. After the name's start it is a stop: in a quick "Hey Lamp,
/// stop" by a computer's voice it was heard 0.04 to 0.23 s after it.
const BEFORE_THE_NAME_US: u64 = NameHeard::SAID_BEFORE_US;
/// [`NameHeard::BEFORE_US`]: `pai-act` goes by the same, while no mind is there.
pub const NAME_BEFORE_US: u64 = NameHeard::BEFORE_US;
/// A bare "stop" begun within this of where the lamp's words ended is still for them, and is not
/// answered (the owner's third, 23 Dec). It calls no line.
pub const WINDOW_US: u64 = 20_000_000;
/// A tap calls a line begun no more than this after it was let go: the tap
/// asks the lamp to listen, and the person may take a breath first.
pub const TAPPED_BEFORE_US: u64 = 8_000_000;
/// A tap let go no more than this into a line calls it. A later one, while
/// the line waits for its answer, is for the next line.
pub const TAPPED_INTO_US: u64 = 3_300_000;
/// A tap let go longer ago than this, by the time it is read, is not taken.
pub const TAP_FRESH_US: u64 = 2_000_000;
/// A line the voice never said began is timed by its words, which come this
/// long at most after a stop the model heard in it: 1.8 and 2.0 s in two on
/// the test lamp, 24 Dec.
const HEARD_BEFORE_WORDS_US: u64 = 3_000_000;
/// A line whose words, or their absence, are never said is given up this long after its end, or, with
/// no end said either, after it was last said to be open.
const LINE_LONGEST_US: u64 = 60_000_000;
/// Lines remembered, judged or not, so a line said again every 100 ms on
/// `hearing/turn` is judged once.
const LINES_KEPT: usize = 32;
/// Hearings of the name remembered, near ones too.
const HEARINGS_KEPT: usize = 64;
/// Taps remembered.
const TAPS_KEPT: usize = 8;
/// A stop this soon after its body or a skill was last seen acting is still
/// for that: a word takes most of a second to be heard.
const ACTED_US: u64 = 1_000_000;

/// What came of asking whether a line was said to the lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    ForTheLamp,
    /// The addressee judge also identified an opening call by name.
    ByName,
    NotForIt,
    /// It asks the lamp to stop, or to wait: said only of a line whose sound was like one
    /// ([`Sounds::stop`]).
    Asks(CallKind),
    /// The model was asked and gave no answer. It calls nothing, and is not a no.
    NobodyKnows,
}

/// Whom a line's words at its last pause were said to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToWhom {
    /// Nobody was asked, or no answer came.
    NotKnown,
    /// The model is being asked.
    Asked,
    Said(Answer),
}

/// Which of the two readers of a line told it so: the better one comes behind the quick one's words.
fn reader(heard: &HearingLine) -> usize {
    usize::from(heard.again == Some(ReadAgain::Better))
}

/// The model is to be asked about the pause that `line` is in, once however often that is found.
fn to_ask_at(pauses: &mut Vec<String>, line: &str) {
    if !pauses.iter().any(|asked| asked == line) {
        pauses.push(line.to_owned());
    }
}

/// Both have the very same words, and they aren't known to be two voices'.
fn no_word_since(before: &HearingLine, heard: &HearingLine) -> bool {
    let voice = |line: &HearingLine| line.sound.as_ref().and_then(|sound| sound.voice);
    let another = voice(before).zip(voice(heard));
    let words = before.words.as_deref().zip(heard.words.as_deref());
    words.is_some_and(|(one, other)| same_words(one, other))
        && another.is_none_or(|(one, other)| one == other)
}

/// The last pause in a line.
#[derive(Debug)]
struct Pause {
    /// The line as it stood then: its words so far, and `until_us`. Once it is over with the same
    /// words, the line as it was over.
    heard: HearingLine,
    until_us: u64,
    /// Up to where `pai-hear` had listened as it was told: a stop word heard before then is in its words.
    listened_us: u64,
    to: ToWhom,
    said_to: Option<pai_msgs::SaidTo>,
    /// The question as asked, even if the ears read better words meanwhile.
    room: Option<Room>,
    /// The same words as each reader told them last, the quick one's and the better one's: the two spell one sound
    /// differently, so whether a word came is seen only in one reader's.
    readings: [Option<HearingLine>; 2],
    /// The better reader told these words at a pause before, and hasn't told this one's yet: a word may have come.
    better_comes: bool,
    /// The first pause with these very words: no other word came since.
    since_us: u64,
    /// When the model was asked, each time it said that they were in the middle of it, at the pauses before this one too
    /// while the words are the same: a sound without a word is no answer to what they were waited for. Counted anew at each,
    /// the model read "0.46 s" up to 55 times, and nobody closed the line for 41 s (the PM on #12992, 27 Dec).
    /// Only what was said of the words as they are read now: with others for the same sound, a garbled line that was put
    /// right was told as judged already, and stayed open for 7 s (core-loop-m2 on #13006, 27 Dec).
    waited_us: Vec<u64>,
    /// The line as it stood when the model was asked last.
    asked_of: Option<HearingLine>,
    /// It said so of this pause.
    middle: bool,
    /// Somebody has spoken since, in the same line.
    over: bool,
    /// The model is being asked whether they have finished, or will be ([`Self::behind`]).
    asked: bool,
    /// Whether they have finished is asked once it is known that these words are for the lamp.
    behind: bool,
    /// When that was last said ([`Call::being_asked`]).
    said_us: Option<u64>,
    /// The model had given no answer the last time as it was asked about this one: nobody waits for it.
    unwaited: bool,
    /// Its service has the question.
    taken: bool,
    /// By the words somebody else has spoken on after them, and whether the hearing was told so ([`Call::others_follow`]).
    others_follow: Option<bool>,
    /// The model said of these very words that they had finished ([`Call::done_with`]). It holds as long as no other word is
    /// read: a radio that goes on in their line makes one pause after the other, and asked anew at each, a finished question
    /// stayed open for up to 17 s (the PM and core-loop-m2 on #12992, 27 Dec).
    done: bool,
}

impl Pause {
    /// Its words are for somebody else, so the line waits for nobody to finish them. In a talk with the lamp half a sentence says too little for
    /// that: the first half of a second question went to "a person" in 7 of 13 that were cut in the middle, though the mind knew that they hadn't
    /// finished (#13165, 29 Dec). There such a line is held as the lamp's own is, and the whole of it is judged. What nobody said, or a radio, or
    /// somebody on the phone, holds none: a noise held one for 45 s.
    fn is_let_go(&self, in_a_talk: bool) -> bool {
        let half = in_a_talk && self.said_to == Some(pai_msgs::SaidTo::Person);
        self.to == ToWhom::Said(Answer::NotForIt) && !half
    }

    /// The pause since `until_us` is this one, or one before it with no other word since: what was said of those words holds.
    fn is_of(&self, until_us: u64) -> bool {
        self.until_us == until_us || (self.since_us..self.until_us).contains(&until_us)
    }

    /// Since when no word came, as far as that is known.
    fn quiet_since(&self) -> u64 {
        match self.better_comes {
            true => self.until_us,
            false => self.since_us,
        }
    }

    /// How long no word had come each time the model said that they were in the middle of it.
    fn waited(&self) -> Vec<Duration> {
        let since = self.quiet_since();
        let waited = self.waited_us.iter().filter(|at| **at > since);
        waited.map(|at| Duration::from_micros(at - since)).collect()
    }

    /// `heard` has the very words that its reader told before, and it isn't known to be another voice that spoke since.
    fn says_the_same(&self, heard: &HearingLine) -> bool {
        let before = self.readings[reader(heard)].as_ref();
        no_word_since(before.unwrap_or(&self.heard), heard)
    }

    /// `words`, a line's first reading, are the ones this pause's better words came for: the same sound, read worse.
    fn read_better(&self, words: &str) -> bool {
        let first = self.readings[0]
            .as_ref()
            .and_then(|first| first.words.as_deref());
        !self.over
            && self.heard.again == Some(ReadAgain::Better)
            && first.is_some_and(|first| same_words(first, words))
    }

    /// How the first reader's words open at this pause, if with the lamp's name, for a line that ends in it with `words`,
    /// the better ones: that reader is worse at the name.
    fn named_first(&self, words: &str) -> Option<asked::Opening> {
        let better = self.heard.again == Some(ReadAgain::Better)
            && same_words(self.heard.words.as_deref().unwrap_or_default(), words);
        let first = self.readings[0].as_ref().filter(|_| better && !self.over)?;
        let opening = asked::opening_of(first.words.as_deref()?, first);
        (opening.names && !opening.mention).then_some(opening)
    }

    /// The final line can repeat the first reading while the second one is on
    /// its way. Keep the reply already begun for that second reading too.
    fn answered_words(&self, end: &HearingLine) -> bool {
        let Some(words) = end.words.as_deref() else {
            return false;
        };
        self.heard
            .words
            .as_deref()
            .is_some_and(|before| same_words(before, words))
            || (self.heard.again == Some(ReadAgain::Better)
                && end.again == Some(ReadAgain::Coming)
                && self
                    .room
                    .as_ref()
                    .is_some_and(|room| room.asked_with(words)))
    }
}

/// A pause before the newest, with fewer words: whoever called may have been done there, before somebody else spoke on.
#[derive(Debug)]
struct Own {
    heard: HearingLine,
    until_us: u64,
    since_us: u64,
    waited_us: Vec<u64>,
    /// The model said that they had finished with these words.
    done: bool,
    /// It was to say so of them, or that they hadn't, and may not have.
    was_asked: bool,
    /// It was being asked as they spoke on: the answer is still one about these words.
    open: bool,
    /// It is being asked now.
    asked: bool,
}

impl Own {
    fn of(pause: &Pause) -> Self {
        Self {
            heard: pause.heard.clone(),
            until_us: pause.until_us,
            since_us: pause.quiet_since(),
            waited_us: pause.waited_us.clone(),
            done: pause.done,
            was_asked: pause.asked_of.is_some(),
            open: pause.asked && !pause.behind,
            asked: false,
        }
    }

    /// The model has said of these words that they were whole, or that they weren't: the last of them were theirs.
    fn is_theirs(&self) -> bool {
        self.done || !self.waited_us.is_empty()
    }

    fn is_asked(&self) -> bool {
        self.open || self.asked
    }
}

/// A pause to ask the model about ([`Call::pauses_to_ask`]).
#[derive(Debug, PartialEq, Eq)]
pub struct AtAPause {
    /// The line as it stood, with its words so far.
    pub line: HearingLine,
    pub until_us: u64,
    /// Since when no word came: before `until_us` where only a sound without one was heard since.
    pub since_us: u64,
    /// How long no word had come each time the model said they were in the middle of it.
    pub waited: Vec<Duration>,
    /// The words at a pause before this one, if the model had said there that they had finished: more words came since.
    pub said_done: Option<String>,
    /// Nothing was asked of this pause yet.
    pub first: bool,
    /// The answer is begun now, beside the questions: the lamp may well be meant ([`Call::may_be_meant`]), and it wasn't begun here yet.
    pub begins: bool,
    /// Ask too whom it was said to: nothing else calls it, and that wasn't asked yet.
    pub to_whom: bool,
    /// They had finished with these very words at a pause before: that isn't asked again.
    pub finished: bool,
    /// Whether they have finished is asked later, if these words are for the lamp.
    pub waits: bool,
    /// Nobody could say whom they are for: whether they have finished is asked all the same, and nobody waits for it.
    pub unanswered: bool,
}

/// What the model is asked about a line. Each question belongs to what it is about, and is closed with it
/// ([`Call::still_asks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// Whom the line, which is over, was said to: by its better reading's words, or by its first ones.
    Whom { better: bool },
    /// The same of its words at the pause that began then.
    WhomAtAPause(u64),
    /// Whether they have finished at that pause: of words for the lamp, or beside whom they were said to where a talk is open.
    Finished(u64),
    /// Whether its words so far are for the lamp, as they speak on.
    /// The number says which of those asked of that line: an older one's answer is none to it.
    SoFar(u32),
}

/// A line as `hearing/turn` gave it.
#[derive(Debug)]
struct Line {
    id: String,
    start_us: u64,
    judged: bool,
    /// Begun while the lamp spoke.
    over_words: bool,
    /// Its body moved or a skill ran as it began, or before it ended: the
    /// lamp turns to who speaks, and they say stop.
    over_a_move: bool,
    /// When it was last said to be open. Given up by its beginning, a line of 97 s that read "Hello, Lamp" and a question was
    /// not called: it had been judged without a word (#13196, 30 Dec).
    open_us: u64,
    /// When it ended, once said.
    ended_us: Option<u64>,
    /// When its first words came, while it was still open.
    read_us: Option<u64>,
    /// Last speech, which can precede the report of a split beside a radio.
    spoke_until_us: Option<u64>,
    /// What the model said of it, once asked.
    answer: Option<Answer>,
    said_to: Option<pai_msgs::SaidTo>,
    /// It was told as a call by the name's sound, and its words didn't bear that out. The lamp takes itself for spoken to until that is told:
    /// once the judge has said at a pause that it isn't for it, whoever it is for, or when the line is settled.
    taken_back: bool,
    /// Its words since that sound were for the lamp, as the model said of them: it isn't asked again.
    for_it_so_far: bool,
    /// The first words told since that sound. The reader is behind the voice, so they are the name's own: of 213 calls it was written there as
    /// something else in 18, "Thailand" (Builder 4 on #13122, 29 Dec). They don't say whom the rest is for.
    at_the_sound: Option<String>,
    /// The newest sound of its name that those words came behind.
    sounded_us: Option<u64>,
    /// Its words so far were said to somebody else, as was told last ([`Call::to_others`]).
    to_others: bool,
    /// The line as it was over, with its words: until it is settled, or, where only the model called it, until its better
    /// words come.
    over: Option<HearingLine>,
    /// Its better words are still to come: what the model says of the first ones doesn't settle it.
    better_comes: bool,
    /// They were there at its last pause already, so nobody is asked about the first ones.
    better_known: bool,
    /// It is judged by its better words.
    better: bool,
    /// How its words open.
    opening: asked::Opening,
    /// One of its readings had its name, though a later one may not.
    written: bool,
    /// How the first reader's words opened when they last opened with "Lamp", while the line was open.
    named_first: Option<asked::Opening>,
    /// Up to when its words are read, while it is open: a sound of the name before that is judged by them.
    words_until_us: Option<u64>,
    /// Who opened it, when its words are read (contract 0.114): typed on the
    /// lamp itself, by a hand or by a paired computer, it is for the lamp.
    opened: Option<OpenedBy>,
    /// The stop or pause heard in it so far.
    asked: Option<CallKind>,
    /// That pause was a hearing that couldn't say "stop" from "wait", and
    /// its words haven't told yet.
    unsure: bool,
    /// When a model last heard a stop or a pause in it.
    stop_at_us: Option<u64>,
    /// What that was isn't known yet. Only an open sound can cause a new stop.
    sound_open: bool,
    /// Already acted on at the pause. The final question about the same words
    /// gets the sound too, but its answer can only confirm or release it.
    reconsider: Option<CallKind>,
    /// How it was called, once judged, and the name's score.
    called: Option<(Called, Option<f32>)>,
    /// It is over, its words read if it had any: once judged, its settled
    /// verdict is said, once.
    heard: bool,
    /// It is over and no word was in it: a sound, not something said.
    wordless: bool,
    /// Its words couldn't be read.
    unread: bool,
    /// Said while the lamp slept, its ears open by its name (`like_its_name`).
    asleep: bool,
    /// While it is open, its words so far have the lamp's name as a call, and more behind it than a stop or a "wait"; and whether that was said
    /// (`call/verdict`'s `name_read`).
    name_read: bool,
    name_read_said: bool,
    /// Its words so far have the name in them, whether as a call or not; and more behind it than a stop or a "wait".
    has_name: bool,
    asks_behind_name: bool,
    /// By `hearing/turn` it is over, and nobody said a word in it.
    no_word: bool,
    settled: bool,
    /// It was said, early, that only the model can still call it, and the model is asked.
    waits: bool,
    /// Its name was said on a verdict (`kind` `start`).
    named: bool,
    /// The last pause in it, and, once the line is over, only one with the same words.
    pause: Option<Pause>,
    /// Its pauses before that one, from the last of which it is known that all of its words were theirs ([`Own`]). Of the newest here
    /// it is asked whether they had finished, once others follow.
    own: Vec<Own>,
    /// By the words at a pause others have spoken on after whoever called, and the line is the lamp's: so it stays.
    followed: bool,
    /// The pauses at which the model is asked of a stop word in it too: `until_us`, and up to where
    /// its words go.
    word_asks: Vec<(u64, u64)>,
    /// What it said of the words up to there.
    word_said: Option<(u64, Answer)>,
    /// Every stop word in it up to here is known.
    words_known_us: u64,
    /// The line with the newest words of it, while they speak on, that nobody was asked about yet.
    so_far: Option<HearingLine>,
    /// The model is asked about words before those ([`Call::so_far_to_ask`]).
    so_far_asked: bool,
    /// How many times they were asked about.
    so_far_number: u32,
    /// Its words so far sounded as if they were for the lamp.
    seems: bool,
    /// At the last look `pai-hear` had told all of it, and its last message wasn't here ([`Call::never_told`]).
    missed: bool,
    /// The internet couldn't be reached as it began (`robot/online`): no words will come to settle a sound of the name.
    offline: bool,
}

/// A stop word heard over something to stop, until it is known what it was.
#[derive(Clone, Debug)]
struct Word {
    /// Which one ([`pai_msgs::StopHeard::word_us`]).
    at_us: u64,
    /// The line it was said in, once that has begun.
    line: Option<String>,
    /// The model is asked what it was, by the sound it was heard in.
    asked: bool,
    /// The lamp moved as it was heard: with nobody to say what it was, the arm stops.
    over_a_move: bool,
}

/// A stop or a pause a model heard before its line had begun.
#[derive(Clone, Copy, Debug)]
struct BeforeALine {
    kind: CallKind,
    unsure: bool,
    of_words: bool,
    at_us: u64,
}

/// Was the lamp called? Fed what is read, it gives each line's verdict
/// once ([`Call::take`]).
#[derive(Debug, Default)]
pub struct Call {
    lines: VecDeque<Line>,
    /// `robot/online` said last that the internet can't be reached.
    offline: bool,
    /// Each hearing of the name: when it began, and its score.
    hearings: VecDeque<(u64, f32)>,
    /// Of those of them, by when they began, of which the ears could tell it: whether it was a greeting with the name ([`NameHeard::greeted`]).
    greeted: VecDeque<(u64, bool)>,
    /// Those of them, by when they began, that lay in no words of the lamp's own, as was known when they were told.
    not_its_own: VecDeque<u64>,
    /// Which hearing the newest is of ([`NameHeard::hearing`]), how many of `hearings` are of it, and whether its last word is still to come.
    hearing: u64,
    of_it: usize,
    rises: bool,
    /// When each tap that calls was let go.
    taps: VecDeque<u64>,
    /// When its name, called while it slept, woke it last.
    woke_us: Option<u64>,
    /// When what the gate last asked to stop for was: a stop said, or the hand that asked it.
    stopped_us: Option<u64>,
    /// Where the lamp's words last ended, played to their end or cut, by the voice's own clock.
    words_ended_us: Option<u64>,
    /// The lamp speaks now (`voice/state`).
    speaking: bool,
    /// The ask whose line plays now, unseen on `voice/state` ([`Call::unshown`]).
    unshown: Option<String>,
    /// When the lamp was last seen speaking.
    speaking_seen_us: Option<u64>,
    /// When the speech going on began.
    speech_began_us: Option<u64>,
    /// When its body last moved or a skill last ran.
    acted_us: Option<u64>,
    /// The words that the first reading of their sound settled, until the better one is there, which says nothing of them. One can be said
    /// again before that ("Stop. Stop!").
    known_first_us: Vec<u64>,
    /// The last stop or pause a model heard before its line had begun.
    before_a_line: Option<BeforeALine>,
    /// The newest word heard over a move while the lamp said nothing, which may be let go before its sound is read.
    over_a_move_us: Option<u64>,
    /// The stop words heard that aren't known yet for what they were, the oldest first.
    words: VecDeque<Word>,
    /// Up to where `pai-hear` has decided about what it heard.
    listened_us: u64,
    /// The newest stop word read, or found in what the gate holds for.
    newest_word_us: u64,
    /// A word the gate holds for that wasn't read, as the last look found it.
    missed_us: Option<u64>,
    /// Verdicts to say beside each line's first: a stop, a pause, or a line
    /// that asked more than the stop heard in it.
    more: Vec<CallVerdict>,
    /// Lines to ask the model about.
    to_ask: Vec<String>,
    /// Lines whose pause to ask it about.
    pauses: Vec<String>,
    /// Lines in which the lamp was called while somebody else spoke on, not yet asked about.
    beside: Vec<HearingLine>,
    /// Those read better since they were asked about.
    better: Vec<String>,
    /// No talk with the lamp is open, as the room said at the pause last asked about.
    no_talk: bool,
    /// It is known that a talk with the lamp is open ([`Pause::is_let_go`]).
    in_a_talk: bool,
    /// Why the last pause over what the lamp says or does was told as no stop, for the journal ([`Self::no_stop_at_a_pause`]).
    no_stop: Option<String>,
}

impl Call {
    pub fn new() -> Self {
        Self::default()
    }

    /// A line's state on `hearing/turn`: a line not seen before begins at
    /// `since_us`, unless it is first seen ended.
    pub fn turn(&mut self, line: &str, state: TurnState, since_us: u64) {
        if let Some(known) = self.lines.iter_mut().find(|known| known.id == line) {
            if state == TurnState::Ended {
                known.ended_us.get_or_insert(since_us);
            } else if state != TurnState::Pausing
                && let Some(pause) = &mut known.pause
            {
                // A short line can begin, as it was noticed, after its last word.
                pause.over |= since_us > pause.until_us.max(known.start_us);
            }
            return;
        }
        // A model can hear "stop" before the voice is sure someone speaks.
        // The line it was the start of asked it.
        let asked = self.before_a_line.take_if(|heard| since_us <= heard.at_us);
        for word in &mut self.words {
            if word.line.is_none() && !word.asked && since_us <= word.at_us {
                word.line = Some(line.to_owned());
            }
        }
        self.lines.push_back(Line {
            id: line.to_owned(),
            start_us: since_us,
            open_us: since_us,
            // Its sound is gone: nothing waits on its verdict.
            judged: state == TurnState::Ended,
            over_words: self.spoke_at(since_us) || asked.is_some_and(|heard| heard.of_words),
            over_a_move: self.acts(since_us) || asked.is_some_and(|heard| !heard.of_words),
            ended_us: None,
            read_us: None,
            spoke_until_us: None,
            answer: None,
            said_to: None,
            taken_back: false,
            for_it_so_far: false,
            at_the_sound: None,
            sounded_us: None,
            to_others: false,
            over: None,
            better_comes: false,
            better_known: false,
            better: false,
            opening: asked::Opening::default(),
            written: false,
            named_first: None,
            words_until_us: None,
            opened: None,
            asked: asked.map(|heard| heard.kind),
            unsure: asked.is_some_and(|heard| heard.unsure),
            stop_at_us: asked.map(|heard| heard.at_us),
            sound_open: asked.is_some(),
            reconsider: None,
            called: None,
            heard: false,
            wordless: false,
            unread: false,
            asleep: false,
            name_read: false,
            name_read_said: false,
            has_name: false,
            asks_behind_name: false,
            no_word: false,
            settled: false,
            waits: false,
            named: false,
            pause: None,
            own: Vec::new(),
            followed: false,
            word_asks: Vec::new(),
            word_said: None,
            words_known_us: 0,
            so_far: None,
            so_far_asked: false,
            so_far_number: 0,
            seems: false,
            missed: false,
            offline: self.offline,
        });
        while self.lines.len() > LINES_KEPT {
            self.lines.pop_front();
        }
        self.take_back_pauses();
    }

    /// What `robot/online` says: false is offline, none is not known.
    pub fn online(&mut self, online: Option<bool>) {
        self.offline = online == Some(false);
    }

    /// `line` was said to be open still at `at_us`: its words may yet come.
    pub fn still_open(&mut self, line: &str, at_us: u64) {
        if let Some(known) = self.lines.iter_mut().find(|known| known.id == line) {
            known.open_us = known.open_us.max(at_us);
        }
    }

    /// Whether `line` is one of those remembered.
    pub fn knows(&self, line: &str) -> bool {
        self.lines.iter().any(|known| known.id == line)
    }

    /// Whether an answer to `question` about `line` would still say anything: not of a pause they have spoken on after, nor
    /// whether they have finished with a line that is over.
    /// Whom a line that is over was said to is told to the talk's memory too, whether it is one of those remembered here or not.
    pub fn still_asks(&self, line: &str, question: Question) -> bool {
        let Some(line) = self.lines.iter().find(|known| known.id == line) else {
            return matches!(question, Question::Whom { .. });
        };
        let at_pause = |at: u64| (line.pause.as_ref()).is_some_and(|pause| pause.until_us == at);
        // Whether they have finished is asked of the words: a sound without one leaves it as it is.
        let of_its_words = |at: u64| (line.pause.as_ref()).is_some_and(|pause| pause.is_of(at));
        match question {
            // What was said of the first reading's words says nothing of the better ones.
            Question::Whom { better } => line.better == better,
            // Of a stop word it says enough also where the line has gone on since.
            Question::WhomAtAPause(at) => {
                at_pause(at) || line.word_asks.iter().any(|(of, _)| *of == at)
            }
            Question::Finished(at) => {
                // In a line that calls the lamp, what was asked before they spoke on says whose the words until then were.
                // Once others follow, what is asked of theirs is asked to the end, whatever made the line the lamp's.
                let own = |own: &Own| own.asked || own.open && line.calls();
                let own = (line.own.iter()).any(|one| one.until_us == at && own(one));
                (of_its_words(at) || own) && !line.heard && line.ended_us.is_none()
            }
            // One that was asked before the sound called is about the words before it, and is let go ([`Self::take`]), as is one that a
            // pause with words has overtaken.
            Question::SoFar(number) => {
                let open = !line.judged || line.by_sound_alone();
                open && line.so_far_asked
                    && number == line.so_far_number
                    && line.asked.is_none()
                    && !line.heard
            }
        }
    }

    /// Lines whose words are in and need an addressee or a spelling confirmed.
    /// Drained, so ask after each [`Call::take`].
    pub fn to_ask(&mut self) -> Vec<String> {
        std::mem::take(&mut self.to_ask)
    }

    /// The open lines in which the lamp was called while somebody else spoke on, as they came, to ask the model whose words
    /// are whose. Drained.
    pub fn whose_words_to_ask(&mut self) -> Vec<HearingLine> {
        std::mem::take(&mut self.beside)
    }

    /// Whether the answer to `line` is begun before it is known whom it is for: a talk is open, its name was heard in it, or nearly, or it is
    /// known already. Of what people say to each other nine in ten were thrown away, 3,028 answers in a morning (#13122, 29 Dec). Said to the
    /// lamp out of nothing, a line has its answer begun with the yes.
    pub fn may_be_meant(&self, line: &str) -> bool {
        let line = self.lines.iter().find(|known| known.id == line);
        let known = |line: &Line| line.judged || line.unsure || line.is_held();
        !self.no_talk || line.is_none_or(known)
    }

    /// Whether there is a pause or a line to ask about: only then it matters what the room is told as ([`Call::no_talk_is_open`]).
    pub fn is_to_ask(&self) -> bool {
        self.is_at_a_pause() || !self.to_ask.is_empty() || !self.better.is_empty()
    }

    fn is_at_a_pause(&self) -> bool {
        !self.pauses.is_empty()
    }

    /// Whether the room says that no talk with the lamp is open. Where nobody can tell, both questions go out at once.
    pub fn no_talk_is_open(&mut self, none: bool) {
        self.no_talk = none;
    }

    /// A talk is open, and would be without the line that is being said (contract 0.560). Where the world can't say, neither is so.
    pub fn a_talk_is_open(&mut self, open: bool) {
        self.in_a_talk = open;
    }

    /// Which question about its words so far `line` had last ([`Question::SoFar`]).
    pub fn so_far_number(&self, line: &str) -> u32 {
        let line = self.lines.iter().find(|known| known.id == line);
        line.map_or(0, |line| line.so_far_number)
    }

    /// The pauses to ask the model about, drained: ask after each [`Call::take`].
    ///
    /// Of a line that nothing has called, with no talk open, it is asked first whom the words are for, and whether they have
    /// finished only once they are the lamp's: 84 of 100 such questions were of lines for somebody else, where the answer changes
    /// nothing (#13122, 29 Dec). It goes by each pause anew: who called the lamp since is asked both at once.
    pub fn pauses_to_ask(&mut self) -> Vec<AtAPause> {
        let mut ask = Vec::new();
        for line in self.lines.iter().filter(|line| !line.heard) {
            let known = |pause: &Pause| {
                let theirs = matches!(pause.to, ToWhom::Asked | ToWhom::Said(Answer::NotForIt));
                // By the sound of its name alone, they are speaking again: the next pause is asked about.
                pause.behind && (line.judged && !line.by_sound_alone() || !theirs)
            };
            if line.pause.as_ref().is_some_and(known) {
                to_ask_at(&mut self.pauses, &line.id);
            }
        }
        for id in std::mem::take(&mut self.pauses) {
            let Some(line) = self
                .lines
                .iter_mut()
                .find(|line| line.id == id && !line.heard && line.ended_us.is_none())
            else {
                continue;
            };
            let Some(pause) = &mut line.pause else {
                continue;
            };
            let was_behind = std::mem::take(&mut pause.behind);
            let to_whom =
                (!line.judged || line.unsure) && pause.to == ToWhom::NotKnown && !was_behind;
            if to_whom {
                pause.to = ToWhom::Asked;
                if line.unsure {
                    line.word_asks.push((pause.until_us, pause.listened_us));
                }
            }
            let finished = pause.done && !pause.better_comes;
            let theirs = matches!(pause.to, ToWhom::Asked | ToWhom::Said(Answer::NotForIt));
            let waits = self.no_talk && !line.judged && !line.unsure && theirs && !finished;
            pause.behind = waits;
            if waits && !to_whom {
                continue;
            }
            let first = !pause.middle && !pause.asked && !was_behind;
            let is_the_lamps = line.judged
                || matches!(pause.to, ToWhom::Said(Answer::ForTheLamp | Answer::ByName));
            let begins = !waits && (first || was_behind && is_the_lamps);
            pause.asked = true;
            let now = pause.heard.words.as_deref().unwrap_or_default();
            // Read otherwise since, nobody can say which words came behind it.
            let said_done = (line.own.iter().rev().find(|own| own.done))
                .and_then(|own| own.heard.words.clone())
                .filter(|words| asked::goes_on_behind(now, words));
            if !waits {
                pause.asked_of = Some(pause.heard.clone());
                // Its service has the one question, and not yet this one.
                pause.taken &= !was_behind;
            }
            ask.push(AtAPause {
                line: pause.heard.clone(),
                until_us: pause.until_us,
                since_us: pause.quiet_since(),
                waited: pause.waited(),
                said_done,
                first,
                begins,
                to_whom,
                finished,
                waits,
                unanswered: was_behind && pause.to == ToWhom::NotKnown,
            });
        }
        // Others have spoken on: whether whoever called has finished goes by their own words, and by how long they said no more.
        for line in self
            .lines
            .iter_mut()
            .filter(|line| line.goes_by_their_own())
        {
            if let Some(own) = line.own.last_mut().filter(|own| !own.asked) {
                own.asked = true;
                let waited = own.waited_us.iter().filter(|at| **at > own.since_us);
                ask.push(AtAPause {
                    line: own.heard.clone(),
                    until_us: own.until_us,
                    since_us: own.since_us,
                    waited: waited
                        .map(|at| Duration::from_micros(at - own.since_us))
                        .collect(),
                    said_done: None,
                    first: false,
                    begins: false,
                    to_whom: false,
                    finished: own.done,
                    waits: false,
                    unanswered: false,
                });
            }
        }
        ask
    }

    /// The lines read better at the pause they are in, or with a voice known since, drained: the answer begun there was to
    /// other words. Whether they have finished was asked, and isn't asked again.
    pub fn read_better(&mut self) -> Vec<HearingLine> {
        let better = std::mem::take(&mut self.better);
        let still = |id: &String| {
            let line = self
                .lines
                .iter()
                .find(|line| line.id == *id && !line.heard)?;
            line.pause.as_ref().map(|pause| pause.heard.clone())
        };
        better.iter().filter_map(still).collect()
    }

    /// `heard`, a line still open, came with what they had said when they paused. The same pause again
    /// says that they are quiet still and it was another voice that spoke: a radio's.
    /// The one told last is the line's newest, though it be an earlier moment: beside a radio, what the
    /// asker said is told alone once their voice is gone, which can be before the line's last quiet.
    fn paused(&mut self, heard: &HearingLine) {
        // They open with the name, but the line is whoever's was speaking before it.
        if heard.since_name {
            self.turn(&heard.line, TurnState::Speaking, heard.start_us);
            self.beside.push(heard.clone());
            return;
        }
        self.opens_so_far(heard);
        let Some(until_us) = heard.until_us else {
            self.goes_on(heard);
            return;
        };
        self.turn(&heard.line, TurnState::Speaking, heard.start_us);
        let line = self.lines.iter_mut().find(|line| line.id == heard.line);
        let Some(line) = line.filter(|line| !line.heard) else {
            return;
        };
        if let Some(pause) = (line.pause.as_mut()).filter(|pause| pause.until_us == until_us) {
            if heard.again == Some(ReadAgain::Better) {
                let words = |line: &HearingLine| line.words.clone().unwrap_or_default();
                let voice = |line: &HearingLine| line.sound.as_ref().and_then(|sound| sound.voice);
                let same = same_words(&words(&pause.heard), &words(heard))
                    && voice(&pause.heard) == voice(heard);
                // With another word than at the pause before, the silence is this one's alone.
                if !pause.says_the_same(heard) {
                    pause.since_us = until_us;
                    pause.waited_us.clear();
                    pause.done = false;
                    pause.others_follow = None;
                }
                pause.better_comes = false;
                pause.readings[reader(heard)] = Some(heard.clone());
                pause.heard = heard.clone();
                // Not asked at all yet, it is asked with these, and the answer begun on them.
                let first = !pause.middle && self.pauses.contains(&heard.line);
                if !same && !first {
                    self.better.push(heard.line.clone());
                }
                // What was said of these words before waited for this reading alone.
                if pause.done && pause.asked {
                    to_ask_at(&mut self.pauses, &heard.line);
                }
                return;
            }
            if std::mem::take(&mut pause.over) && !pause.asked {
                to_ask_at(&mut self.pauses, &heard.line);
            }
            return;
        }
        let before = line.pause.take();
        let other = before.as_ref();
        let is_new = |before: &&Pause| !line.followed && !before.says_the_same(heard);
        // Of words that others spoke in, as was said before anybody knew that the line is the lamp's, the last aren't theirs.
        if let Some(before) = other
            .filter(is_new)
            .filter(|before| before.others_follow.is_none())
        {
            let own = Own::of(before);
            if own.is_theirs() {
                line.own.clear();
            } else if !own.was_asked {
                // Of people nobody asks about, only the last pause.
                line.own.pop_if(|last| !last.was_asked);
            }
            line.own.push(own);
        }
        let before = before.filter(|before| before.says_the_same(heard));
        let done = before.as_ref().is_some_and(|before| before.done);
        let (since_us, waited_us, mut readings) = before
            .map_or((until_us, Vec::new(), [None, None]), |before| {
                (before.since_us, before.waited_us, before.readings)
            });
        let by = reader(heard);
        readings[by] = Some(heard.clone());
        line.pause = Some(Pause {
            done,
            heard: heard.clone(),
            until_us,
            listened_us: until_us.max(self.listened_us),
            to: ToWhom::NotKnown,
            said_to: None,
            room: None,
            better_comes: by == 0 && readings[1].is_some(),
            readings,
            since_us,
            waited_us,
            asked_of: None,
            middle: false,
            over: false,
            asked: false,
            behind: false,
            said_us: None,
            unwaited: false,
            taken: false,
            others_follow: None,
        });
        to_ask_at(&mut self.pauses, &heard.line);
        // The sound was the first sign. Where these words don't bear it out, whom they are for is asked here, as of any line.
        let worded = heard.words.as_ref().is_some_and(|words| !words.is_empty());
        if worded && let Some(index) = self.lines.iter().position(|line| line.id == heard.line) {
            // This pause's answer is newer than any that is still to come of the words before it.
            let line = &mut self.lines[index];
            if line.by_sound_alone() {
                (line.so_far, line.so_far_asked) = (None, false);
            }
            self.lines[index].words_until_us = Some(until_us);
            self.was_another_name(index);
        }
    }

    /// The words at a pause are a stop or a "wait" and nothing else, over what the lamp says or does: said there and then, by
    /// the very reading that tells at the line's end ([`asked::stop_or_pause`]). Whom they are for was asked first, and four of
    /// eleven stops were told as said to others, so the voice spoke on (Reviewer 1 on #13080, 29 Dec). If they go on, the whole
    /// line has the last word.
    fn stops_at_a_pause(&mut self, heard: &HearingLine, now_us: u64) {
        self.no_stop = None;
        let spoken = is_spoken(heard) && !heard.since_name;
        let kind = (heard.words.as_deref())
            .filter(|_| spoken)
            .and_then(asked::stop_or_pause);
        let Some(until_us) = heard.until_us else {
            return;
        };
        let Some(index) = self.lines.iter().position(|line| line.id == heard.line) else {
            return;
        };
        let line = &self.lines[index];
        let pause = (line.pause.as_ref()).filter(|pause| pause.until_us == until_us);
        let told = line.stops()
            && matches!((line.asked, kind), (Some(asked), Some(kind)) if asked == kind || asked == CallKind::Stop);
        let over = line.over_words || line.over_a_move;
        let anew = self.speaks_anew(index);
        let why = match (kind, pause) {
            _ if !over => "nothing to stop",
            _ if line.heard => "the line is over",
            _ if told || (kind.is_none() && line.stops()) => return,
            (None, _) if !spoken => "not spoken, or read since the name",
            (None, _) => "not a stop or a wait alone",
            (_, None) => "no pause at that point",
            _ if anew => "the lamp speaks anew",
            (Some(kind), Some(pause)) => {
                let up_to_us = pause.listened_us;
                self.known_in(index, up_to_us, Answer::Asks(kind), now_us);
                return;
            }
        };
        // How many words and which flags, never which words: a stop missed at a pause told nothing of why (k3#2, k3#6, 31 Dec).
        let words = heard.words.as_deref().unwrap_or_default();
        self.no_stop = over.then(|| {
            format!(
                "line {} paused with {} words, no stop: {why} (over its words {}, over a move {}, speaks anew {anew}, since the name {})",
                heard.line,
                words.split_whitespace().count(),
                line.over_words,
                line.over_a_move,
                heard.since_name
            )
        });
    }

    /// Why the pause just read, over what the lamp says or does, was no stop: once, for the journal. None where it was one, or
    /// there was nothing to stop.
    pub fn no_stop_at_a_pause(&mut self) -> Option<String> {
        self.no_stop.take()
    }

    /// Whether the lamp has begun to say something since the line at `index` began, and no stop was heard in that line before.
    fn speaks_anew(&self, index: usize) -> bool {
        let line = &self.lines[index];
        let since = |began_us: u64| began_us > line.start_us;
        line.asked.is_none() && self.speaks() && self.speech_began_us.is_some_and(since)
    }

    /// The words of `heard`, a line still open, call the lamp as soon as they open with its name, as the
    /// name's sound does (contract 0.350): `pai-hear` reads the line better meanwhile, and the lamp looks
    /// up while they still speak. An open line has only words that are settled (contract 0.158), and the
    /// whole ones have the last say ([`Call::words`]).
    fn opens_so_far(&mut self, heard: &HearingLine) {
        let Some(words) = heard.words.as_deref().filter(|_| is_spoken(heard)) else {
            return;
        };
        let opening = asked::opening_of(words, heard);
        if opening.names && !opening.mention {
            self.turn(&heard.line, TurnState::Speaking, heard.start_us);
        }
        let line = self.lines.iter_mut().find(|line| line.id == heard.line);
        if let Some(line) = line.filter(|line| !line.heard) {
            // As it is written, and not nearly: "Hey Lam, can you" may end as "Hey Lan, can you pass me that?".
            let named = opening.names && !opening.mention && pai_msgs::address::has_name(words);
            if named && reader(heard) == 0 {
                line.named_first = Some(opening);
            }
            line.has_name = pai_msgs::address::has_name(words);
            line.asks_behind_name = asked::asks_behind_its_name(words);
            line.name_read = opening.written && line.asks_behind_name;
            line.opens(opening);
        }
    }

    /// `heard`, a line still open, has new words, and they speak on.
    fn goes_on(&mut self, heard: &HearingLine) {
        if heard.words.is_none() || !is_spoken(heard) {
            return;
        }
        self.turn(&heard.line, TurnState::Speaking, heard.start_us);
        let Some(index) = self.lines.iter().position(|line| line.id == heard.line) else {
            return;
        };
        let sounded_us = self.sounded_last(&self.lines[index]);
        let line = &mut self.lines[index];
        if line.heard {
            return;
        }
        if line.by_sound_alone() && (line.at_the_sound.is_none() || line.sounded_us != sounded_us) {
            // Called once more behind other words: what was asked of those says nothing of it.
            (line.so_far, line.so_far_asked, line.for_it_so_far) = (None, false, false);
            line.sounded_us = sounded_us;
            line.at_the_sound.clone_from(&heard.words);
            return;
        }
        // The same words with a stop behind them, or written large, are none beyond the first ones.
        let first = line.at_the_sound.as_deref();
        let words = heard.words.as_deref().unwrap_or_default();
        if first.is_none_or(|first| !same_words(first, words)) {
            line.so_far = Some(heard.clone());
        }
    }

    /// The open lines nothing has called yet, with their words so far, to ask whether they are for the lamp: each with the
    /// newest there are, once what was asked before is answered, and no more after a yes, or while the judge has it for somebody
    /// else's. So are those that only the sound of its name has called, with words that came since: who talks on without a pause gives the
    /// judge no moment to say whose they are, and the lamp took itself for spoken to for a minute (29 Dec, #13122). Ask after each
    /// [`Call::take`].
    pub fn so_far_to_ask(&mut self) -> Vec<HearingLine> {
        let open = |line: &&mut Line| {
            let seen = line.seems || line.to_others;
            let known = if line.by_sound_alone() {
                line.for_it_so_far
            } else {
                line.judged || seen
            };
            !(known || line.heard || line.asked.is_some() || line.so_far_asked)
                && line.ended_us.is_none()
        };
        let mut ask = Vec::new();
        for line in self.lines.iter_mut().filter(open) {
            if let Some(so_far) = line.so_far.take() {
                line.so_far_asked = true;
                line.so_far_number += 1;
                ask.push(so_far);
            }
        }
        ask
    }

    /// Whether the words of `line` so far were for the lamp, as the model said by `now_us`; none if it said nothing, or can't tell whom they were for. A yes is told, and stands
    /// until the judge knows better or the line is settled. A no takes back a call by the sound alone, unless its name has been written
    /// meanwhile; of any other line it says nothing.
    pub fn answered_so_far(&mut self, line: &str, for_it: Option<bool>, now_us: u64) {
        let Some(index) = self.lines.iter().position(|known| known.id == line) else {
            return;
        };
        let line = &mut self.lines[index];
        if !std::mem::take(&mut line.so_far_asked) {
            return;
        }
        if line.by_sound_alone() {
            // Of words that have come meanwhile the yes says nothing.
            line.for_it_so_far = for_it == Some(true) && line.so_far.is_none();
            if for_it == Some(false) && !line.heard && line.asked.is_none() {
                line.words_until_us = line.words_until_us.max(line.sounded_us);
                self.was_another_name(index);
                let line = &mut self.lines[index];
                if std::mem::take(&mut line.taken_back) {
                    self.more.push(verdict_on(line, false, now_us));
                }
            }
            return;
        }
        if for_it == Some(true) && !line.judged && line.asked.is_none() {
            line.seems = true;
            self.more.push(verdict_on(line, false, now_us));
        }
    }

    /// What the model said at `now_us` of the pause at `until_us` in `line`: whether they had
    /// finished, when they had been quiet for `quiet`. Gives what to tell the voice, if the line is
    /// still open. Not finished and all quiet since, it is asked again, and told that it waited. Of words that were said
    /// to nobody here it doesn't matter whether they have finished: how it sounded decides ([`Call::is_nobodys`]).
    pub fn finished(
        &mut self,
        line: &str,
        until_us: u64,
        quiet: Duration,
        finished: Finished,
        now_us: u64,
    ) -> Option<CallPause> {
        let line = self.lines.iter_mut().find(|known| known.id == line)?;
        let asked_us = until_us + quiet.as_micros() as u64;
        if let Some(own) = (line.own.last_mut()).filter(|own| own.asked && own.until_us == until_us)
        {
            if line.heard || line.ended_us.is_some() {
                return None;
            }
            own.asked = false;
            if finished == Finished::No {
                own.waited_us.push(asked_us);
                return None;
            }
            // It is time to say something, and nobody said that they had finished; or nobody can say: that is so of all of the line.
            let at = match own.done && finished == Finished::Yes {
                true => until_us,
                false => line.pause.as_ref()?.until_us,
            };
            // Said once. If the line is still open after that, it is judged as ever.
            line.own.clear();
            to_ask_at(&mut self.pauses, &line.id);
            return Some(CallPause {
                theirs: None,
                to_others: None,
                others_follow: false,
                leaves: None,
                line: line.id.clone(),
                until_us: at,
                finished,
                at_us: now_us,
            });
        }
        let of_these = |own: &Own| own.open && own.until_us == until_us;
        if let Some(at) = line.own.iter().position(of_these) {
            let own = &mut line.own[at];
            own.open = false;
            if finished == Finished::No {
                own.waited_us.push(asked_us);
            }
            if own.is_theirs() {
                line.own.drain(..at);
            }
            return None;
        }
        let pause = (line.pause.as_mut()).filter(|pause| pause.is_of(until_us))?;
        if line.heard || line.ended_us.is_some() {
            return None;
        }
        // Said of the pause before a sound without a word: this one is being asked about for itself.
        if pause.until_us != until_us && (finished != Finished::Yes || pause.better_comes) {
            if finished == Finished::No {
                pause.waited_us.push(asked_us);
            }
            return None;
        }
        let until_us = pause.until_us;
        pause.asked = false;
        // What an answer before this one said of others doesn't count any more.
        pause.others_follow = None;
        let nobodys = pause.is_let_go(self.in_a_talk);
        let finished = match finished {
            Finished::No if nobodys => Finished::NotKnown,
            said => said,
        };
        if finished == Finished::No {
            let of_these = |asked: &HearingLine| no_word_since(asked, &pause.heard);
            let their_own = line.followed && !line.own.is_empty();
            if their_own {
                // The last of these words aren't theirs: it isn't said of them that they are in the middle.
            } else if pause.asked_of.as_ref().is_none_or(of_these) {
                pause.waited_us.push(asked_us);
            }
            pause.middle = true;
            if !pause.over && !their_own {
                to_ask_at(&mut self.pauses, &line.id);
            }
        }
        Some(CallPause {
            theirs: None,
            to_others: None,
            others_follow: false,
            leaves: None,
            line: line.id.clone(),
            until_us,
            finished,
            at_us: now_us,
        })
    }

    /// By the words at that pause somebody else has spoken on after whoever spoke first. Told now, if the line is the lamp's as far as
    /// is known ([`Self::follow_now`]): of two people who talk to each other nothing is to be cut out.
    pub fn others_follow(&mut self, line: &str, until_us: u64) -> bool {
        let Some(line) = self.lines.iter_mut().find(|known| known.id == line) else {
            return false;
        };
        let held = line.is_held();
        let Some(pause) = (line.pause.as_mut()).filter(|pause| pause.is_of(until_us)) else {
            return false;
        };
        pause.others_follow = Some(held);
        if held {
            line.is_followed(&mut self.pauses);
        }
        held
    }

    /// "Another" was said of the words at a pause before the newest: others spoke in those already, and so in all that came behind them. The
    /// pause before it is asked about. None if `until_us` is no such pause; else what the hearing is told, if it doesn't know yet that
    /// others follow.
    pub fn were_others(
        &mut self,
        line: &str,
        until_us: u64,
        now_us: u64,
    ) -> Option<Option<CallPause>> {
        let line = self.lines.iter_mut().find(|known| known.id == line)?;
        let of_these = |own: &Own| own.is_asked() && own.until_us == until_us;
        let at = line.own.iter().position(of_these)?;
        line.own.truncate(at);
        let news = !line.followed && line.is_held() && !line.heard && line.ended_us.is_none();
        if news {
            line.is_followed(&mut self.pauses);
        } else if line.own.is_empty() {
            to_ask_at(&mut self.pauses, &line.id);
        }
        Some(news.then(|| CallPause {
            theirs: None,
            to_others: None,
            others_follow: true,
            leaves: None,
            line: line.id.clone(),
            until_us,
            finished: Finished::No,
            at_us: now_us,
        }))
    }

    /// The open lines in which others follow whoever called the lamp, where that it was called is known only now: whom the words are
    /// for and whether they have finished can be asked at once, and the one answer comes after the other.
    pub fn follow_now(&mut self, now_us: u64) -> Vec<CallPause> {
        let open = (self.lines.iter_mut()).filter(|line| !line.heard && line.ended_us.is_none());
        let known = open.filter(|line| line.is_held());
        let told = |line: &mut Line| {
            let pause = line.pause.as_ref()?;
            let (now, until_us) = (pause.others_follow == Some(false), pause.until_us);
            now.then(|| {
                if let Some(pause) = &mut line.pause {
                    pause.others_follow = Some(true);
                }
                line.is_followed(&mut self.pauses);
                CallPause {
                    theirs: None,
                    to_others: None,
                    others_follow: true,
                    leaves: None,
                    line: line.id.clone(),
                    until_us,
                    finished: Finished::No,
                    at_us: now_us,
                }
            })
        };
        known.filter_map(told).collect()
    }

    /// The model said of `asked`, the line as it stood at that pause, that they had finished: not that it is time to say
    /// something to somebody who is in the middle of it. If the ears read other words there meanwhile, nobody has said it of
    /// those: neither the reader whose words were asked about, nor the better one, who may have heard one more.
    pub fn done_with(&mut self, asked: &HearingLine, until_us: u64) {
        let mut line = self.lines.iter_mut().find(|known| known.id == asked.line);
        let own = line.as_mut().and_then(|line| {
            let mut own = line.own.iter_mut();
            own.find(|own| own.is_asked() && own.until_us == until_us)
        });
        if let Some(own) = own {
            own.done = no_word_since(&own.heard, asked);
            return;
        }
        let pause = line.and_then(|line| line.pause.as_mut());
        if let Some(pause) = pause.filter(|pause| pause.is_of(until_us)) {
            let told = |by: usize| pause.readings[by].as_ref();
            let same = |heard: &HearingLine| no_word_since(heard, asked);
            pause.done = told(reader(asked)).is_some_and(same) && told(1).is_none_or(same);
        }
    }

    /// The words at that pause were said to nobody here: the line is held no longer, neither for an answer that is still to
    /// come nor by a "no", and nobody is asked again. A sound that was taken for words held one for 45 s, and a call fell
    /// into it.
    pub fn is_nobodys(&mut self, line: &str, until_us: u64, now_us: u64) -> Option<CallPause> {
        let line = self.lines.iter_mut().find(|known| known.id == line)?;
        let pause = (line.pause.as_mut()).filter(|pause| pause.until_us == until_us)?;
        let held = (pause.asked || pause.middle) && !line.heard && line.ended_us.is_none();
        if !held || !pause.is_let_go(self.in_a_talk) {
            return None;
        }
        self.pauses.retain(|asked| *asked != line.id);
        // Nobody was asked whether they have finished: a call in this line still is.
        pause.asked &= !pause.behind;
        Some(CallPause {
            theirs: None,
            to_others: None,
            others_follow: false,
            leaves: None,
            line: line.id.clone(),
            until_us,
            finished: Finished::NotKnown,
            at_us: now_us,
        })
    }

    /// Whether the words at that pause were said to `others`, when that is news of the line: an answer the lamp is giving
    /// needn't wait for people who talk to each other, or for a radio (contract 0.389).
    pub fn to_others(
        &mut self,
        line: &str,
        until_us: u64,
        others: bool,
        now_us: u64,
    ) -> Option<CallPause> {
        let index = self.lines.iter().position(|known| known.id == line)?;
        let line = &self.lines[index];
        let pause = (line.pause.as_ref()).filter(|pause| pause.until_us == until_us)?;
        // One that called the lamp, or told it to stop, is for the lamp, whatever was asked of its words before that.
        let others = others && !line.calls() && !line.stops();
        let known = line.calls() || matches!(pause.to, ToWhom::Said(_));
        if !known || line.heard || line.ended_us.is_some() || line.to_others == others {
            return None;
        }
        // Whether they have finished is as it was said last.
        let finished = if others && pause.is_let_go(self.in_a_talk) || pause.unwaited {
            Finished::NotKnown
        } else if pause.middle {
            Finished::No
        } else if pause.asked {
            Finished::Asked
        } else {
            Finished::NotKnown
        };
        let said = CallPause {
            line: line.id.clone(),
            until_us,
            finished,
            theirs: None,
            to_others: Some(others),
            others_follow: false,
            leaves: None,
            at_us: now_us,
        };
        self.is_to_others(index, others, now_us);
        Some(said)
    }

    /// It is said now that the line at `index` was for others, or that it wasn't after all. The judge knows better than what
    /// its first words seemed: one that seemed for the lamp is told anew, and so its light goes, or comes back.
    fn is_to_others(&mut self, index: usize, others: bool, now_us: u64) {
        let line = &mut self.lines[index];
        line.to_others = others;
        if line.seems && !line.judged && !line.calls() {
            self.more.push(verdict_on(line, false, now_us));
        }
    }

    /// The lamp was called in `line` just now, whose words before that were said to others: they aren't any more
    /// ([`Self::to_others`]). Whoever called is answered, and nothing goes on over them (Rooms A on #12992, 26 Dec).
    pub fn called_after_all(&mut self, line: &str, now_us: u64) -> Option<CallPause> {
        let open = self.lines.iter().find(|known| known.id == line)?;
        let until_us = open.pause.as_ref().filter(|_| open.calls())?.until_us;
        self.to_others(line, until_us, false, now_us)
    }

    /// The model's service has `question` about a pause: from now on an answer is being written. The line waits for the one whether
    /// they have finished. For the one whom its words are for only while the other is asked behind it: beside it, that one says nothing of
    /// whether the other was taken (hear-m2 on #13122, 29 Dec).
    pub fn taken(&mut self, line: &str, question: Question) {
        let line = self.lines.iter_mut().find(|known| known.id == line);
        let pause = line.and_then(|line| line.pause.as_mut());
        if let Some(pause) = pause {
            pause.taken |= match question {
                Question::Finished(at) => pause.until_us == at,
                Question::WhomAtAPause(at) => pause.until_us == at && pause.behind,
                Question::Whom { .. } | Question::SoFar(_) => false,
            };
        }
    }

    /// The pauses the model is being asked about for the first time, said at once, and then again while its service has
    /// the question and no answer is there ([`CallPause::EVERY`]): the line waits for it. A model that isn't there never
    /// takes it, and how it sounded decides as soon as the first word is no longer good ([`CallPause::LASTS`]). After a
    /// "no" the line stays open anyhow. One that is nobody's, or of which it was said that nobody waits
    /// ([`Call::no_answer_yet`]), isn't held.
    pub fn being_asked(&mut self, now_us: u64) -> Vec<CallPause> {
        let every = CallPause::EVERY.as_micros() as u64;
        let in_a_talk = self.in_a_talk;
        let open = (self.lines.iter_mut()).filter(|line| !line.heard && line.ended_us.is_none());
        let asked = |line: &mut Line| {
            let pause = line.pause.as_mut()?;
            let waits = pause.asked && !pause.over && !pause.middle && !pause.unwaited;
            let due = (pause.said_us).is_none_or(|at| pause.taken && now_us >= at + every);
            if !waits || !due || pause.is_let_go(in_a_talk) {
                return None;
            }
            pause.said_us = Some(now_us);
            Some(CallPause {
                theirs: None,
                to_others: None,
                others_follow: false,
                leaves: None,
                line: line.id.clone(),
                until_us: pause.until_us,
                finished: Finished::Asked,
                at_us: now_us,
            })
        };
        open.filter_map(asked).collect()
    }

    /// The model is still being asked of that pause, and gave no answer the last time: what the voice
    /// is told meanwhile, once. The asking goes on, and what it brings is told too.
    pub fn no_answer_yet(&mut self, line: &str, until_us: u64, now_us: u64) -> Option<CallPause> {
        let line = self.lines.iter_mut().find(|known| known.id == line)?;
        let pause = (line.pause.as_mut()).filter(|pause| pause.until_us == until_us)?;
        let told = std::mem::replace(&mut pause.unwaited, true) && !pause.middle;
        (!told && !line.heard && line.ended_us.is_none()).then(|| CallPause {
            theirs: None,
            to_others: None,
            others_follow: false,
            leaves: None,
            line: line.id.clone(),
            until_us,
            finished: Finished::NotKnown,
            at_us: now_us,
        })
    }

    /// The line `id` as it was over, until it is settled: for the one that got no answer at its last pause, or whose better
    /// words never came.
    pub fn as_it_was_over(&self, id: &str) -> Option<&HearingLine> {
        let line = self.lines.iter().find(|known| known.id == id)?;
        line.over.as_ref()
    }

    /// The line `id` as it was over, where it has just been said to be for the lamp and isn't settled, as its better words are still out: its
    /// answer is begun with that yes, as at a pause, and anew if those words are others.
    pub fn over_with_a_yes(&self, id: &str) -> Option<&HearingLine> {
        let line = (self.lines.iter()).find(|known| known.id == id && !known.settled)?;
        let at_its_pause = line.pause.as_ref().and_then(|pause| match pause.to {
            ToWhom::Said(answer) => Some(answer),
            _ => None,
        });
        let answer = line.answer.or(at_its_pause);
        let yes = matches!(answer, Some(Answer::ForTheLamp | Answer::ByName));
        let waits = yes && !line.to_others && line.better_comes;
        line.over.as_ref().filter(|_| waits)
    }

    /// Whom the model says the words at that pause were said to: kept for the line over with the
    /// same words, or, if that has come already, its answer. False when it is of another pause than
    /// the line's newest: it says nothing any more.
    pub fn answered_at_a_pause(&mut self, line: &str, until_us: u64, answer: Answer) -> bool {
        self.judged_pause(line, until_us, answer, None)
    }

    fn judged_pause(
        &mut self,
        line: &str,
        until_us: u64,
        answer: Answer,
        said_to: Option<pai_msgs::SaidTo>,
    ) -> bool {
        let Some(line) = self.lines.iter_mut().find(|known| known.id == line) else {
            return false;
        };
        // Of a stop word it says enough also where the line has gone on since, as a radio's does.
        if let Some(at) = line.word_asks.iter().position(|(of, _)| *of == until_us) {
            let (_, up_to_us) = line.word_asks.remove(at);
            if answer != Answer::NobodyKnows {
                line.word_said = Some((up_to_us, answer));
            }
        }
        let Some(pause) = (line.pause.as_mut()).filter(|pause| pause.until_us == until_us) else {
            return false;
        };
        if answer == Answer::NobodyKnows {
            pause.to = ToWhom::NotKnown;
            if line.waits {
                self.to_ask.push(line.id.clone());
            }
            return true;
        }
        pause.to = ToWhom::Said(answer);
        pause.said_to = said_to;
        if line.heard && line.answer.is_none() {
            line.answer = Some(answer);
            line.said_to = said_to;
        }
        true
    }

    /// The settled verdict on `line` if it is the lamp's, by what called it already or else as the
    /// model says yes: what its answer would be told of it. None for a stop or a pause.
    pub fn if_for_me(&self, line: &str, now_us: u64) -> Option<CallVerdict> {
        let line = (self.lines.iter()).find(|known| known.id == line && known.asked.is_none())?;
        let verdict = verdict_on(line, true, now_us);
        let for_me = Called {
            open: true,
            why: Some(CalledWhy::ForMe),
        };
        Some(CallVerdict {
            said_to: None,
            called: if verdict.called.open {
                verdict.called
            } else {
                for_me
            },
            ..verdict
        })
    }

    /// What the model said of `line`. The first answer stands.
    pub fn answered(&mut self, line: &str, answer: Answer) {
        self.judged_line(line, answer, None);
    }

    fn judged_line(&mut self, line: &str, answer: Answer, said_to: Option<pai_msgs::SaidTo>) {
        if let Some(line) = self.lines.iter_mut().find(|known| known.id == line)
            && line.answer.is_none()
        {
            line.answer = Some(answer);
            line.said_to = said_to;
        }
    }

    /// A stop or a pause heard by the model (`stop/heard`), read at `now_us`.
    /// Only over what `pai-stop` says the lamp was at, in a line begun over its
    /// words or a move: at any other time they are
    /// ordinary words. A line that only sounded like one is judged as any
    /// other: talk in the room beside the lamp is not for it. The
    /// line's start counts, not only the voice's state now: the voice cuts
    /// its words at the person's first sound, before the model hears the
    /// whole word (the owner's first stop, 23 Dec 11:24, cut as he began).
    ///
    /// With no word named (`None`), the model couldn't say which: a pause here,
    /// and nothing is said of it. `pai-gate` has the lamp still already
    /// (contract 0.308); the line's words then tell what it was, and only that
    /// is said.
    ///
    /// False when it asked nothing: there was nothing for it to stop.
    pub fn stop_heard(
        &mut self,
        word: Option<CallKind>,
        over: StopOver,
        word_us: u64,
        now_us: u64,
    ) -> bool {
        self.newest_word_us = self.newest_word_us.max(word_us);
        let unsure = word.is_none();
        let kind = word.unwrap_or(CallKind::Pause);
        let open = self.lines.iter().rposition(|line| line.ended_us.is_none());
        let acts = over.r#move || open.is_some_and(|index| self.lines[index].over_a_move);
        let over = over.words || open.is_some_and(|index| self.lines[index].over_words);
        if !over && !acts {
            return false;
        }
        // Over its words too, they are most of what sounds like one: a gesture goes with most sentences.
        let over_a_move = acts && !over;
        if over_a_move {
            self.over_a_move_us = Some(word_us);
        }
        // One that names itself and no line yet is said below: nothing of it is left to know.
        if unsure || open.is_some() {
            self.words.push_back(Word {
                at_us: word_us,
                line: open.map(|index| self.lines[index].id.clone()),
                asked: false,
                over_a_move,
            });
        }
        match open {
            Some(index) => {
                // What the words before it in this line were is known and told: this one begins afresh, as if none had been
                // heard in it. Beside a radio a line goes on, and they may say "stop" again (Reviewer 5, 26 Dec).
                let line = &self.lines[index];
                if !line.sound_open && (1..word_us).contains(&line.words_known_us) {
                    self.was_no_stop(index);
                }
                let line = &mut self.lines[index];
                line.unsure = unsure && (line.unsure || line.asked.is_none());
                line.stop_at_us = Some(now_us);
                line.sound_open = true;
                self.ask(index, kind, now_us);
            }
            None => {
                self.before_a_line = Some(BeforeALine {
                    kind,
                    unsure,
                    of_words: over,
                    at_us: word_us,
                });
                if !unsure {
                    self.say(String::new(), now_us, kind, now_us);
                }
            }
        }
        true
    }

    /// `pai-hear` has decided about all it heard up to `until_us` (`hearing/heard`): whatever sounded
    /// before then is in a line that has begun, or in none. A word in none was no word: nobody spoke.
    pub fn listened(&mut self, until_us: u64) {
        self.listened_us = until_us;
        self.words
            .retain(|word| word.line.is_some() || word.asked || word.at_us > until_us);
        self.before_a_line.take_if(|heard| heard.at_us <= until_us);
    }

    /// The oldest line whose last message `pai-hear` has still to tell began at `untold_us`, as it says itself (`hearing/heard`);
    /// none if it has told them all, up to `until_us`. Gives the lines before that of which that message never came here, each
    /// with when it began: it was lost on the way, and would be waited for without an end. Ask at every look, after
    /// `hearing/line` was read: one told between the two is there at the next look.
    pub fn never_told(&mut self, untold_us: Option<u64>, until_us: u64) -> Vec<(String, u64)> {
        let told_us = untold_us.map_or(until_us, |untold_us| untold_us.min(until_us));
        let mut lost = Vec::new();
        for line in &mut self.lines {
            if line.heard || line.start_us >= told_us {
                line.missed = false;
            } else if std::mem::replace(&mut line.missed, true) {
                lost.push((line.id.clone(), line.start_us));
            }
        }
        lost
    }

    /// `pai-hear` is gone, or began again, read at `now_us`: no words will come for a stop word heard
    /// until now, so nobody can say that it was none. It was a stop. Not one in the line `open`, which the
    /// one that began again has.
    pub fn nobody_listens(&mut self, open: Option<&str>, now_us: u64) {
        // Their better readings are gone with it.
        self.known_first_us.clear();
        // No sound of a word will be read either: what its line told stands.
        self.listened_us = self.listened_us.max(now_us);
        let lost = |line: &Line| !line.heard && Some(line.id.as_str()) != open;
        let lines = &self.lines;
        let waits = |word: &Word| {
            let line = word.line.as_ref();
            !word.asked
                && line.is_none_or(|id| lines.iter().any(|line| line.id == *id && lost(line)))
        };
        let Some(newest_us) = (self.words.iter().filter(|word| waits(word)))
            .map(|word| word.at_us)
            .max()
        else {
            return;
        };
        self.words.retain(|word| !waits(word));
        self.before_a_line = None;
        self.say_of_a_word(newest_us, CallKind::Stop, now_us);
    }

    /// The `pai-hear` that had lines open is lost, found at `now_us`: they are over, all but `open`, which the
    /// one that began again has. A later stop word is in none of them.
    pub fn lines_lost(&mut self, open: Option<&str>, now_us: u64) {
        for line in &mut self.lines {
            if !line.heard && Some(line.id.as_str()) != open {
                line.ended_us.get_or_insert(now_us);
            }
        }
    }

    /// `pai-gate` holds the lamp for the word heard at `word_us` (`gate/hold`), as each look finds it. One
    /// that this judge never read, as it began after it or the word was lost, nobody can say anything of:
    /// it was a stop. Not at the first look: the word may lie there unread.
    pub fn held_for(&mut self, word_us: Option<u64>, now_us: u64) {
        let missed = word_us.filter(|word_us| *word_us > self.newest_word_us);
        if missed.is_some() && missed == self.missed_us {
            self.newest_word_us = missed.unwrap_or_default();
            self.say_of_a_word(self.newest_word_us, CallKind::Stop, now_us);
        }
        self.missed_us = missed.filter(|word_us| *word_us > self.newest_word_us);
    }

    /// A stop or a "wait" that no line has: it ends what was asked before the word was heard, and nothing asked since.
    fn say_of_a_word(&mut self, word_us: u64, kind: CallKind, now_us: u64) {
        self.say(String::new(), word_us, kind, now_us);
        if let Some(said) = self.more.last_mut() {
            said.ended_us = Some(word_us);
        }
    }

    /// What stands in the sound a stop word was heard in (`hearing/word`), read at `now_us`. True when the model is to be asked
    /// what the word was ([`Self::word_judged`]). It is no line: whoever spoke says the rest in lines of their own. With no
    /// words in it nobody spoke, and where nobody could read it and nobody was heard speaking in it, nobody is known to have said "stop": over a move the arm
    /// stops all the same, over its words alone it goes on (contract 0.403). But a word in a line is told by that line's own
    /// words then, at its next pause.
    pub fn word_read(&mut self, heard: &HearingWord, now_us: u64) -> bool {
        let word_us = heard.word_us;
        // By its first reading it was a stop or a "wait", and that was said.
        if let Some(at) = self.known_first_us.iter().position(|us| *us == word_us) {
            self.known_first_us.remove(at);
            return false;
        }
        self.before_a_line.take_if(|word| word.at_us == word_us);
        // The line it was said in told first that it was one.
        if (self.lines.iter()).any(|line| line.has(word_us) && line.stops()) {
            return false;
        }
        let known = self.words.iter_mut().find(|word| word.at_us == word_us);
        if let Some(word) = known
            && word.line.is_some()
        {
            word.asked = heard.words.is_some();
            return word.asked;
        }
        let over_a_move = (self.words.iter()).any(|word| word.at_us == word_us && word.over_a_move);
        self.words.retain(|word| word.at_us != word_us);
        if heard.words.is_none() && !heard.words_unknown {
            return false;
        }
        // Also when it was let go already, as the ears were past it before they were told of it.
        self.words.push_back(Word {
            at_us: word_us,
            line: None,
            asked: true,
            over_a_move: over_a_move || self.over_a_move_us == Some(word_us),
        });
        if heard.words_unknown {
            // Somebody was heard speaking in its sound, and the lamp's own voice opens hardly any line: it was their stop, also
            // where nothing can be read, as offline (Kai, 29 Dec). Not where their line's words are known (they tell), nor
            // where the name was heard in it ("Hey" sounds much like a stop word).
            let unread = |line: &Line| {
                line.start_us <= heard.until_us
                    && line
                        .ended_us
                        .is_none_or(|ended_us| ended_us >= heard.from_us)
                    && (line.unread || !line.heard)
            };
            let answer = if !self.is_the_name(word_us) && self.lines.iter().any(unread) {
                Answer::Asks(CallKind::Stop)
            } else {
                Answer::NobodyKnows
            };
            self.word_judged(word_us, answer, now_us);
        }
        !heard.words_unknown
    }

    /// Whether the ears had noticed somebody speaking at any time from `from_us` to `until_us`: a line was open then. Of the
    /// lamp's own voice they open hardly any (1 at 30 sounds like "stop" in 39 minutes of its talk, 28 Dec).
    pub fn noticed(&self, from_us: u64, until_us: u64) -> bool {
        self.lines.iter().any(|line| {
            line.start_us <= until_us && line.ended_us.is_none_or(|ended_us| ended_us >= from_us)
        })
    }

    /// Whether the model is to be asked what the word was by the first reading of its sound ([`Self::first_judged`]).
    pub fn first_read(&self, heard: &HearingWord) -> bool {
        let known = |line: &Line| line.has(heard.word_us) && line.stops();
        !self.lines.iter().any(known) && self.words.iter().any(|word| word.at_us == heard.word_us)
    }

    /// What the word was by that: a stop or a "wait" counts at once. Anything else is left to the better reading, and so is a word
    /// that has been judged by then, and one that the name was heard in: "Hey" sounds much like a stop word, and by its first
    /// reading 4 of 14 calls of a lamp that moved were a "wait" (the test lamp, 29 Dec).
    pub fn first_judged(&mut self, word_us: u64, answer: Answer, now_us: u64) {
        let waits = self.words.iter().any(|word| word.at_us == word_us);
        if waits
            && !self.is_the_name(word_us)
            && matches!(answer, Answer::Asks(CallKind::Stop | CallKind::Pause))
        {
            self.known_first_us.push(word_us);
            self.word_judged(word_us, answer, now_us);
        }
    }

    /// What the word heard at `word_us` was, by the model: a stop, a pause, or neither. With no answer its line's own
    /// words tell; in no line it was a stop over a move while the lamp said nothing, and none over its words. It says nothing of
    /// a word that was told meanwhile.
    pub fn word_judged(&mut self, word_us: u64, answer: Answer, now_us: u64) {
        let Some(at) = self.words.iter().position(|word| word.at_us == word_us) else {
            return;
        };
        if answer == Answer::NobodyKnows && self.words[at].line.is_some() {
            self.words[at].asked = false;
            return;
        }
        // The sound that has it has the last word on it.
        let word = self.words.remove(at);
        let over_a_move = word.as_ref().is_some_and(|word| word.over_a_move);
        let line = word.and_then(|word| word.line);
        let index = (line.as_ref())
            .and_then(|id| (self.lines.iter()).position(|line| line.id == *id && !line.heard));
        let Some(index) = index else {
            match answer {
                Answer::Asks(CallKind::Pause) => {
                    self.say_of_a_word(word_us, CallKind::Pause, now_us);
                }
                Answer::Asks(CallKind::Stop) => {
                    self.say_of_a_word(word_us, CallKind::Stop, now_us);
                }
                Answer::NobodyKnows if over_a_move => {
                    self.say_of_a_word(word_us, CallKind::Stop, now_us);
                }
                Answer::Asks(CallKind::Start)
                | Answer::ForTheLamp
                | Answer::ByName
                | Answer::NotForIt
                | Answer::NobodyKnows => {}
            }
            return;
        };
        let since = |word: &Word| word.line == line && word.at_us > word_us;
        // A line that is judged, or has another word to know, is left as it is by a word that was none.
        let stays = !self.lines[index].unsure || self.words.iter().any(since);
        if stays && !matches!(answer, Answer::Asks(_)) {
            let line = &mut self.lines[index];
            line.words_known_us = line.words_known_us.max(word_us);
            return;
        }
        self.known_in(index, word_us, answer, now_us);
    }

    /// It is known what the stop words up to `up_to_us` in the open line at `index` were: a stop or a "wait", said now, or
    /// neither, and the line is judged as if none had been heard.
    fn known_in(&mut self, index: usize, up_to_us: u64, answer: Answer, now_us: u64) {
        let line = &mut self.lines[index];
        line.words_known_us = line.words_known_us.max(up_to_us);
        line.sound_open = false;
        self.was_no_stop(index);
        if let Answer::Asks(kind) = answer {
            self.ask(index, kind, now_us);
        }
    }

    /// Up to which word it is known what each was (`stop/settled`). Ask after [`Call::take`], whose
    /// verdicts say it.
    pub fn settled_us(&mut self) -> u64 {
        let lines = &self.lines;
        let listened_us = self.listened_us;
        self.words.retain(|word| {
            let Some(id) = &word.line else { return true };
            let line = lines.iter().find(|line| line.id == *id);
            if line.is_some_and(Line::stops) {
                return false;
            }
            // Whoever spoke over the lamp is taken out of a line's sound, so that it was none in the line says nothing of the
            // word before its own sound is read too: the ears are past it then (Reviewer 1, 26 Dec).
            if word.asked || word.at_us > listened_us {
                return true;
            }
            // One forgotten since is judged long ago.
            line.is_some_and(|line| word.at_us > line.words_known_us && !line.word_is_known())
        });
        // Its name, in a line that is settled: nothing waits for what is still asked about that sound. An answer with a stop in it
        // counts all the same ("Hey" held the arm for 9.9 s, as one question got no answer: the test lamp, 29 Dec).
        let was_the_name = |word: &Word| {
            let settled =
                |id: &String| (self.lines.iter()).any(|line| line.id == *id && line.settled);
            word.line.as_ref().is_some_and(settled) && self.is_the_name(word.at_us)
        };
        let open = self.words.iter().filter(|word| !was_the_name(word));
        let oldest = open.map(|word| word.at_us).min();
        oldest.map_or(self.newest_word_us, |at_us| at_us.saturating_sub(1))
    }

    /// A line's words, once it is over (`hearing/line`), read at `now_us`:
    /// the backup for what no model heard, and what tells "stop" from "stop,
    /// and what time is it".
    pub fn words(&mut self, heard: &HearingLine, now_us: u64) {
        self.words_in(heard, now_us, |_| None);
    }

    /// Only re-read the room if a verdict could carry over from the pause.
    fn words_in(
        &mut self,
        heard: &HearingLine,
        now_us: u64,
        room: impl FnOnce(Sounds) -> Option<Room>,
    ) {
        if !heard.r#final {
            self.paused(heard);
            self.stops_at_a_pause(heard, now_us);
            let line = self.lines.iter_mut().find(|line| line.id == heard.line);
            if let Some(line) = line.filter(|_| heard.words.is_some()) {
                line.read_us.get_or_insert(now_us);
            }
            return;
        }
        // A line whose start was never read (it was over between two looks, or
        // this program began after it) begins with its words.
        if !self.lines.iter().any(|line| line.id == heard.line) {
            let start_us = self
                .before_a_line
                .map(|stop| stop.at_us)
                .filter(|at_us| {
                    heard
                        .start_us
                        .checked_sub(*at_us)
                        .is_some_and(|after_us| after_us <= HEARD_BEFORE_WORDS_US)
                })
                .unwrap_or(heard.start_us);
            self.turn(&heard.line, TurnState::Speaking, start_us);
            self.turn(&heard.line, TurnState::Ended, now_us);
        }
        let Some(index) = self.lines.iter().position(|line| line.id == heard.line) else {
            return;
        };
        if self.lines[index].settled || self.read_before(index, heard) {
            return;
        }
        let line = &mut self.lines[index];
        line.heard = true;
        line.better = reader(heard) == 1;
        // Its words are whole, so it is over, also when its turn's end hasn't been read yet: what the
        // lamp does from here on was not done as it was said.
        line.ended_us.get_or_insert(now_us);
        let until_us = run::said_from(heard, now_us).1;
        line.spoke_until_us = heard.sound.map(|_| until_us);
        // The last speech time can put the name in the next line.
        // Compare the pause with the same evidence the final judge gets.
        let mut sounds = self.sounds(&heard.line);
        let line = &mut self.lines[index];
        // A voice before 0.114 says a typed line so.
        let typed = heard.called.why == Some(CalledWhy::Typed);
        line.opened = heard.opened.or(typed.then_some(OpenedBy::Typed));
        // One seen only once it was over is judged now: its words are here.
        line.judged &= line.called.is_some() || line.asked.is_some();
        let pause = line.pause.take();
        let Some(words) = heard.words.as_deref() else {
            line.wordless = true;
            line.unread = heard.words_unknown;
            // The better reader may have what the quick one didn't, and so may the piece up to the name: until then nobody knows that no word
            // was said.
            line.better_comes = heard.again == Some(ReadAgain::Coming);
            line.opens(asked::opening_of("", heard));
            // There was no word in it, so no stop either: after a click the answer never went on
            // (the test lamp, 25 Dec 19:06). Where that is not known, what the model heard stands.
            if line.unsure && !heard.words_unknown {
                self.was_no_stop(index);
            }
            self.was_another_name(index);
            self.nobody_can_say(index, now_us);
            return;
        };
        line.over = Some(heard.clone());
        line.better_comes = heard.again == Some(ReadAgain::Coming);
        // A name that the first reader had at this very pause stands, though the end has the better words alone.
        // So does one it had earlier in the line, and wrote anew at the end. Where others spoke before the name, or the end has it too, its own
        // words say what it was, as with a name read by itself ([`asked::opening_of`]).
        let earlier = (line.named_first.take())
            .filter(|_| !heard.words_before_name && !pai_msgs::address::has_name(words));
        let named_first = (pause.as_ref())
            .and_then(|pause| pause.named_first(words))
            .or(earlier);
        line.better_known |=
            line.better_comes && pause.as_ref().is_some_and(|p| p.read_better(words));
        // Removing the pause also keeps an answer still in flight from settling
        // the final line. A stop already acted on closed its own sound. Compare
        // with that sound present, and keep it as evidence on a retry.
        let told = pause
            .as_ref()
            .is_some_and(|pause| matches!(pause.to, ToWhom::Said(Answer::Asks(_))));
        line.pause = pause.filter(|pause| {
            let before = &pause.heard;
            if line.sound_open || !same_words(before.words.as_deref().unwrap_or_default(), words) {
                return false;
            }
            sounds.stop |= told;
            let voice = |line: &HearingLine| line.sound.and_then(|sound| sound.voice);
            let same_source = before.face == heard.face && voice(before) == voice(heard);
            let same = match &pause.room {
                Some(then) => room(sounds).is_some_and(|now| then.still_applies(&now, same_source)),
                None => {
                    same_source
                        && noise_likelier(before.person_sure) == noise_likelier(heard.person_sure)
                }
            };
            if told && !same {
                line.reconsider = line.asked;
            }
            same
        });
        line.has_name = pai_msgs::address::has_name(words);
        let told_at_its_pause = told && line.pause.is_some();
        if let Some(pause) = &mut line.pause {
            pause.heard = heard.clone();
            if let ToWhom::Said(answer) = pause.to
                && line.answer.is_none()
            {
                line.answer = Some(answer);
                line.said_to = pause.said_to;
            }
        }
        // The sound and the words agree on a stop: what else is in a short
        // line is the name, written wrong.
        let kind = asked::stop_or_pause(words)
            .or_else(|| line.stop_at_us.and_then(|_| asked::ends_in_one(words)));
        match (line.asked, kind) {
            // Where the model named its word, one other word is that word written wrong ("Top.").
            // With no word at all, what it heard stands too. The line is never answered.
            (Some(_), None)
                if words.trim().is_empty()
                    || told_at_its_pause
                    || !told && !line.unsure && words.split_whitespace().nth(1).is_none() => {}
            // It asked more than the stop the model heard, or the model was wrong, or it was a stop
            // and its words are written wrong ("So."): asked about as any other line, and told what
            // its sound was like ([`Call::sounds`]).
            (Some(_), None) => {
                line.asked = None;
                line.unsure = false;
                line.judged = false;
                line.opens(asked::opening_of(words, heard));
            }
            // It was "wait": said, now that it is known.
            (Some(CallKind::Pause), Some(CallKind::Pause)) if line.unsure => {
                line.unsure = false;
                let (id, start_us) = (line.id.clone(), line.start_us);
                self.say(id, start_us, CallKind::Pause, now_us);
            }
            (_, Some(kind)) => {
                // With nothing to stop, "Hey Lamp, stop." is a call like any other.
                line.opens(asked::opening_of(words, heard));
                if kind == CallKind::Stop {
                    line.unsure = false;
                }
                // Words come after the line's end. If the lamp has begun to
                // say something else since, the stop was not for that. One
                // heard in its sound was asked before that began, and says when
                // its line ended: only what answers a later line goes on.
                let (over_it, new_speech) =
                    (line.over_words || line.over_a_move, self.speaks_anew(index));
                let line = &self.lines[index];
                // A stop just after its words, the lamp quiet, has nothing to ask (the owner's
                // third, 23 Dec: 11 s after the second).
                let just_after = self.words_ended_us.is_some_and(|ended_us| {
                    line.start_us >= ended_us && line.start_us - ended_us <= WINDOW_US
                });
                let wanted = over_it || kind == CallKind::Stop && just_after;
                // Its better words are a "wait" as well: that was said, and whose it was is being asked.
                let said = kind == CallKind::Pause && line.reconsider.is_some();
                if wanted && !new_speech && !said {
                    self.ask(index, kind, now_us);
                }
            }
            (None, None) => line.opens(asked::opening_of(words, heard)),
        }
        if let Some(first) = named_first
            && self.lines[index].asked.is_none()
        {
            self.lines[index].opens(first);
        }
        self.was_another_name(index);
        self.nobody_can_say(index, now_us);
        self.whose_wait_it_was(index);
    }

    /// The line at `index` is a "wait" said over nothing but a move of the lamp's, with no talk open. The lamp is still already. But that
    /// somebody told it to wait is a fact about people as well, which stands until they say go on: "Hold on" of one to another beside a lamp
    /// that looked about by itself stood so, twice, and the next murmur was taken for the "go on" (an hour among people, 31 December). So whom
    /// it was for is asked, as of any line: said to another, its settled verdict is no "wait", and `pai-gate` lets go of it.
    fn whose_wait_it_was(&mut self, index: usize) {
        let line = &mut self.lines[index];
        let over_a_move_alone = line.over_a_move && !line.over_words;
        if self.no_talk
            && over_a_move_alone
            && line.asked == Some(CallKind::Pause)
            && !line.unsure
            && line.is_a_wait_alone()
        {
            line.reconsider = line.asked.take();
            line.judged = false;
            line.pause = None;
            line.answer = None;
            line.said_to = None;
        }
    }

    /// Whether `heard`, final words of the line at `index`, change nothing in what it is judged by. Better words that are
    /// others are judged in place of the first ones, and what was said of those is let go. A line that its first words, a
    /// touch or a stop settled already goes by that: the better reader is worse at the lamp's own name.
    fn read_before(&mut self, index: usize, heard: &HearingLine) -> bool {
        let line = &self.lines[index];
        if !line.heard {
            return false;
        }
        if reader(heard) == 0 {
            // The first reading, told late or once more.
            return line.over.as_ref().is_some_and(|over| reader(over) == 1);
        }
        if line.asked.is_some() || line.called.is_some() || self.is_named(line) {
            return true;
        }
        let words = heard.words.as_deref().unwrap_or_default();
        let line = &mut self.lines[index];
        line.better_comes = false;
        line.better_known = false;
        line.has_name = pai_msgs::address::has_name(words);
        // The better reader may also know better what was said before the name.
        line.opens(asked::opening_of(words, heard));
        let same = (line.over.as_ref())
            .is_some_and(|over| same_words(over.words.as_deref().unwrap_or_default(), words));
        let named = self.is_named(&self.lines[index]);
        let line = &mut self.lines[index];
        if same && !named {
            line.over = Some(heard.clone());
            return true;
        }
        line.answer = None;
        line.said_to = None;
        line.waits = false;
        line.wordless = false;
        self.to_ask.retain(|id| *id != heard.line);
        false
    }

    /// Whether `heard` has other words than those the model settled its line by, as the lamp's: it is asked about these too,
    /// once. A line called by its name or a hand is the lamp's whatever its words are, also where only the better ones have
    /// the name.
    ///
    /// But where nobody could read it its sound alone called, as asleep: now there are words, and with the name among them they are
    /// the lamp's. Without it they are asked about. Read in time such a line had left it asleep, and being read late makes a
    /// television's words nobody's request.
    pub fn has_others(&mut self, heard: &HearingLine) -> bool {
        let known = |line: &Line| line.id == heard.line && line.settled;
        let Some(index) = self.lines.iter().position(known) else {
            return false;
        };
        let line = &mut self.lines[index];
        let words = heard.words.as_deref().unwrap_or_default();
        if std::mem::take(&mut line.unread) {
            line.opens(asked::opening_of(words, heard));
            line.better = !line.opening.names || line.opening.mention;
            return line.better;
        }
        let Some(over) = line.over.take() else {
            return false;
        };
        line.opens(asked::opening_of(words, heard));
        let same = same_words(over.words.as_deref().unwrap_or_default(), words);
        let others = !same && !self.is_named(&self.lines[index]);
        self.lines[index].better = others;
        others
    }

    /// No better words come for `line`: its first ones are all there is.
    pub fn no_better_words(&mut self, line: &str) {
        if let Some(line) = self.lines.iter_mut().find(|known| known.id == line) {
            line.better_comes = false;
            line.better_known = false;
        }
    }

    /// Whether `line` is judged by its better words.
    pub fn goes_by_better(&self, line: &str) -> bool {
        self.lines
            .iter()
            .any(|known| known.id == line && known.better)
    }

    /// Whether `line` waits for better words that were there at its last pause.
    pub fn knew_better(&self, line: &str) -> bool {
        (self.lines.iter()).any(|known| known.id == line && known.better_known)
    }

    /// When the first words of `line` came, if they did while it was still open, and when it ended, if it has.
    pub fn read_and_ended_us(&self, line: &str) -> (Option<u64>, Option<u64>) {
        let known = self.lines.iter().find(|known| known.id == line);
        known.map_or((None, None), |known| (known.read_us, known.ended_us))
    }

    /// Whether what `line` was is still open.
    pub fn is_unsettled(&self, line: &str) -> bool {
        self.lines
            .iter()
            .any(|known| known.id == line && !known.settled)
    }

    /// The line at `index` was called by its first words, and has another name now that they are whole:
    /// it is judged as any line that nothing called.
    fn was_another_name(&mut self, index: usize) {
        let line = &self.lines[index];
        let by_name = (line.called).is_some_and(|(called, _)| called.why == Some(CalledWhy::Name));
        if by_name && !self.is_named(line) {
            let line = &mut self.lines[index];
            (line.called, line.judged, line.named) = (None, false, false);
            line.taken_back = true;
        }
    }

    /// The line at `index` is over, and nothing tells what the stop word heard in it was: it was a stop, as one in no
    /// line is. Never a "wait": the lamp is told of that as something somebody said (contract 0.346).
    fn nobody_can_say(&mut self, index: usize, now_us: u64) {
        let line = &mut self.lines[index];
        if line.unsure {
            line.asked = None;
            line.unsure = false;
            self.ask(index, CallKind::Stop, now_us);
        }
    }

    /// What a stop word in a line still open was, by what the model said at a pause after it: a stop or
    /// a "wait", said now, or neither, and the line is judged as if none had been heard. A radio may
    /// talk on in that line for minutes, and nobody holds the lamp for it.
    fn asks_at_a_pause(&mut self, index: usize, now_us: u64) {
        let line = &mut self.lines[index];
        let Some((up_to_us, answer)) = line.word_said.take() else {
            return;
        };
        let since = |word: &Word| word.line.as_ref() == Some(&line.id) && word.at_us > up_to_us;
        if line.heard || !line.unsure || self.words.iter().any(since) {
            return;
        }
        self.known_in(index, up_to_us, answer, now_us);
    }

    /// The model took the line at `index` for the stop or the "wait" its sound was like: said as any
    /// other. Where it gave no answer, what was heard stands, a stop, as where no word came.
    fn asks_by_the_model(&mut self, index: usize, now_us: u64) {
        // "Hey Lamp, wait.", or one behind a tap: whoever calls the lamp with it means the lamp, and asks for nothing else.
        let line = &self.lines[index];
        let calls = line.reconsider.is_some()
            && line.is_a_wait_alone()
            && (self.judge(line, now_us)).is_some_and(|(called, _)| called.open);
        let line = &mut self.lines[index];
        if !line.heard || line.judged {
            return;
        }
        // Confirming the earlier action is a settled verdict alone. A failed
        // second question supplies no reason to release the first pause.
        let stands = matches!(line.answer, Some(Answer::Asks(_) | Answer::NobodyKnows)) || calls;
        if let Some(done) = line.reconsider
            && stands
        {
            line.asked = Some(done);
            line.judged = true;
            return;
        }
        let kind = match line.answer {
            // Of a sound already known it is no new stop: that one was told. A line in which none was
            // heard has its words alone.
            Some(Answer::Asks(kind)) if line.sound_open || line.words_known_us == 0 => kind,
            Some(Answer::NobodyKnows) if line.sound_open => CallKind::Stop,
            _ => return,
        };
        self.ask(index, kind, now_us);
    }

    /// The line at `index` asked for a stop or a pause: said at once, once,
    /// though a stop still counts after a pause ("wait, stop").
    fn ask(&mut self, index: usize, kind: CallKind, now_us: u64) {
        let line = &mut self.lines[index];
        if line.asked == Some(kind) || line.asked == Some(CallKind::Stop) {
            return;
        }
        line.asked = Some(kind);
        line.judged = true;
        let (id, start_us, unsure) = (line.id.clone(), line.start_us, line.unsure);
        if !unsure {
            self.say(id, start_us, kind, now_us);
        }
    }

    /// A stop or a pause: acted on, never answered. A stop says when its line ended, if it has: what
    /// was asked after that is no part of what it ends.
    fn say(&mut self, line: String, start_us: u64, kind: CallKind, now_us: u64) {
        let known = self.lines.iter().find(|known| known.id == line);
        let ended_us = known
            .and_then(|known| known.ended_us)
            .filter(|_| kind != CallKind::Start);
        self.more.push(CallVerdict {
            line,
            called: Called {
                open: false,
                why: None,
            },
            score: None,
            waited_ms: waited_ms(start_us, now_us),
            at_us: now_us,
            kind: Some(kind),
            settled: false,
            over: Vec::new(),
            stop_sound: known.is_some_and(|known| known.stop_at_us.is_some()),
            ended_us,
            said_to: None,
            name_confirmed: false,
            seems_for_it: false,
            name_read: false,
            again: None,
            care: false,
        });
    }

    /// Something like the lamp's name heard (`name/heard`): how sure `pai-name` is of the sound at
    /// `at_us`, of which `hearing`. One hearing is told again as it gets surer. It
    /// is dated from when it began, and once it is surely the name, from when it became that.
    pub fn heard(&mut self, score: f32, at_us: u64, hearing: u64) {
        if !score.is_finite() {
            return;
        }
        let score = score.clamp(0.0, 1.0);
        let goes_on = hearing != 0 && std::mem::replace(&mut self.hearing, hearing) == hearing;
        // Its last word was missed, or it has none.
        self.rises = false;
        if !goes_on {
            self.of_it = 0;
        }
        match self.hearings.back_mut() {
            Some((_, was)) if goes_on && (*was >= LEAST_SCORE || score < LEAST_SCORE) => {
                *was = was.max(score);
            }
            _ => {
                self.hearings.push_back((at_us, score));
                self.of_it += 1;
            }
        }
        while self.hearings.len() > HEARINGS_KEPT {
            self.hearings.pop_front();
        }
        // Now, as it may say something else before the line is over.
        let began_us = self
            .hearings
            .back()
            .map_or(at_us, |&(began_us, _)| began_us);
        let over_its_words = self.speech_began_us.is_some_and(|since| since <= began_us)
            && (self.speaks() || self.words_ended_us.is_some_and(|ended| began_us < ended));
        if !over_its_words && !self.not_its_own.contains(&began_us) {
            self.not_its_own.push_back(began_us);
        }
        while self.not_its_own.len() > HEARINGS_KEPT {
            self.not_its_own.pop_front();
        }
        self.take_back_pauses();
    }

    /// Whether the hearing told last still rises ([`NameHeard::rising`]): what its line was is known once it is over. Over with 0 it was
    /// turned down, and nothing like the name was heard.
    pub fn rises(&mut self, rises: bool, score: f32) {
        self.rises = rises && self.hearing != 0;
        if !rises && score == 0.0 {
            let others = self.hearings.len() - self.of_it.min(self.hearings.len());
            self.hearings.truncate(others);
            // Nothing more comes of it, and what did would be noted at the one before.
            (self.of_it, self.hearing) = (0, 0);
        }
    }

    /// No last word comes of the hearing that still rises: its writer is gone.
    pub fn rises_no_more(&mut self) {
        self.rises = false;
    }

    /// Whether a hearing still rises.
    pub fn is_rising(&self) -> bool {
        self.rises
    }

    /// Whether the hearing that still rises lies in `line`.
    fn rises_in(&self, line: &Line) -> bool {
        let newest = self.hearings.back().filter(|_| self.rises);
        newest.is_some_and(|&(at_us, _)| self.hearings_in(line).any(|(at, _)| at == at_us))
    }

    /// Whether the hearing told last was a greeting with the name, once the ears can tell.
    pub fn greeted(&mut self, greeted: Option<bool>) {
        // Of one that was turned down nothing is kept: the newest there is came before it.
        let told = self.hearings.back().filter(|_| self.of_it > 0);
        let (Some(greeted), Some(&(at_us, _))) = (greeted, told) else {
            return;
        };
        match self.greeted.back_mut() {
            Some((of_us, was)) if *of_us == at_us => *was = greeted,
            _ => self.greeted.push_back((at_us, greeted)),
        }
        while self.greeted.len() > HEARINGS_KEPT {
            self.greeted.pop_front();
        }
    }

    /// Whether a sleeping lamp was greeted by its name in `line`: yes by one hearing in it, no where the ears could tell of some and none
    /// was. None where nobody knows, and awake, where the words tell whom it was for.
    fn was_greeted(&self, line: &Line) -> Option<bool> {
        if !line.asleep {
            return None;
        }
        let of = |at_us| self.greeted.iter().find(|(of_us, _)| *of_us == at_us);
        let told = self.hearings_in(line).filter_map(|(at_us, _)| of(at_us));
        told.map(|(_, greeted)| *greeted)
            .reduce(|one, or| one || or)
    }

    /// Whether a stop word heard at `at_us` was the name, heard at its bar.
    pub fn is_the_name(&self, at_us: u64) -> bool {
        self.hearings.iter().any(|&(began_us, score)| {
            score >= LEAST_SCORE
                && at_us.saturating_add(BEFORE_THE_NAME_US) >= began_us
                && at_us <= began_us
        })
    }

    /// A pause that may have been a stop, and was the name: taken back, and
    /// its line judged as any other. It doesn't wait for the line's words,
    /// which may not come while the answer is held for the pause.
    fn take_back_pauses(&mut self) {
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            let the_name = line.unsure
                && line.asked == Some(CallKind::Pause)
                && line.stop_at_us.is_some_and(|at_us| self.is_the_name(at_us));
            if !the_name {
                continue;
            }
            self.was_no_stop(index);
        }
    }

    /// The stop only the model heard in the line at `index` was none: the pause it made is over, and
    /// the line is judged as if none had been heard.
    fn was_no_stop(&mut self, index: usize) {
        let line = &mut self.lines[index];
        line.asked = None;
        line.unsure = false;
        line.judged = false;
    }

    /// The gate asked a stop (`act/request`) for what was said, or for the hand that arrived, at `said_us`.
    pub fn gate_stopped(&mut self, said_us: u64) {
        self.stopped_us = self.stopped_us.max(Some(said_us));
    }

    /// A tap of the head (`controls/touch`), its hand arrived at `began_us` and let go at
    /// `released_us`, read at `now_us`. True if it is taken as a call: the gate asked no stop for that
    /// hand, or for anything since, as it reads a hand itself. It alone knows, for it asks by what it
    /// had read of the voice in that moment.
    pub fn tapped(&mut self, began_us: u64, released_us: u64, now_us: u64) -> bool {
        let stopped = self.stopped_us.is_some_and(|said| said >= began_us);
        !stopped && self.asks_to_listen(released_us, now_us)
    }

    /// Put to sleep, it woke at its name, sure of it at `at_us` (contract 0.521). It listens then, and who the next line is for
    /// is asked as of any: a hand is somebody at the lamp, a name may have been called beside a television.
    pub fn woken_by_its_name(&mut self, at_us: u64) {
        self.woke_us = Some(at_us);
    }

    /// It was put to sleep, and its ears are open by its name: whoever speaks now speaks to a sleeping lamp.
    pub fn heard_asleep(&mut self) {
        for index in 0..self.lines.len() {
            if !self.lines[index].settled {
                self.lines[index].asleep = true;
                self.was_another_name(index);
            }
        }
    }

    /// `line` is over, and nobody said a word in it.
    pub fn no_word(&mut self, line: &str) {
        if let Some(line) = self.lines.iter_mut().find(|known| known.id == line) {
            line.no_word = true;
        }
    }

    /// The main button, pressed and let go under its hold, as [`Self::tapped`]. The gate asks a stop for
    /// every press of it, so it is told by whether the lamp was speaking as it was pressed.
    pub fn pressed(&mut self, began_us: u64, released_us: u64, now_us: u64) -> bool {
        !self.spoke_at(began_us) && self.asks_to_listen(released_us, now_us)
    }

    fn asks_to_listen(&mut self, released_us: u64, now_us: u64) -> bool {
        if now_us.saturating_sub(released_us) >= TAP_FRESH_US {
            return false;
        }
        self.taps.push_back(released_us);
        while self.taps.len() > TAPS_KEPT {
            self.taps.pop_front();
        }
        true
    }

    /// Until when a line may begin that the newest tap calls, if it still may at `now_us`.
    pub fn open(&self, now_us: u64) -> Option<EarOpen> {
        let tapped = self.taps.back().map(|&at_us| (at_us, CalledWhy::Touch));
        let woke = self.woke_us.map(|at_us| (at_us, CalledWhy::Name));
        let (since_us, why) = tapped
            .into_iter()
            .chain(woke)
            .max_by_key(|(at_us, _)| *at_us)?;
        let until_us = since_us.saturating_add(TAPPED_BEFORE_US);
        (now_us < until_us).then_some(EarOpen {
            why,
            since_us,
            until_us,
        })
    }

    /// What the voice is doing (`voice/state`), said at `at_us` by its own clock, as a line's start
    /// is: the voice cuts its words for a line a few milliseconds before that line begins, and this
    /// may be read after both. A stop just after them is still for them, from where they ended.
    pub fn voice(&mut self, state: Voice, at_us: u64) {
        let spoke = self.speaking;
        self.speaking = state == Voice::Speaking;
        if self.speaking && !spoke {
            // It says one thing at a time: a line it said before this is over.
            self.unshown = None;
            self.speech_began_us = Some(at_us);
        }
        if self.speaking {
            self.speaking_seen_us = Some(at_us);
        } else if spoke {
            self.words_ended_us = Some(at_us);
        }
    }

    /// A line that is no reply begins at `at_us` (`voice/line`), said for `ask`: a hello, a remark, a
    /// skill's words. `voice/state` shows it as speech only once it sounds, and an older voice never does;
    /// its outcome tells where it ended ([`Self::said`]). A line with no ask has
    /// no end told, so nothing is kept of it but that the one before is over.
    pub fn unshown(&mut self, ask: Option<&str>, at_us: u64) {
        self.unshown_ended(at_us);
        if let Some(ask) = ask {
            self.unshown = Some(ask.to_owned());
            self.speech_began_us = Some(at_us);
        }
    }

    /// The voice's act for `ask` ended at `at_us` (`act/progress`), however it went. Of a reply this
    /// comes seconds after a cut, and `voice/state` has told its end: it says nothing here.
    pub fn said(&mut self, ask: &str, at_us: u64) {
        if self.unshown.as_deref() == Some(ask) {
            self.unshown_ended(at_us);
        }
    }

    /// The voice began anew at `at_us`: what it was saying is over, and no outcome will tell.
    pub fn new_voice(&mut self, at_us: u64) {
        self.unshown_ended(at_us);
    }

    /// The voice hasn't said what it does for as long as that holds ([`pai_msgs::VoiceState::LASTS`]): it is gone, or
    /// hangs. What it was saying was over when it was heard of last, and no outcome will tell.
    pub fn voice_gone(&mut self) {
        let last_us = self.speaking_seen_us.max(self.speech_began_us);
        if let Some(at_us) = last_us.filter(|_| self.speaking || self.unshown.is_some()) {
            self.unshown_ended(at_us);
            self.words_ended_us = Some(at_us);
        }
        self.speaking = false;
    }

    fn unshown_ended(&mut self, at_us: u64) {
        if self.unshown.take().is_some() {
            self.words_ended_us = Some(at_us);
            self.speaking_seen_us = Some(at_us);
        }
    }

    /// Whether the lamp speaks now, by `voice/state` or a line that isn't shown there.
    fn speaks(&self) -> bool {
        self.speaking || self.unshown.is_some()
    }

    /// Whether the lamp was speaking at `at_us`: now, or in its last words.
    fn spoke_at(&self, at_us: u64) -> bool {
        self.speaks()
            || (self.speech_began_us.is_some_and(|began| began <= at_us)
                && self.words_ended_us.is_some_and(|ended| at_us < ended))
    }

    /// It does what somebody or something set going, at `now_us`: a move, a
    /// stand or a fold, a skill ([`pai_msgs::Acting::set_going`]). A breath
    /// is none of these.
    pub fn acting(&mut self, now_us: u64) {
        self.acted_us = Some(now_us);
        for line in &mut self.lines {
            line.over_a_move |= line.ended_us.is_none();
        }
    }

    /// Whether it acts at `at_us`, or did a moment before.
    fn acts(&self, at_us: u64) -> bool {
        self.acted_us
            .is_some_and(|acted_us| at_us <= acted_us.saturating_add(ACTED_US))
    }

    /// The best hearing of the name in `line`'s window, when it was under the
    /// bar ([`LEAST_SCORE`]): only the line's words can make that a call.
    pub fn nearly_named(&self, line: &str) -> Option<f32> {
        let line = self.lines.iter().find(|known| known.id == line)?;
        self.best_hearing(line)
            .map(|(_, score)| score)
            .filter(|&score| score < LEAST_SCORE)
    }

    /// What was heard in `line`'s sound beside its words, for the model that is asked about it.
    pub fn sounds(&self, line: &str) -> Sounds {
        let known = self.lines.iter().find(|known| known.id == line);
        Sounds {
            name: known.and_then(|line| {
                let (at, score) = self.best_hearing(line)?;
                // A detector may start before speech was noticed. Keep the
                // position relative to this line, never a clock reading.
                let offset = (i128::from(at) - i128::from(line.start_us)) / 1_000;
                Some((i64::try_from(offset).ok()?, score))
            }),
            over_words: known.is_some_and(|line| line.over_words),
            stop: known.is_some_and(|line| line.sound_open || line.reconsider.is_some()),
            still_by_words: known.is_some_and(|line| {
                line.reconsider == Some(CallKind::Pause)
                    && line.over_a_move
                    && !line.over_words
                    && line.is_a_wait_alone()
            }),
        }
    }

    /// Whether the stop or pause a model heard in `line` stands: false once its
    /// words, or the name, took it back. None if no model heard one in it.
    pub fn stop_stands(&self, line: &str) -> Option<bool> {
        let line = self.lines.iter().find(|known| known.id == line)?;
        line.stop_at_us.map(|_| line.asked.is_some())
    }

    /// Lines begun and not judged yet.
    pub fn waiting(&self) -> usize {
        self.lines.iter().filter(|line| !line.judged).count()
    }

    /// The verdicts due at `now_us`, each line's once, in the order the
    /// lines began.
    pub fn take(&mut self, now_us: u64) -> Vec<CallVerdict> {
        self.take_for_talk(now_us, |_| false)
    }

    /// The detector can settle who was called before the words come. Where
    /// an opening word may stand for that name, the talk needs one more fact
    /// from the judge. This never changes the early call or who it was for.
    fn take_for_talk(
        &mut self,
        now_us: u64,
        needs_name: impl Fn(&str) -> bool,
    ) -> Vec<CallVerdict> {
        for index in 0..self.lines.len() {
            self.asks_at_a_pause(index, now_us);
            self.asks_by_the_model(index, now_us);
        }
        let mut verdicts = std::mem::take(&mut self.more);
        for line in &mut self.lines {
            let no = |pause: &Pause| pause.to == ToWhom::Said(Answer::NotForIt);
            let open = !line.heard && !line.judged && line.called.is_none();
            if line.taken_back && open && line.pause.as_ref().is_some_and(no) {
                line.taken_back = false;
                verdicts.push(verdict_on(line, false, now_us));
            }
        }
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            if line.judged {
                continue;
            }
            let start_us = line.start_us;
            let Some((called, score)) = self.judge(line, now_us) else {
                // Its words are read and only the model can still call it:
                // asked once, and said, so the voice lets the turn go meanwhile.
                let rises = self.rises_in(line);
                if line.heard && !line.waits && !line.better_known && !line.wordless && !rises {
                    let line = &mut self.lines[index];
                    line.wait_for_answer(&mut self.to_ask);
                    verdicts.push(verdict_on(&self.lines[index], false, now_us));
                }
                continue;
            };
            // The name heard in it, whatever called it: the lamp turns to who
            // said it.
            let kind = (called.open && line.asked.is_none() && self.is_named(line))
                .then_some(CallKind::Start);
            let line = &mut self.lines[index];
            line.judged = true;
            line.called = Some((called, score));
            if line.by_sound_alone() {
                // Words that were there before the sound say nothing of it.
                (line.so_far, line.so_far_asked, line.for_it_so_far) = (None, false, false);
                (line.at_the_sound, line.sounded_us) = (None, None);
            }
            line.named |= kind == Some(CallKind::Start);
            // A computer's line has its settled verdict alone.
            if called.why == Some(CalledWhy::Computer) {
                continue;
            }
            // A stop or a pause was said as one, and its words may still ask
            // more ("Stop, what time is it?"): no "not called" of it, which
            // would end the voice's turn.
            if line.asked.is_some() {
                continue;
            }
            verdicts.push(CallVerdict {
                line: line.id.clone(),
                called,
                score,
                waited_ms: waited_ms(start_us, now_us),
                at_us: now_us,
                kind,
                settled: false,
                over: Vec::new(),
                stop_sound: line.stop_at_us.is_some(),
                ended_us: None,
                said_to: None,
                name_confirmed: false,
                seems_for_it: false,
                name_read: false,
                again: None,
                care: false,
            });
        }
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            let greeted = line.asks_behind_name && self.was_greeted(line) == Some(true);
            // The name heard in a line something else called first: said as
            // soon as it is heard, for the lamp turns to who called it.
            let calls = line.called.is_some_and(|(called, _)| called.open) && line.asked.is_none();
            let named = calls && !line.named && self.is_named(line);
            let line = &mut self.lines[index];
            if named {
                line.named = true;
                verdicts.push(verdict_on(line, false, now_us));
            }
            // A sleeping lamp wakes by it, and needn't wait until a television in the same line is silent.
            let calls = |called: Called| called.why == Some(CalledWhy::Name);
            if line.asleep
                && (line.name_read || greeted)
                && !line.name_read_said
                && !(line.heard || line.settled || line.asked.is_some())
                && line.called.is_some_and(|(called, _)| calls(called))
            {
                line.name_read_said = true;
                let mut read = verdict_on(line, false, now_us);
                read.name_read = true;
                verdicts.push(read);
            }
            // Last, so what it asked is said before it is told for good.
            if line.heard && line.judged && !line.settled {
                if line
                    .called
                    .is_some_and(|(called, _)| called.why == Some(CalledWhy::Name))
                    && line.asked.is_none()
                    && line.answer.is_none()
                    && (line.waits || needs_name(&line.id))
                {
                    line.wait_for_answer(&mut self.to_ask);
                    continue;
                }
                line.settled = true;
                line.reconsider = None;
                line.pause = None;
                // Called by the model alone, it is held against its better words ([`Call::has_others`]).
                let by_model =
                    (line.called).is_some_and(|(called, _)| called.why == Some(CalledWhy::ForMe));
                if !by_model {
                    line.over = None;
                }
                verdicts.push(verdict_on(line, true, now_us));
            }
        }
        verdicts
    }

    /// The caller may begin while a radio is speaking. When the ears cut the
    /// caller's words out, the older line ended at the split, even though it
    /// was reported over later. A name before any speech belongs to the first
    /// line that begins in time for it.
    fn best_hearing(&self, line: &Line) -> Option<(u64, f32)> {
        (self.hearings_in(line)).reduce(|best, next| if next.1 > best.1 { next } else { best })
    }

    /// When `line` sounded last as if it called the lamp.
    fn sounded_last(&self, line: &Line) -> Option<u64> {
        let calls =
            |at, score| score >= self.bar(line, at) || line.opening.nearly && score >= NEAR_SCORE;
        let calls = self
            .hearings_in(line)
            .filter(|&(at, score)| calls(at, score));
        calls.map(|(at_us, _)| at_us).max()
    }

    /// Every time the name was heard in `line`, or right before it.
    fn hearings_in(&self, line: &Line) -> impl Iterator<Item = (u64, f32)> {
        // The name that woke it did that, and calls no line: who the next one is for is asked. The one it was heard with, said while the
        // lamp slept, may have begun behind it.
        let woke = move |at: u64| {
            !line.asleep
                && (self.woke_us).is_some_and(|woke_us| at <= woke_us && line.start_us > woke_us)
        };
        self.hearings
            .iter()
            .filter(move |&&(at, _)| !woke(at))
            .filter(move |&&(at, _)| {
                self.lines
                    .iter()
                    .filter(|known| {
                        known.has(at) && known.spoke_until_us.is_none_or(|end| at <= end)
                    })
                    .max_by_key(|known| known.start_us)
                    .or_else(|| {
                        self.lines
                            .iter()
                            .filter(|known| {
                                at < known.start_us && NameHeard::opens(at, known.start_us)
                            })
                            .min_by_key(|known| known.start_us)
                    })
                    // Behind the last sound of a line it can be somebody else's, and the words say what the line was. Where nobody could read
                    // them the sound is all there is, and a name is dated from when it was surely one: in a bare "Hey Lamp." just behind its end.
                    .or_else(|| {
                        let unread = |known: &&Line| known.unread && known.has(at);
                        (self.lines.iter().filter(unread)).max_by_key(|known| known.start_us)
                    })
                    .is_some_and(|owner| owner.id == line.id)
            })
            .copied()
    }

    /// The least a hearing of the name at `at_us` scores to call `line` by its sound: [`LEAST_SCORE`], and [`NEAR_SCORE`] in one begun
    /// offline, as no words will come to settle it (E25, Kai 30 Dec: calls at 0.817 and 0.851 waited 4.5 s and 10.1 s for a line's
    /// end). Over the lamp's own words the bar stays, as its voice may sound like its name, and asleep the one that wakes it.
    fn bar(&self, line: &Line, at_us: u64) -> f32 {
        if line.offline && !line.asleep && self.not_its_own.contains(&at_us) {
            NEAR_SCORE
        } else {
            LEAST_SCORE
        }
    }

    /// Whether `line` is a call by the lamp's name. The sound of it is the first sign: it calls at once, and the lamp looks up while they
    /// still speak. What a line is, its words say: with the name in one of its readings it is a call. Without, whom it is for is asked as of
    /// any line. Where no word was said, the look was all. Among people the
    /// name was written in one of 26 lines with so sure a sound, and in 212 of 216 calls (hear-m2 on #13080, 29 Dec).
    ///
    /// The words can't say it where nobody could read them, nor asleep: there the ears tell no word of a line in which the name isn't written,
    /// and say by its turn that it had some. A lamp mentioned in the sentence explains the sound too: ask whom they meant.
    fn is_named(&self, line: &Line) -> bool {
        let withheld = line.asleep && line.wordless && !line.unread && !line.no_word;
        // Which words are a greeting the ears know better than a list of three. The name has to be read all the same: they can be wrong.
        let greeted = self.was_greeted(line);
        if greeted == Some(true) && line.has_name && !withheld {
            return true;
        }
        // Not greeted, a sleeping lamp wakes by no sound: "Lamp" alone needn't wake it (the product owner, 30 Dec). Whom it was for is asked.
        let by_words = greeted == Some(false) && !line.opening.names;
        if line.opening.mention || withheld || by_words {
            return false;
        }
        line.opening.names
            // The surest may lie before the words, and a softer one behind them: they call again.
            || self.hearings_in(line).any(|(at, score)| {
                let read = line.heard || line.words_until_us.is_some_and(|until| at <= until);
                // Of a line begun asleep and over once the lamp is awake every word is told, as of any: there too they say what it was.
                let bare = line.asleep && line.wordless;
                let sound_calls = !read || line.unread || bare || line.written;
                score >= self.bar(line, at) && sound_calls || line.opening.nearly && score >= NEAR_SCORE
            })
    }

    /// The verdict on `line` at `now_us`, and the best hearing of the name
    /// in its window, called or not (a near miss shows, for the detector's
    /// tuning). None while it can still be called.
    fn judge(&self, line: &Line, now_us: u64) -> Option<(Called, Option<f32>)> {
        // The start of a stop or a pause already said.
        if line.asked.is_some() {
            let called = Called {
                open: false,
                why: None,
            };
            return Some((called, None));
        }
        let start_us = line.start_us;
        let last_us = line.ended_us.unwrap_or(line.open_us);
        let score = self.best_hearing(line).map(|(_, score)| score);
        let tapped = self.taps.iter().any(|&at_us| {
            at_us <= start_us.saturating_add(TAPPED_INTO_US)
                && at_us.saturating_add(TAPPED_BEFORE_US) >= start_us
        });
        let why = if line.opened == Some(OpenedBy::Typed) {
            Some(CalledWhy::Typed)
        } else if line.opened == Some(OpenedBy::Computer) {
            Some(CalledWhy::Computer)
        } else if tapped || line.opened == Some(OpenedBy::Touch) {
            Some(CalledWhy::Touch)
        } else if self.is_named(line) {
            Some(CalledWhy::Name)
        } else if line.better_comes
            || self.rises_in(line) && now_us < last_us.saturating_add(LINE_LONGEST_US)
        {
            return None;
        } else if let Some(answer) = line.answer {
            matches!(answer, Answer::ForTheLamp | Answer::ByName).then_some(CalledWhy::ForMe)
        } else if line.wordless {
            None
        } else if line.heard || now_us < last_us.saturating_add(LINE_LONGEST_US) {
            return None;
        } else {
            None
        };
        Some((
            Called {
                open: why.is_some(),
                why,
            },
            score,
        ))
    }
}

impl Line {
    /// One of its readings opens like this.
    fn opens(&mut self, opening: asked::Opening) {
        self.written |= opening.names || opening.written;
        self.opening = opening;
    }

    /// Asked at a pause with the same words, its answer is already on its way, or here.
    fn wait_for_answer(&mut self, to_ask: &mut Vec<String>) {
        if !self.waits
            && self.answer.is_none()
            && !self
                .pause
                .as_ref()
                .is_some_and(|pause| pause.to == ToWhom::Asked)
        {
            to_ask.push(self.id.clone());
        }
        self.waits = true;
    }

    /// It is over, and its words are a "wait" and nothing else.
    fn is_a_wait_alone(&self) -> bool {
        let words = self.over.as_ref().and_then(|over| over.words.as_deref());
        words.and_then(asked::stop_or_pause) == Some(CallKind::Pause)
    }

    /// Called by the lamp's name, which none of its readings has yet.
    fn by_sound_alone(&self) -> bool {
        let by_name = (self.called).is_some_and(|(called, _)| called.why == Some(CalledWhy::Name));
        by_name && !self.written && !self.opening.names
    }

    /// It called the lamp, as was said of it.
    fn calls(&self) -> bool {
        self.called.is_some_and(|(called, _)| called.open)
    }

    /// Others have spoken on, and it is to be known whether whoever called had finished before them.
    fn goes_by_their_own(&self) -> bool {
        self.followed && !self.heard && self.ended_us.is_none()
    }

    /// Others follow: nobody is asked about the newest words any more, if there are any before them that may be theirs alone.
    fn is_followed(&mut self, pauses: &mut Vec<String>) {
        self.followed = true;
        if let Some(pause) = (self.pause.as_mut()).filter(|_| !self.own.is_empty()) {
            // It was never said that whoever called is in the middle of them.
            pause.waited_us.clear();
            pauses.retain(|asked| *asked != self.id);
        }
    }

    /// The lamp holds it for its own, as far as is known by now: it called, or its words at this pause were for the lamp.
    fn is_held(&self) -> bool {
        let for_it = |pause: &Pause| {
            let to = pause.to;
            matches!(to, ToWhom::Said(Answer::ForTheLamp | Answer::ByName))
        };
        self.calls() || !self.to_others && self.pause.as_ref().is_some_and(for_it)
    }

    /// It asked for a stop or a pause, and that was said.
    fn stops(&self) -> bool {
        self.asked.is_some() && !self.unsure
    }

    /// Whether it is known what a stop word heard in it was: a stop or a pause, as was said, or neither.
    fn word_is_known(&self) -> bool {
        let said = self.stops();
        // Called, and nothing in it is held for any more: they are talking to the lamp.
        let called = self.asked.is_none() && self.called.is_some_and(|(called, _)| called.open);
        self.settled || said || called && self.judged
    }

    /// Whether what sounded at `at_us` was in it.
    fn has(&self, at_us: u64) -> bool {
        self.start_us <= at_us && self.ended_us.is_none_or(|ended_us| at_us <= ended_us)
    }
}

/// The verdict on `line`, judged already: for good, once its words are read
/// (`settled`, contract 0.114), or an early one.
fn verdict_on(line: &Line, settled: bool, now_us: u64) -> CallVerdict {
    let none = Called {
        open: false,
        why: None,
    };
    let (called, score) = match (line.asked, line.called) {
        (None, Some(called)) => called,
        _ => (none, None),
    };
    let start = (called.open && line.named).then_some(CallKind::Start);
    // Facts for the model that answers the line, once it is over.
    let mut over = Vec::new();
    if settled && line.over_words {
        over.push(OverWhat::Words);
    }
    if settled && line.over_a_move {
        over.push(OverWhat::Move);
    }
    CallVerdict {
        line: line.id.clone(),
        kind: line.asked.or(start),
        said_to: (settled && !called.open && line.asked.is_none())
            .then_some(line.said_to.unwrap_or(pai_msgs::SaidTo::NotKnown)),
        called,
        score,
        waited_ms: waited_ms(line.start_us, now_us),
        at_us: now_us,
        settled,
        over,
        // Not while the model is asked: what the word was isn't known yet.
        stop_sound: (settled || called.open) && line.stop_at_us.is_some(),
        ended_us: line.ended_us.filter(|_| settled),
        // The judge already knows a greeting by the final words and
        // asks nobody then. A partial opening or sound alone cannot do it.
        name_confirmed: settled
            && matches!(called.why, Some(CalledWhy::ForMe | CalledWhy::Name))
            && (line.answer == Some(Answer::ByName)
                || (line.answer.is_none() && line.heard && !line.wordless && line.opening.names)),
        seems_for_it: line.seems
            && !line.to_others
            && !settled
            && !called.open
            && line.asked.is_none(),
        name_read: false,
        again: None,
        care: false,
    }
}

/// Whether somebody just began to say `line`: nothing typed, no computer's, and no hand opened it. What did calls it already.
fn is_spoken(line: &HearingLine) -> bool {
    !matches!(
        line.opened,
        Some(OpenedBy::Computer | OpenedBy::Typed | OpenedBy::Touch)
    )
}

/// From `start_us` to `now_us`, as a verdict says it.
fn waited_ms(start_us: u64, now_us: u64) -> u32 {
    u32::try_from(now_us.saturating_sub(start_us) / 1_000).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
