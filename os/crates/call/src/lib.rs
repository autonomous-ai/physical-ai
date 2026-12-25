//! pai-call: was the lamp called? (Brain v3, `docs/call.md`).
//!
//! For each line a person begins (`hearing/turn`), one verdict on
//! `call/verdict`. Three things call a line faster than a thought could, by
//! the voice's own rules under the product's simple call (the contract's
//! "When a line is called"); for any other line the brain decides:
//!
//! - by a **tap**: a tap of the head or a press of the main button let go no
//!   more than [`TAPPED_BEFORE_US`] before the line began, or while it is
//!   still being judged; one that stopped the lamp's speech is no call, and
//!   one read more than [`TAP_FRESH_US`] after it was let go is not taken;
//! - in the conversation's **window**: begun while the lamp speaks, or
//!   within [`WINDOW_US`] of where its words ended, played to their end or
//!   cut (a stop keeps the window); or within [`CALL_CARRIES_US`] of the end
//!   of a line called by its name or a tap (a stop ends that carry). It is a
//!   line's, not a sound's: one over with no word in it goes on with nothing;
//! - by its **name**: `pai-name` heard it at [`LEAST_SCORE`] or more, begun
//!   no earlier than [`NAME_BEFORE_US`] before the line and no later than
//!   [`NAME_AT_THE_START_US`] into it, or its words open with "Hey Lamp", or
//!   with nearly that where the name was nearly heard ([`NEAR_SCORE`]);
//! - with none of these, by the **brain**: the stream says the line is for the
//!   lamp (`thought/listening`). No rule of this program's weighs it.
//!
//! A tap or the window decides at once, at the line's first sign. The name
//! decides as soon as its hearing is read. A line with neither waits for the
//! stream's one answer, and is not called at its no, or with no answer
//! [`STREAM_WITHIN_US`] after its end, or once it is over with no word in it.
//! Each line is
//! judged exactly once, and a line first seen already ended is not judged:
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
pub use asked::opens_with;

use pai_msgs::{
    CallKind, CallVerdict, Called, CalledWhy, HearingLine, OpenedBy, OverWhat, ThoughtListening,
    TurnState, Voice, Went,
};
use std::collections::VecDeque;

