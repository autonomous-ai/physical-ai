//! A sound that begins while an answer is awaited, none of it heard yet, is
//! a line only once a word is heard in it: a person's words take the turn,
//! and the room's sounds leave the answer to be said
//! (`docs/duplex-listening.md`, "A sound while an answer is awaited"). On
//! the ReSpeaker Lite it is so for every line begun with the lamp quiet
//! (#12837, "On the ReSpeaker Lite").
//!
//! The Lite's chip lifts an empty room to about -30 dBFS, and the detector
//! opens lines on it that hear no words. Admitted at once, as everywhere
//! else, each such line cancels the request before it and takes its place:
//! on lamp-9e5f on 24 December those answers came 4.2 to 7.6 s after their
//! asks, against about 2.6 s on v1. So here a quiet-room line is held,
//! accepted by the admission but not yet a turn, while its blocks, its
//! pre-roll first and then each as it comes, in order, go to a
//! speech-to-text stream of the veto's own
//! ([`crate::stop_words::RelayEars::for_lite_lines`]):
//!
//! - **a word heard,** an interim result's or the last: admitted at once,
//!   with every block kept, as an ordinary admission carries its pre-roll.
//! - **no word by its end:** its words are asked for, and it stays held
//!   until they come. None: the room's, never admitted. Nothing is
//!   cancelled and no Start is sent; the answer in hand plays on.
//! - **no answer:** the stream could not be reached, failed, ended or was
//!   not given all the line ([`Answer::Lost`]), or another line began
//!   while this one waited: admitted then, as today.
//!
//! Nothing waits on a clock of its own: a result, the line's end, the
//! stream's own end, the lamp's name and the next line's beginning are the
//! only triggers. A line begun over the lamp's voice (cut-ins, stops) is
//! never held. Without the second voice's speech to text there is no veto,
//! and nothing here runs.
//!
//! Off the Lite, the lamp's own voice reaches the microphone, so its words
//! are never taken for a person's: as the awaited answer begins to sound,
//! the line held ends there, and what was heard before decides, whenever its
//! words come ([`LiteVeto::voice_begins`]). From that block on the lamp is
//! cut in on as over any answer, by a line that opens with the sound held.
use crate::activity::ObservedAudio;
use crate::admission::{Accepted, InputAdmission, Step};
use crate::stop_words::{Answer, Ears};

/// What becomes of the line held, at a block.
pub(super) enum Held {
    /// No word and no answer yet: kept.
    Kept,
    /// Admitted now, with every block kept; its End, if it came, to be
    /// handled as an admitted line's End is, right after.
    Admit(Accepted, Option<Box<ObservedAudio>>),
    /// The room's: never admitted. `ended` says whether its End was among
    /// the blocks kept, so nothing more of it is to drain.
    Dropped { ended: bool },
}

/// The line held: its number, what the admission accepted with every block
/// since, its End once it came, and its first block's capture time.
struct Line {
    number: u64,
    accepted: Accepted,
    end: Option<ObservedAudio>,
    opened_us: u64,
    /// It ended as the lamp's voice began.
    under_the_voice: bool,
}

/// The veto, with the second voice's speech to text only.
pub(super) struct LiteVeto {
    ears: Box<dyn Ears>,
    /// The language the stream kept ready hears.
    language: Option<crate::language::Language>,
    held: Option<Line>,
    /// On the ReSpeaker Lite: every line begun with the lamp quiet is held.
    lite: bool,
    /// Someone's answer is awaited, none of it heard ([`Self::awaits`]).
    awaited: bool,
}

impl LiteVeto {
    /// On the Lite.
    pub(super) fn new(mut ears: Box<dyn Ears>) -> Self {
        ears.ready();
        Self {
            ears,
            language: crate::language::now(),
            held: None,
            lite: true,
            awaited: false,
        }
    }

    /// Off the Lite: only a line begun while an answer is awaited is held.
    pub(super) fn while_awaited(ears: Box<dyn Ears>) -> Self {
        Self {
            ears,
            language: crate::language::now(),
            held: None,
            lite: false,
            awaited: false,
        }
    }