/// The bus name pai-call publishes under.
pub const PUBLISHER: &str = "call";
/// The bus name it reads its topics under.
pub const SUBSCRIBER: &str = "call";
/// Every name pai-call publishes under.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
/// Every name it subscribes under.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// The least a hearing scores to call the lamp: the voice's bar.
pub const LEAST_SCORE: f32 = 0.9;
/// A hearing under the bar, but this high, calls a line whose words are a
/// greeting alone, or a greeting and a word begun as the name is ("Hey,
/// Lap"): the sound and the words each nearly have the call. On lamp-dbda on
/// 24 Dec, 4 of 16 "Hey Lamp"s scored 0.850 to 0.869, and only one was
/// written as such. With any word after the greeting, "Hey man" and "Hello
/// Max" called too, 4 of 112 such lines (hear-m2, #12464). It goes with the
/// words' bridge.
pub const NEAR_SCORE: f32 = 0.8;
/// A stop word heard no more than this before the name's start is the name
/// itself: "Hey Lamp" sets the stop model off. On the test lamp on 24 Dec it
/// did in 4 of 8 calls, and 3 were never answered (hear-m2, #12464): the stop
/// 0.2 to 0.3 s into those lines, and the name's start told as 0.4 to 0.5 s
/// into them. After the name's start it is a stop: in a quick "Hey Lamp,
/// stop" by a computer's voice it was heard 0.04 to 0.23 s after it.
const BEFORE_THE_NAME_US: u64 = 500_000;
/// The name counts for a line if it began to be heard no more than this
/// before the line began: the name is the first thing said, and the voice
/// takes a moment to be sure someone is speaking. The voice's own.
pub const NAME_BEFORE_US: u64 = 1_500_000;
/// How far into a line a hearing of the name may begin and still be its
/// opening: the voice's widest, for "Hey, … Lamp." with a pause in it (a
/// played one was heard 1.93 s in, 26 Nov).
pub const NAME_AT_THE_START_US: u64 = 2_500_000;
/// A line begun within this of where the lamp's words ended goes on with
/// the conversation: the product owner's 20 s window, which any answer
/// renews and a stop keeps.
pub const WINDOW_US: u64 = 20_000_000;
/// A line begun within this of the end of a call is the call's ("Hey Lamp,
/// what's the weather" … "in Hanoi"), before the lamp has spoken. A stop
/// ends it.
pub const CALL_CARRIES_US: u64 = 15_000_000;
/// A tap calls a line begun no more than this after it was let go: the tap
/// asks the lamp to listen, and the person may take a breath first.
pub const TAPPED_BEFORE_US: u64 = 8_000_000;
/// A tap let go no more than this into a line calls it. A later one, while
/// the line waits for the stream, is for the next line.
pub const TAPPED_INTO_US: u64 = 3_300_000;
/// A tap let go longer ago than this, by the time it is read, is not taken.
pub const TAP_FRESH_US: u64 = 2_000_000;
/// A tap whose hand arrived no later than this after the lamp was last seen
/// speaking stopped it, and is no call.
pub const STOPPED_SPEECH_US: u64 = 40_000;
/// A line waits this long after its end for the stream's step. Its words come
/// up to 3 s after its end, the step under way is never cut for them, and only
/// the next one answers: with steps of 4.9 s (tests-9674, 24 Dec) that is
/// 12.8 s. At 8 s its yes could come too late, and the answer was let go: the
/// lamp said nothing.
pub const STREAM_WITHIN_US: u64 = 14_000_000;
/// A line begun no more than this before a stop the model heard is the line
/// that said it.
const HEARD_BEFORE_LINE_US: u64 = 1_500_000;
/// A line the voice never said began is timed by its words, which come this
/// long at most after a stop the model heard in it: 1.8 and 2.0 s in two on
/// the test lamp, 24 Dec.
const HEARD_BEFORE_WORDS_US: u64 = 3_000_000;
/// A line whose end is never said is given up this long after it began.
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
    /// Called by its name or a tap: its end starts the call's carry.
    a_call: bool,
    /// When it ended, once said.
    ended_us: Option<u64>,
    /// The stream took it as said to the lamp.
    for_the_lamp: Option<bool>,
    /// How its words open.
    opening: asked::Opening,
    /// Who opened it, when its words are read (contract 0.114): typed on the
    /// lamp itself, by a hand or by a paired computer, it is for the lamp.
    opened: Option<OpenedBy>,
    /// Begun while the lamp's words were paused.
    in_a_pause: bool,
    /// The stop or pause heard in it so far.
    asked: Option<CallKind>,
    /// It was asked of the lamp's words, not of its body or a skill alone.
    asked_of_words: bool,
    /// That pause was a hearing that couldn't say "stop" from "wait", and
    /// its words haven't told yet.
    unsure: bool,
    /// When a model last heard a stop or a pause in it.
    stop_at_us: Option<u64>,
    /// How it was called, once judged, and the name's score.
    called: Option<(Called, Option<f32>)>,
    /// It is over, its words read if it had any: once judged, its settled
    /// verdict is said, once.
    heard: bool,
    /// It is over and no word was in it: a sound, not something said.
    wordless: bool,
    settled: bool,
    /// It was said, early, that only the stream can still call it.
    waits: bool,
    /// Its name was said on a verdict (`kind` `start`).
    named: bool,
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
    /// Each hearing of the name: when it began, and its score.
    hearings: VecDeque<(u64, f32)>,
    /// When each tap that calls was let go.
    taps: VecDeque<u64>,
    /// Where the lamp's words last ended, played to their end or cut, by the voice's own clock.
    words_ended_us: Option<u64>,
    /// The lamp speaks now (`voice/state`).
    speaking: bool,
    /// The ask whose line plays now, unseen on `voice/state` ([`Call::unshown`]).
    unshown: Option<String>,
    /// When the lamp was last seen speaking.
    speaking_seen_us: Option<u64>,
    /// Where the call's carry runs from: the end of the last line called by
    /// its name or a tap (its verdict, until its end is read). None after a
    /// stop.
    called_us: Option<u64>,
    /// When the speech going on began.
    speech_began_us: Option<u64>,
    /// When the lamp was last told to pause, until it speaks again or stops.
    paused_us: Option<u64>,
    /// When its body last moved or a skill last ran.
    acted_us: Option<u64>,
    /// The last stop or pause a model heard before its line had begun.
    before_a_line: Option<BeforeALine>,
    /// Verdicts to say beside each line's first: a stop, a pause, or a line
    /// that asked more than the stop heard in it.
    more: Vec<CallVerdict>,
}