    /// Whether an answer is awaited now, none of it heard. Off the Lite its
    /// stream is open only then, or while a line is held.
    pub(super) fn awaits(&mut self, awaited: bool) {
        if self.lite || awaited == self.awaited || self.holding() {
            return;
        }
        self.awaited = awaited;
        if awaited {
            self.language = crate::language::now();
            self.ears.ready();
        } else {
            self.ears.rest();
        }
    }

    /// Whether a line begun now, the lamp's voice not heard, is held.
    /// `goes_on` when it goes on from a line that ended before a name, or
    /// follows the lamp's name said alone: that is a person's, and its
    /// answer waits for it.
    pub(super) fn holds(&self, goes_on: bool) -> bool {
        self.lite || (self.awaited && !goes_on)
    }

    /// The lamp's voice begins: off the Lite the microphone hears it, so the
    /// line held ends here and its words are asked for. Its sound, when it
    /// was still going on: a line begun from now on opens with it, so that
    /// nothing said as the voice began is lost.
    pub(super) fn voice_begins(&mut self) -> Option<Vec<ObservedAudio>> {
        if self.lite {
            return None;
        }
        let held = self.held.as_mut().filter(|held| !held.under_the_voice)?;
        held.under_the_voice = true;
        if held.end.is_some() || held.accepted.ended {
            return None;
        }
        let sound = held.accepted.audio.clone();
        held.end = held.accepted.audio.pop();
        self.ears.finalize();
        Some(sound)
    }

    /// The coordinator's cycle ends: the line held is no line of the next
    /// one, and no stream stays open for it.
    fn cycle_ends(&mut self) {
        self.held = None;
        self.awaited = false;
        self.ears.rest();
    }

    /// The veto for this lamp: only with the second voice's speech to text
    /// configured, as the stop words' stream is. Decided once, at the
    /// coordinator's first start.
    pub(super) fn for_this_lamp() -> Option<Self> {
        #[cfg(test)]
        if let Some(veto) = TEST_VETO.with(|veto| veto.borrow_mut().take()) {
            return Some(veto);
        }
        // A loop test's lamp has the ears it is given, or none.
        #[cfg(test)]
        return None;
        #[cfg(not(test))]
        Self::of_the_relay(crate::slide_wiring::respeaker_lite_here())
    }

    #[cfg(not(test))]
    fn of_the_relay(lite: bool) -> Option<Self> {
        let config = match crate::language::hearing_config_from_env() {
            Ok(Some(config)) => config,
            Ok(None) => {
                eprintln!(
                    "pai-voice: no speech to text without the second voice's configuration: a sound is a line before a word is heard in it (#12837)"
                );
                return None;
            }
            Err(error) => {
                eprintln!(
                    "pai-voice: speech to text cannot be configured ({error}): a sound is a line before a word is heard in it (#12837)"
                );
                return None;
            }
        };
        let config = crate::stop_words::with_key_terms(
            config,
            crate::stop_words::key_terms_from_environment(),
        );
        match crate::stop_words::RelayEars::for_lite_lines(config) {
            Ok(ears) => {
                eprintln!(
                    "pai-voice: a sound begun {} is a line once speech to text hears a word in it (#12837)",
                    if lite {
                        "with the lamp quiet (ReSpeaker Lite)"
                    } else {
                        "while an answer is awaited"
                    }
                );
                Some(if lite {
                    Self::new(Box::new(ears))
                } else {
                    Self::while_awaited(Box::new(ears))
                })
            }
            Err(error) => {
                eprintln!(
                    "pai-voice: held lines cannot be heard ({error}): a sound is a line before a word is heard in it (#12837)"
                );
                None
            }
        }
    }

    /// Whether the line held has ended, and only its words are waited for.
    fn ended(&self) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| held.end.is_some() || held.accepted.ended)
    }

    /// Whether a line is held.
    pub(super) fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// Hold the line `line` the admission just accepted: None, kept or let
    /// go as the room's, or the line back to be admitted now.
    pub(super) fn hold(&mut self, line: u64, accepted: Accepted) -> Option<Accepted> {
        self.another_line();
        // Another language chosen since: a stream that hears it.
        let language = crate::language::now();
        if language != self.language {
            self.language = language;
            self.ears.rest();
            self.ears.ready();
        }
        for frame in &accepted.audio {
            self.ears.hear(frame.captured_at_us, &frame.samples);
        }
        if accepted.ended {
            self.ears.finalize();
        }
        let opened_us = accepted
            .audio
            .first()
            .map_or_else(super::monotonic_us, |frame| frame.captured_at_us);
        self.held = Some(Line {
            number: line,
            accepted,
            end: None,
            opened_us,
            under_the_voice: false,
        });
        match self.decide(false, None) {
            Held::Admit(accepted, _) => Some(accepted),
            // Let go as the room's, it had ended: nothing of it to drain.
            Held::Kept | Held::Dropped { .. } => None,
        }
    }

    /// One more block of the line held, its End with `ended`: heard, and
    /// kept; an End is kept apart, for the End's own handling once the line
    /// is admitted, and its words are asked for.
    pub(super) fn heard(&mut self, frame: ObservedAudio, ended: bool) {
        let Some(held) = self.held.as_mut() else {
            return;
        };
        self.ears.hear(frame.captured_at_us, &frame.samples);
        if ended {
            held.end = Some(frame);
            self.ears.finalize();
        } else {
            held.accepted.audio.push(frame);
        }
    }

    /// Whether a sound begun now is judged beside the line held: under the
    /// lamp's voice it may be that voice alone. Only once it is a line does it
    /// take the held one's place ([`Self::another_line`]).
    fn judged_beside(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.under_the_voice)
    }

    /// Another sound is a line now. One held beside it is none of its own: the
    /// line opens with its sound.
    pub(super) fn another_line(&mut self) {
        if self.held.take().is_none() {
            return;
        }
        self.ears.forget();
        if self.lite || self.awaited {
            self.ears.ready();
        }
        eprintln!("pai-voice: the held line's sound opens the one begun after it (#12837)");
    }

    /// What becomes of the line held now; `late` when another line has
    /// begun while it waits for its words, and `named` when the lamp's name
    /// was last heard to begin.
    pub(super) fn decide(&mut self, late: bool, named: Option<u64>) -> Held {
        let Some(held) = self.held.as_ref() else {
            return Held::Kept;
        };
        let ended = held.accepted.ended || held.end.is_some();
        let called = named.is_some_and(|began| began >= held.opened_us);
        let worded = |words: &str| !words.trim().is_empty();
        let heard = std::iter::from_fn(|| self.ears.result()).any(|said| worded(&said.words));
        let (admit, why) = if heard {
            (true, "a word heard")
        } else if called {
            (true, "the lamp's name heard")
        } else {
            match self.ears.answer() {
                Some(Answer::Words(words)) if worded(&words) => (true, "a word heard"),
                Some(Answer::Words(_)) if ended => {
                    (false, "no word by its end, and speech to text said none")
                }
                Some(Answer::Lost) => (true, "speech to text gave no answer"),
                _ if late => (true, "another line began before speech to text answered"),
                _ => return Held::Kept,
            }
        };
        let ms = super::monotonic_us().saturating_sub(held.opened_us) / 1_000;
        let Line {
            number,
            accepted,
            end,
            ..
        } = self.held.take().expect("held");
        // The next line has a fresh stream.
        self.ears.forget();
        if self.lite || self.awaited {
            self.ears.ready();
        }
        let verdict = if admit {
            "admitted"
        } else {
            "the room's: not admitted, nothing cancelled"
        };
        eprintln!(
            "pai-voice: held line {number}: {why}, {ms} ms after it opened: {verdict} (#12837)"
        );
        if admit {
            Held::Admit(accepted, end.map(Box::new))
        } else {
            Held::Dropped { ended }
        }
    }
}