impl Call {
    pub fn new() -> Self {
        Self::default()
    }

    /// A line's state on `hearing/turn`: a line not seen before begins at
    /// `since_us`, unless it is first seen ended. A call's end starts its
    /// carry.
    pub fn turn(&mut self, line: &str, state: TurnState, since_us: u64) {
        if let Some(known) = self.lines.iter_mut().find(|known| known.id == line) {
            if state == TurnState::Ended {
                known.ended_us.get_or_insert(since_us);
                if known.a_call && self.called_us.is_some() {
                    self.called_us = Some(since_us);
                }
            }
            return;
        }
        // A model can hear "stop" before the voice is sure someone speaks.
        // The line it was the start of asked it.
        let asked = self.before_a_line.filter(|heard| {
            since_us <= heard.at_us && heard.at_us - since_us <= HEARD_BEFORE_LINE_US
        });
        if asked.is_some() {
            self.before_a_line = None;
        }
        self.lines.push_back(Line {
            id: line.to_owned(),
            start_us: since_us,
            // Its sound is gone: nothing waits on its verdict.
            judged: state == TurnState::Ended,
            over_words: self.spoke_at(since_us) || asked.is_some_and(|heard| heard.of_words),
            over_a_move: self.acts(since_us) || asked.is_some_and(|heard| !heard.of_words),
            a_call: false,
            ended_us: None,
            for_the_lamp: None,
            opening: asked::Opening::default(),
            opened: None,
            in_a_pause: self.paused_us.is_some(),
            asked: asked.map(|heard| heard.kind),
            asked_of_words: asked.is_some_and(|heard| heard.of_words),
            unsure: asked.is_some_and(|heard| heard.unsure),
            stop_at_us: asked.map(|heard| heard.at_us),
            called: None,
            heard: false,
            wordless: false,
            settled: false,
            waits: false,
            named: false,
        });
        while self.lines.len() > LINES_KEPT {
            self.lines.pop_front();
        }
        self.take_back_pauses();
    }

    /// What the stream took a line for (`thought/listening`): its one answer for
    /// the line. A yes calls it; after a no, or no judgement of any step, nothing
    /// can, and it isn't waited for.
    pub fn thought(&mut self, heard: &ThoughtListening) {
        if let Some(line) = self.lines.iter_mut().find(|line| line.id == heard.line) {
            line.for_the_lamp.get_or_insert(heard.for_me);
        }
    }

    /// A stop or a pause heard by the model (`stop/heard`), read at `now_us`.
    /// Only while the lamp speaks, moves or runs a skill, in a line begun over
    /// one of them, or a stop while it is paused: at any other time they are
    /// ordinary words. Over a move alone it asks nothing of the voice, so it
    /// opens no window, and a line that only sounded like one is judged as any
    /// other: talk in the room beside a moving lamp is not for it. The
    /// line's start counts, not only the voice's state now: the voice cuts
    /// its words at the person's first sound, before the model hears the
    /// whole word (the owner's first stop, 23 Dec 11:24, cut as he began).
    ///
    /// With no word named (`None`), the model couldn't say which: a pause,
    /// `unsure` (contract 0.67), so the lamp goes still at once, body and
    /// voice. The line's words then make it a stop, or say it was none.
    ///
    /// False when it asked nothing: there was nothing for it to stop.
    pub fn stop_heard(&mut self, word: Option<CallKind>, now_us: u64) -> bool {
        let unsure = word.is_none();
        let kind = word.unwrap_or(CallKind::Pause);
        let open = self.lines.iter().rposition(|line| line.ended_us.is_none());
        let over = self.speaks() || open.is_some_and(|index| self.lines[index].over_words);
        let acts = self.acts(now_us) || open.is_some_and(|index| self.lines[index].over_a_move);
        let wanted = match kind {
            CallKind::Stop => over || acts || self.paused_us.is_some(),
            CallKind::Pause if over => self.paused_us.is_none(),
            CallKind::Pause => acts,
            CallKind::Start => false,
        };
        if !wanted {
            return false;
        }
        match open {
            Some(index) => {
                let line = &mut self.lines[index];
                line.unsure = unsure && line.asked.is_none();
                line.stop_at_us = Some(now_us);
                self.ask(index, kind, over, now_us);
            }
            None => {
                self.before_a_line = Some(BeforeALine {
                    kind,
                    unsure,
                    of_words: over,
                    at_us: now_us,
                });
                self.pause_words(kind, over, now_us);
                self.say(String::new(), now_us, kind, unsure, now_us);
            }
        }
        true
    }