/// The admission's `step` at a block, as the veto leaves it: a block of
/// the line held is kept with it (no step); the held line admitted, or
/// released and not yet taken, is a candidate deciding now
/// (`lite_released`); the room's is drained as an accepted line not sent.
/// A new line's candidate while one is held lets the held one go to be
/// admitted; under the lamp's voice that candidate is judged first, as it may
/// be that voice. With no line held or released, `step` as it was. `voice` is
/// whether the lamp's voice can be heard, `named` when its name was last
/// heard to begin. As the voice begins, a sound still going on is ended here,
/// and the detector is given it back for the next line to open with.
pub(super) fn lite_step(
    step: Step,
    veto: Option<&mut LiteVeto>,
    released: &mut Option<Accepted>,
    end: &mut Option<ObservedAudio>,
    admission: &mut InputAdmission,
    detector: &mut crate::activity::TurnDetector,
    (voice, named): (bool, Option<u64>),
) -> std::io::Result<Step> {
    // Released, it is taken at the candidate's decision; a block before
    // then is its own, and its End waits for it.
    if let Some(accepted) = released.as_mut() {
        match step {
            Step::Audio(frame) => accepted.audio.push(frame),
            Step::End(frame) => *end = Some(frame),
            _ => {}
        }
        return Ok(Step::Candidate(accepted.candidate));
    }
    // Admitted, the line's End is handled as any admitted line's: the
    // admission has nothing newer at the block after an End.
    if let Some(frame) = end.take() {
        return Ok(Step::End(frame));
    }
    let Some(veto) = veto.filter(|veto| veto.holding()) else {
        return Ok(step);
    };
    // The admission only has a new candidate once the held line has ended.
    let next = match &step {
        Step::Candidate(candidate) => Some(*candidate),
        _ => None,
    };
    match step {
        Step::Audio(frame) if !veto.ended() => veto.heard(frame, false),
        Step::End(frame) if !veto.ended() => veto.heard(frame, true),
        _ => {}
    }
    if voice && let Some(sound) = veto.voice_begins() {
        admission.let_go(super::monotonic_us())?;
        detector.hold_back(&sound);
    }
    let under_the_voice = veto.judged_beside();
    if under_the_voice && let Some(next) = next {
        return Ok(Step::Candidate(next));
    }
    Ok(match veto.decide(next.is_some(), named) {
        Held::Kept => Step::None,
        Held::Admit(accepted, its_end) => {
            // Its sound is this line's, not the next one's too.
            if let Some(last) = its_end.as_ref().filter(|_| under_the_voice) {
                detector.taken_through(last.sequence);
            }
            let candidate = accepted.candidate;
            *released = Some(accepted);
            *end = its_end.map(|frame| *frame);
            Step::Candidate(candidate)
        }
        Held::Dropped { ended } => {
            if !ended {
                admission.discard_stream_until_end(super::monotonic_us())?;
            }
            Step::None
        }
    })
}

/// The veto a coordinator's cycle uses, put back for the next cycle when
/// it ends however it ends: its stream's thread is started once. Decided
/// once, on the first cycle.
pub(super) struct Kept(Option<LiteVeto>);

#[cfg(not(test))]
static KEPT: std::sync::Mutex<Option<Option<LiteVeto>>> = std::sync::Mutex::new(None);

impl Kept {
    pub(super) fn take() -> Self {
        // A test's coordinator has its own ears, or none, never the
        // process's.
        #[cfg(test)]
        let veto = LiteVeto::for_this_lamp();
        #[cfg(not(test))]
        let veto = KEPT
            .lock()
            .ok()
            .and_then(|mut kept| kept.get_or_insert_with(LiteVeto::for_this_lamp).take());
        Self(veto.map(|mut veto| {
            if veto.lite {
                veto.ears.ready();
            }
            veto
        }))
    }