    /// A line's words, once it is over (`hearing/line`), read at `now_us`:
    /// the backup for what no model heard, and what tells "stop" from "stop,
    /// and what time is it".
    pub fn words(&mut self, heard: &HearingLine, now_us: u64) {
        if !heard.r#final {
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
        let speaks = self.speaks();
        let line = &mut self.lines[index];
        if line.settled {
            return;
        }
        line.heard = true;
        // A voice before 0.114 says a typed line so.
        let typed = heard.called.why == Some(CalledWhy::Typed);
        line.opened = heard.opened.or(typed.then_some(OpenedBy::Typed));
        // One seen only once it was over is judged now: its words are here.
        line.judged &= line.called.is_some() || line.asked.is_some();
        let Some(words) = heard.words.as_deref() else {
            line.wordless = true;
            // Taken for the talk going on as it began, before it was known
            // that nothing was said: judged again by what is known now.
            let window = |(called, _): (Called, _)| called.why == Some(CalledWhy::Window);
            if line.asked.is_none() && line.called.is_some_and(window) {
                self.lines[index].called = self.judge(&self.lines[index], now_us);
            }
            return;
        };
        // The sound and the words agree on a stop: what else is in a short
        // line is the name, written wrong.
        let kind = asked::stop_or_pause(words)
            .or_else(|| line.stop_at_us.and_then(|_| asked::ends_in_one(words)));
        match (line.asked, kind) {
            // One word, or none: the stop itself, written wrong ("Top."). What
            // the model heard stands, and the line is never answered. Not so
            // if it may have been a stop and the word is the lamp's name.
            (Some(_), None)
                if words.split_whitespace().nth(1).is_none()
                    && !(line.unsure && asked::only_the_name(words)) => {}
            // The same over a move alone, where it may be talk in the room:
            // judged as if the model had heard nothing.
            (Some(_), None) if !line.asked_of_words => {
                line.asked = None;
                line.unsure = false;
                line.judged = false;
                line.opening = asked::opening(words);
            }
            // It asked more than the stop the model heard, or the model was
            // wrong: a line begun over the lamp's words is answered.
            (Some(_), None) => {
                line.asked = None;
                line.unsure = false;
                line.judged = true;
                let window = Called {
                    open: true,
                    why: Some(CalledWhy::Window),
                };
                line.called = Some((window, None));
                let verdict = CallVerdict {
                    line: line.id.clone(),
                    called: Called {
                        open: true,
                        why: Some(CalledWhy::Window),
                    },
                    score: None,
                    waited_ms: waited_ms(line.start_us, now_us),
                    at_us: now_us,
                    kind: None,
                    unsure: false,
                    settled: false,
                    over: Vec::new(),
                    stop_sound: false,
                    ended_us: None,
                };
                self.more.push(verdict);
            }
            // It was "wait": the pause stands, and is not asked again. The
            // settled verdict says so, and ends the body's hold (`pai-gate`).
            (Some(CallKind::Pause), Some(CallKind::Pause)) if line.unsure => line.unsure = false,
            (_, Some(kind)) => {
                if kind == CallKind::Stop {
                    line.unsure = false;
                }
                // Words come after the line's end. If the lamp has begun to
                // say something else since, the stop was not for that.
                let new_speech = speaks
                    && self
                        .speech_began_us
                        .is_some_and(|began_us| began_us > line.start_us);
                let wanted = match kind {
                    // A stop just after its words, the lamp quiet, has nothing
                    // to ask (the owner's third, 23 Dec: 11 s after the second).
                    CallKind::Stop => {
                        line.over_words
                            || line.over_a_move
                            || line.in_a_pause
                            || self.words_ended_us.is_some_and(|ended_us| {
                                line.start_us >= ended_us && line.start_us - ended_us <= WINDOW_US
                            })
                    }
                    // "Wait" said in a pause keeps it: quiet, not an "okay".
                    _ if self.paused_us.is_some() => line.in_a_pause || line.over_a_move,
                    _ => line.over_words || line.over_a_move,
                };
                let of_words = line.over_words || line.in_a_pause;
                if wanted && !new_speech {
                    self.ask(index, kind, of_words, now_us);
                }
            }
            (None, None) => line.opening = asked::opening(words),
        }
    }

    /// The line at `index` asked for a stop or a pause: said at once, once,
    /// though a stop still counts after a pause ("wait, stop").
    fn ask(&mut self, index: usize, kind: CallKind, of_words: bool, now_us: u64) {
        let line = &mut self.lines[index];
        if line.asked == Some(kind) || line.asked == Some(CallKind::Stop) {
            return;
        }
        line.asked = Some(kind);
        line.asked_of_words |= of_words;
        line.judged = true;
        let (id, start_us, unsure) = (line.id.clone(), line.start_us, line.unsure);
        self.pause_words(kind, of_words, now_us);
        self.say(id, start_us, kind, unsure, now_us);
    }

    /// A pause of the lamp's words runs from now, and a stop ends one. A
    /// pause of its body alone leaves its words as they were.
    fn pause_words(&mut self, kind: CallKind, of_words: bool, now_us: u64) {
        match kind {
            CallKind::Pause if of_words => self.paused_us = Some(now_us),
            CallKind::Pause => {}
            _ => self.paused_us = None,
        }
    }

    /// A stop or a pause: acted on, never answered. A stop says when its line ended, if it has: what
    /// was asked after that is no part of what it ends.
    fn say(&mut self, line: String, start_us: u64, kind: CallKind, unsure: bool, now_us: u64) {
        let known = self.lines.iter().find(|known| known.id == line);
        let ended_us = known
            .and_then(|known| known.ended_us)
            .filter(|_| kind == CallKind::Stop);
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
            unsure,
            settled: false,
            over: Vec::new(),
            stop_sound: false,
            ended_us,
        });
    }

    /// The lamp's name heard (`name/heard`), or nearly (`name/near`), begun at
    /// `began_us`.
    pub fn heard(&mut self, score: f32, began_us: u64) {
        if !score.is_finite() {
            return;
        }
        self.hearings.push_back((began_us, score.clamp(0.0, 1.0)));
        while self.hearings.len() > HEARINGS_KEPT {
            self.hearings.pop_front();
        }
        self.take_back_pauses();
    }

    /// Whether a stop word heard at `at_us` was the name, heard at its bar.
    fn is_the_name(&self, at_us: u64) -> bool {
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
            let line = &mut self.lines[index];
            line.asked = None;
            line.unsure = false;
            line.judged = false;
            if line.asked_of_words {
                self.paused_us = None;
            }
        }
    }

    /// A tap of the head or a press of the main button (`controls/touch`),
    /// its hand arrived at `began_us` and let go at `released_us`, read at
    /// `now_us`. True if it is taken as a call.
    pub fn tapped(&mut self, began_us: u64, released_us: u64, now_us: u64) -> bool {
        if now_us.saturating_sub(released_us) >= TAP_FRESH_US {
            return false;
        }
        let stopped_speech = self.speaks()
            || self
                .speaking_seen_us
                .is_some_and(|seen| seen.saturating_add(STOPPED_SPEECH_US) >= began_us);
        if stopped_speech {
            return false;
        }
        self.taps.push_back(released_us);
        while self.taps.len() > TAPS_KEPT {
            self.taps.pop_front();
        }
        true
    }

    /// What the voice is doing (`voice/state`), said at `at_us` by its own clock, as a line's start
    /// is: the voice cuts its words for a line a few milliseconds before that line begins, and this
    /// may be read after both. Played to their end or cut, the window runs from where they ended.
    pub fn voice(&mut self, state: Voice, at_us: u64) {
        let spoke = self.speaking;
        self.speaking = state == Voice::Speaking;
        if self.speaking && !spoke {
            // It says one thing at a time: a line it said before this is over.
            self.unshown = None;
            self.speech_began_us = Some(at_us);
            self.paused_us = None;
        }
        if self.speaking {
            self.speaking_seen_us = Some(at_us);
        } else if spoke {
            self.words_ended_us = Some(at_us);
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

    /// A line that is no reply begins at `at_us` (`voice/line`), said for `ask`: a hello, a remark, a
    /// skill's words. `voice/state` never shows it as speech, so that a computer's hold on the body
    /// outlives its own say; its outcome tells where it ended ([`Self::said`]). A line with no ask has
    /// no end told, so nothing is kept of it but that the one before is over.
    pub fn unshown(&mut self, ask: Option<&str>, at_us: u64) {
        self.unshown_ended(at_us);
        if let Some(ask) = ask {
            self.unshown = Some(ask.to_owned());
            self.speech_began_us = Some(at_us);
            self.paused_us = None;
        }
    }

    /// How the voice's act for `ask` went (`robot/outcome`), at `at_us`. Each of the lamp's lines has
    /// one end: of a line `voice/state` showed, that is the one told there ([`Self::voice`]), and this,
    /// seconds after a cut, doesn't move it; of any other, it is this. A stop ends the call's carry.
    pub fn said(&mut self, ask: &str, went: Went, at_us: u64) {
        if self.unshown.as_deref() == Some(ask) {
            self.unshown_ended(at_us);
        }
        if went == Went::Cut {
            self.called_us = None;
        }
    }

    /// The voice began anew at `at_us`: what it was saying is over, and no outcome will tell.
    pub fn new_voice(&mut self, at_us: u64) {
        self.unshown_ended(at_us);
    }

    fn unshown_ended(&mut self, at_us: u64) {
        if self.unshown.take().is_some() {
            self.words_ended_us = Some(at_us);
            self.speaking_seen_us = Some(at_us);
        }
    }

    /// The best hearing of the name in `line`'s window, when it was under the
    /// bar ([`LEAST_SCORE`]): only the line's words can make that a call.
    pub fn nearly_named(&self, line: &str) -> Option<f32> {
        let line = self.lines.iter().find(|known| known.id == line)?;
        self.best_hearing(line).filter(|&score| score < LEAST_SCORE)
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
        let mut verdicts = std::mem::take(&mut self.more);
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            if line.judged {
                continue;
            }
            let start_us = line.start_us;
            let Some((called, score)) = self.judge(line, now_us) else {
                // Its words are read and only the stream can still call it:
                // said once, so the voice lets the turn go meanwhile.
                if line.heard && !line.waits {
                    self.lines[index].waits = true;
                    verdicts.push(verdict_on(&self.lines[index], false, now_us));
                }
                continue;
            };
            // The name heard in it, whatever called it: the lamp turns to who
            // said it, and the next line goes on with the call.
            let kind = (called.open && line.asked.is_none() && self.is_named(line))
                .then_some(CallKind::Start);
            let a_call = kind.is_some()
                || matches!(
                    called.why,
                    Some(CalledWhy::Name | CalledWhy::Touch | CalledWhy::Typed)
                );
            if a_call {
                self.called_us = Some(line.ended_us.unwrap_or(now_us));
            }
            let line = &mut self.lines[index];
            line.judged = true;
            line.a_call = a_call;
            line.called = Some((called, score));
            line.named |= kind == Some(CallKind::Start);
            // A computer's line has its settled verdict alone.
            if called.why == Some(CalledWhy::Computer) {
                continue;
            }
            // A stop or a pause was said as one, and its words may still ask
            // more ("Stop, what time is it?"): no "not called" of it, which
            // would end the voice's turn. One still `unsure` only names the
            // line of a stop heard before it began, for `pai-gate`.
            if line.asked.is_some() && !line.unsure {
                continue;
            }
            verdicts.push(CallVerdict {
                line: line.id.clone(),
                called,
                score,
                waited_ms: waited_ms(start_us, now_us),
                at_us: now_us,
                kind,
                unsure: line.unsure,
                settled: false,
                over: Vec::new(),
                stop_sound: false,
                ended_us: None,
            });
        }
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            // The name heard in a line something else called first: said as
            // soon as it is heard, for the lamp turns to who called it.
            let calls = line.called.is_some_and(|(called, _)| called.open) && line.asked.is_none();
            let named = calls && !line.named && self.is_named(line);
            // A stop said since ends the call, however late its name is known.
            let stopped = self
                .lines
                .iter()
                .skip(index)
                .any(|later| later.asked == Some(CallKind::Stop));
            let line = &mut self.lines[index];
            if named {
                line.named = true;
                if !stopped {
                    line.a_call = true;
                    // A newer call's end stands: the name may be an older line's.
                    self.called_us = self.called_us.max(Some(line.ended_us.unwrap_or(now_us)));
                }
                verdicts.push(verdict_on(line, false, now_us));
            }
            // Last, so what it asked is said before it is told for good.
            if line.heard && line.judged && !line.settled {
                line.settled = true;
                verdicts.push(verdict_on(line, true, now_us));
            }
        }
        verdicts
    }

    /// The best hearing of the name that opens `line`. One name opens one
    /// line: said in the line before, it is that one's, however soon `line`
    /// began ("Hey Lamp, what time is it?", then "The kettle is on").
    fn best_hearing(&self, line: &Line) -> Option<f32> {
        self.hearings
            .iter()
            .filter(|&&(began_us, _)| {
                line.may_open_at(began_us)
                    && !self
                        .lines
                        .iter()
                        .take_while(|before| before.id != line.id)
                        .any(|before| before.may_open_at(began_us))
            })
            .map(|&(_, score)| score)
            .reduce(f32::max)
    }

    /// Whether the lamp's name was heard in `line`, or is in its words.
    fn is_named(&self, line: &Line) -> bool {
        line.opening.names
            || self.best_hearing(line).is_some_and(|score| {
                score >= LEAST_SCORE || line.opening.nearly && score >= NEAR_SCORE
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
        let (start_us, over_words) = (line.start_us, line.over_words);
        let score = self.best_hearing(line);
        let tapped = self.taps.iter().any(|&at_us| {
            at_us <= start_us.saturating_add(TAPPED_INTO_US)
                && at_us.saturating_add(TAPPED_BEFORE_US) >= start_us
        });
        // Only what ended before the line began: what the lamp says while the
        // line waits for the stream is not a conversation it was begun in.
        let since = |at: Option<u64>, within: u64| {
            at.and_then(|at_us| start_us.checked_sub(at_us))
                .is_some_and(|gone_us| gone_us <= within)
        };
        let going_on = !line.wordless
            && (over_words
                || since(self.words_ended_us, WINDOW_US)
                || since(self.paused_us, WINDOW_US)
                || since(self.called_us, CALL_CARRIES_US));
        let why = if line.opened == Some(OpenedBy::Typed) {
            Some(CalledWhy::Typed)
        } else if line.opened == Some(OpenedBy::Computer) {
            Some(CalledWhy::Computer)
        } else if tapped || line.opened == Some(OpenedBy::Touch) {
            Some(CalledWhy::Touch)
        } else if going_on {
            Some(CalledWhy::Window)
        } else if self.is_named(line) {
            Some(CalledWhy::Name)
        } else if let Some(for_me) = line.for_the_lamp {
            for_me.then_some(CalledWhy::ForMe)
        } else if line.wordless {
            None
        } else {
            let until_us = line.ended_us.map_or_else(
                || start_us.saturating_add(LINE_LONGEST_US),
                |at_us| at_us.saturating_add(STREAM_WITHIN_US),
            );
            if now_us < until_us {
                return None;
            }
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
    /// Whether a name begun at `began_us` can be this line's opening: not one
    /// begun once the line was over.
    fn may_open_at(&self, began_us: u64) -> bool {
        began_us.saturating_add(NAME_BEFORE_US) >= self.start_us
            && began_us <= self.start_us.saturating_add(NAME_AT_THE_START_US)
            && self.ended_us.is_none_or(|ended_us| began_us <= ended_us)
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
    if settled && (line.over_words || line.in_a_pause) {
        over.push(OverWhat::Words);
    }
    if settled && line.over_a_move {
        over.push(OverWhat::Move);
    }
    CallVerdict {
        line: line.id.clone(),
        kind: line.asked.or(start),
        called,
        score,
        waited_ms: waited_ms(line.start_us, now_us),
        at_us: now_us,
        unsure: false,
        settled,
        over,
        stop_sound: settled && line.stop_at_us.is_some(),
        ended_us: line.ended_us.filter(|_| settled),
    }
}

/// From `start_us` to `now_us`, as a verdict says it.
fn waited_ms(start_us: u64, now_us: u64) -> u32 {
    u32::try_from(now_us.saturating_sub(start_us) / 1_000).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