    pub(super) fn as_mut(&mut self) -> Option<&mut LiteVeto> {
        self.0.as_mut()
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        #[cfg(not(test))]
        if let Some(mut veto) = self.0.take() {
            veto.cycle_ends();
            if let Ok(mut kept) = KEPT.lock() {
                *kept = Some(Some(veto));
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// A loop test's veto, in place of the Lite and its stream: taken by
    /// the next coordinator cycle to start.
    pub(super) static TEST_VETO: std::cell::RefCell<Option<LiteVeto>> =
        const { std::cell::RefCell::new(None) };
}

/// What a scripted line hears ([`Scripted`]).
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) enum Heard {
    /// A word, as an interim result, once this many of its blocks are
    /// heard.
    WordAfter(usize),
    /// These words, once its words are asked for.
    Said(&'static str),
    /// No answer, once its words are asked for.
    Lost,
    /// Nothing, ever.
    Never,
}

/// A stand-in for the veto's stream: each line, from its first block heard
/// after the last was forgotten, hears the next of `lines`; a word after
/// its first block once they run out. `begun` counts the lines.
#[cfg(test)]
pub(super) struct Scripted {
    lines: std::collections::VecDeque<Heard>,
    line: Option<Heard>,
    blocks: usize,
    asked: bool,
    fresh: bool,
    pub(super) begun: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// How often it was let go with no stream kept.
    rested: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[cfg(test)]
impl Scripted {
    pub(super) fn hearing(lines: impl IntoIterator<Item = Heard>) -> Self {
        Self {
            lines: lines.into_iter().collect(),
            line: None,
            blocks: 0,
            asked: false,
            fresh: true,
            begun: Default::default(),
            rested: Default::default(),
        }
    }
}

#[cfg(test)]
impl Ears for Scripted {
    fn ready(&mut self) {}
    fn hear(&mut self, _: u64, _: &[i16]) {
        if self.fresh {
            self.fresh = false;
            self.line = Some(self.lines.pop_front().unwrap_or(Heard::WordAfter(1)));
            self.blocks = 0;
            self.asked = false;
            self.begun.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        self.blocks += 1;
    }
    fn finalize(&mut self) {
        self.asked = true;
    }
    fn words(&mut self) -> Option<String> {
        None
    }
    fn result(&mut self) -> Option<crate::stop_words::Said> {
        let Some(Heard::WordAfter(after)) = self.line else {
            return None;
        };
        (self.blocks >= after).then(|| {
            self.line = None;
            crate::stop_words::Said {
                words: "lamp".into(),
                decides: false,
            }
        })
    }
    fn answer(&mut self) -> Option<Answer> {
        let answer = match self.line? {
            Heard::Said(words) if self.asked => Answer::Words(words.into()),
            Heard::Lost if self.asked => Answer::Lost,
            _ => return None,
        };
        self.line = None;
        Some(answer)
    }
    fn forget(&mut self) {
        self.fresh = true;
    }
    fn rest(&mut self) {
        self.fresh = true;
        self.rested
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::ObservedAudio;
    use crate::admission::{AcceptanceBasis, Candidate, CandidateId, CaptureLineage};

    const BLOCK: usize = pai_audio::CAPTURE_SAMPLES;

    fn frame(sequence: u64) -> ObservedAudio {
        ObservedAudio {
            sequence,
            captured_at_us: sequence * 10_000,
            samples: [sequence as i16; BLOCK],
        }
    }

    fn candidate(id: u64) -> Candidate {
        Candidate {
            id: CandidateId::for_test(id),
            capture: CaptureLineage {
                worker: pai_turn_owner::BootId::new([7; 16]).unwrap(),
                epoch: 1,
                dsp_epoch: 1,
                privacy_generation: 1,
            },
            displaced_owner: None,
            trigger_sequence: 30,
            trigger_read_at_us: 300_000,
            first_read_at_us: 10_000,
            decision_deadline_us: 500_000,
        }
    }

    /// A line accepted with its pre-roll, blocks 1 to 30.
    fn accepted() -> Accepted {
        Accepted {
            candidate: candidate(1),
            basis: AcceptanceBasis::DirectedSessionVadOnly,
            audio: (1..=30).map(frame).collect(),
            ended: false,
        }
    }

    /// A veto hearing one line as `heard`, holding it.
    fn holding(heard: Heard) -> LiteVeto {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([heard])));
        assert!(veto.hold(30, accepted()).is_none());
        assert!(veto.holding());
        veto
    }

    /// What the veto leaves of each step, in order, and what it released
    /// with its End.
    struct Steps {
        steps: Vec<Step>,
        released: Option<Accepted>,
        end: Option<ObservedAudio>,
    }

    fn told(veto: &mut LiteVeto, steps: impl IntoIterator<Item = Step>) -> Steps {
        let (mut released, mut end) = (None, None);
        let mut admission = InputAdmission::default();
        let mut detector = crate::activity::TurnDetector::default();
        let steps = steps
            .into_iter()
            .map(|step| {
                lite_step(
                    step,
                    Some(veto),
                    &mut released,
                    &mut end,
                    &mut admission,
                    &mut detector,
                    (false, None),
                )
                .unwrap()
            })
            .collect();
        Steps {
            steps,
            released,
            end,
        }
    }

    /// The line's blocks after its pre-roll, through `last`, its End last.
    fn to_its_end(last: u64) -> Vec<Step> {
        (31..=last)
            .map(|sequence| {
                if sequence == last {
                    Step::End(frame(sequence))
                } else {
                    Step::Audio(frame(sequence))
                }
            })
            .collect()
    }

    fn sequences(accepted: &Accepted) -> Vec<u64> {
        accepted.audio.iter().map(|frame| frame.sequence).collect()
    }

    #[test]
    fn a_lines_first_word_admits_it_at_once_with_every_block_in_order() {
        let mut veto = holding(Heard::WordAfter(40));
        let told = told(
            &mut veto,
            (31..=41).map(|sequence| Step::Audio(frame(sequence))),
        );
        // Kept through its 39th block, admitted at its 40th; the block
        // before the release is taken is its own too.
        assert!(
            told.steps[..9]
                .iter()
                .all(|step| matches!(step, Step::None))
        );
        assert!(told.steps[9..].iter().all(
            |step| matches!(step, Step::Candidate(candidate) if candidate.trigger_sequence == 30)
        ));
        assert!(!veto.holding());
        let admitted = told.released.unwrap();
        assert_eq!(sequences(&admitted), (1..=41).collect::<Vec<_>>());
        assert!(!admitted.ended && told.end.is_none());
    }

    #[test]
    fn a_line_with_no_word_by_its_end_and_none_in_its_words_is_never_admitted() {
        let mut veto = holding(Heard::Said(" "));
        let told = told(&mut veto, to_its_end(60));
        assert!(told.steps.iter().all(|step| matches!(step, Step::None)));
        assert!(!veto.holding());
        assert!(told.released.is_none() && told.end.is_none());
    }

    #[test]
    fn a_line_whose_words_come_at_its_end_is_admitted_whole_with_its_end() {
        let mut veto = holding(Heard::Said("what time is it"));
        let mut steps = to_its_end(60);
        steps.extend([Step::None, Step::None]);
        let told = told(&mut veto, steps);
        assert!(
            told.steps[..29]
                .iter()
                .all(|step| matches!(step, Step::None))
        );
        assert!(matches!(told.steps[29], Step::Candidate(_)));
        // The release is taken by the coordinator before the next block in
        // a run; here it is left, so the step stays the candidate.
        assert!(matches!(told.steps[30], Step::Candidate(_)));
        let admitted = told.released.unwrap();
        assert_eq!(sequences(&admitted), (1..60).collect::<Vec<_>>());
        assert!(matches!(told.end, Some(frame) if frame.sequence == 60));
    }

    #[test]
    fn a_line_with_no_answer_from_speech_to_text_is_admitted() {
        let mut veto = holding(Heard::Lost);
        let told = told(&mut veto, to_its_end(60));
        assert!(matches!(told.steps.last(), Some(Step::Candidate(_))));
        assert!(!veto.holding());
        assert_eq!(
            sequences(&told.released.unwrap()),
            (1..60).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_line_still_waiting_for_its_words_when_another_begins_is_admitted() {
        let mut veto = holding(Heard::Never);
        let mut steps = to_its_end(60);
        steps.push(Step::None);
        steps.push(Step::Candidate(candidate(2)));
        let told = told(&mut veto, steps);
        assert!(
            told.steps[..31]
                .iter()
                .all(|step| matches!(step, Step::None))
        );
        assert!(
            matches!(told.steps[31], Step::Candidate(candidate) if candidate.id == CandidateId::for_test(1))
        );
        assert!(!veto.holding());
        assert!(matches!(told.end, Some(frame) if frame.sequence == 60));
    }

    /// Off the Lite the line held ends as the lamp's voice begins, and its
    /// words from before decide: a person's admit it, to cut the answer.
    #[test]
    fn what_was_heard_before_the_lamps_voice_decides() {
        for (words, admitted) in [("", false), ("stop", true)] {
            let ears = Scripted::hearing([Heard::Said(words)]);
            let mut veto = LiteVeto::while_awaited(Box::new(ears));
            assert!(!veto.holds(false));
            veto.awaits(true);
            assert!(veto.holds(false) && !veto.holds(true));
            assert!(veto.hold(30, accepted()).is_none());
            veto.heard(frame(31), false);
            assert!(matches!(veto.decide(false, None), Held::Kept));
            // All of it, for the next line to open with.
            let sound = veto.voice_begins().unwrap();
            assert_eq!(sound.len(), 31);
            assert!(veto.voice_begins().is_none() && veto.ended());
            match veto.decide(false, None) {
                Held::Admit(line, Some(end)) => {
                    assert!(admitted);
                    assert_eq!(sequences(&line), (1..31).collect::<Vec<_>>());
                    assert_eq!(end.sequence, 31);
                }
                Held::Dropped { ended: true } => assert!(!admitted),
                _ => panic!("neither"),
            }
        }
    }

    /// Another sound begins over the voice before the held words have come: it
    /// is judged first, and the held line goes only when that one is a line.
    /// Found to be the lamp's own voice, it leaves the held words to decide.
    #[test]
    fn a_sound_over_the_lamps_voice_takes_the_held_lines_place_only_as_a_line() {
        for is_a_line in [false, true] {
            let ears = Scripted::hearing([Heard::Said("stop")]);
            let mut veto = LiteVeto::while_awaited(Box::new(ears));
            veto.awaits(true);
            assert!(veto.hold(30, accepted()).is_none());
            veto.heard(frame(31), true);
            let (mut released, mut end) = (None, None);
            let mut step = |veto: &mut LiteVeto, step| {
                lite_step(
                    step,
                    Some(veto),
                    &mut released,
                    &mut end,
                    &mut InputAdmission::default(),
                    &mut crate::activity::TurnDetector::default(),
                    (true, None),
                )
                .unwrap()
            };
            let judged = step(&mut veto, Step::Candidate(candidate(2)));
            assert!(matches!(judged, Step::Candidate(next) if next.id == CandidateId::for_test(2)));
            assert!(veto.holding());
            if is_a_line {
                veto.another_line();
                assert!(!veto.holding());
                assert!(matches!(step(&mut veto, Step::None), Step::None));
            } else {
                let cut = step(&mut veto, Step::None);
                assert!(
                    matches!(cut, Step::Candidate(held) if held.id == CandidateId::for_test(1))
                );
            }
        }
    }

    /// A cycle that ends with a line held leaves nothing of it, and no stream.
    #[test]
    fn a_cycles_end_lets_the_held_line_and_its_stream_go() {
        let ears = Scripted::hearing([Heard::Never]);
        let rested = ears.rested.clone();
        let mut veto = LiteVeto::while_awaited(Box::new(ears));
        veto.awaits(true);
        assert!(veto.hold(30, accepted()).is_none());
        veto.cycle_ends();
        assert!(!veto.holding() && !veto.holds(false));
        assert_eq!(rested.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// The lamp's name heard in it is a word, whatever speech to text has.
    #[test]
    fn the_lamps_name_admits_a_held_line() {
        let mut veto = holding(Heard::Never);
        assert!(matches!(veto.decide(false, Some(9_999)), Held::Kept));
        assert!(matches!(
            veto.decide(false, Some(10_000)),
            Held::Admit(_, None)
        ));
    }

    #[test]
    fn the_next_line_hears_afresh() {
        let mut veto = LiteVeto::new(Box::new(Scripted::hearing([
            Heard::Said(""),
            Heard::WordAfter(1),
        ])));
        assert!(veto.hold(30, accepted()).is_none());
        told(&mut veto, to_its_end(60));
        assert!(!veto.holding());
        assert!(veto.hold(90, accepted()).is_some());
    }
}
