//! The opt-in said back, once each way (phase 0's seventh line, #6543, with
//! the lead's addition on it): [`ON_LINE`] when the opt-in turns on, and
//! [`OFF_LINE`] when it turns off. It asks `pai-act`, as every part does
//! that has something to say ([`ActSays`], contract 0.325).
//!
//! - A spoken change gets one answer, from the talker. The gate waits for the reply
//!   to the same line as the successful setting. Neither the setting alone nor some
//!   other speech counts. When the voice no longer owes the answer, the
//!   ordinary disclosure is still owed unless that reply played.
//! - The app's on line is said when the opt-in goes from off to on: a kept yes
//!   this part takes ([`crate::opt_in::OptIn::on`]) that was not said back.
//! - The off line is said when it goes from on to off: the last thing said
//!   back was the on line, and the opt-in is now off. That includes a
//!   forget (`memory/forgot` turns the opt-in off), so the person hears the
//!   lamp stopped looking. A lamp whose on line was never said says no off
//!   line.
//! - **The default (#7767).** With `PAI_NOTICING_BY_DEFAULT` on, the
//!   default's yes ([`Kept::by_default`], no file, nobody's yes) is owed no
//!   line and needs none: the gate, posture and the more doings take it as
//!   said (the first builder's 18 Nov 18:38: no told line, no gating of the
//!   first burst on one). Nor is the off line owed for a no the voice kept
//!   (a spoken stop, `"by":"voice"`): the voice's own answer said it, once
//!   (19 Nov 13:55, "say so in one line"). The app's off still hears it.
//! - Once the voice has begun a line it counts as
//!   said, and what it was (on, for which yes, or off) is kept in
//!   `pai-seen`'s own state folder ([`Store::set_said`]), never beside the
//!   yes in the consent folder, so a restart says neither again. A person
//!   talking over it doesn't bring it back. A record left over after the yes
//!   was removed means nothing: the gate reads the yes.
//! - Not begun (nobody to ask, refused, expired, dropped before it
//!   began): asked again after [`RETRY_US`], while it is still the line
//!   owed.
//! - An ask still out when the line owed changes (a forget before the on
//!   line began, or another yes) is withdrawn. Once its answer
//!   comes the line now owed is asked for. Withdrawn before it began, the on
//!   line was never said, so no off line is owed after it.
//! - The gate opens no earlier than the on line for the kept yes has begun
//!   ([`SaidBack::said_on`]), so the ring's camera mark never comes before
//!   the lamp said it would look. With nobody to say it, it never opens.
//! - **Posture's line.** With `PAI_SEEN_POSTURE` on
//!   ([`SaidBack::with_posture`]), the on line owed is [`POSTURE_ON_LINE`],
//!   which names posture too, and the record keeps that it did. A yes whose
//!   plain [`ON_LINE`] was said before posture was switched on is owed the
//!   posture line once. Posture sends no frame until it has begun for the
//!   kept yes ([`SaidBack::said_posture`]); activity needs either line. A
//!   forget then a new yes owes it again, as any new yes does.
//! - **Tiredness, desk work and celebrating.** With `PAI_SEEN_MORE_DOINGS`
//!   on ([`SaidBack::with_more`]), the on line owed is [`MORE_ON_LINE`]
//!   ([`POSTURE_MORE_ON_LINE`] with posture on too), which names all the
//!   lamp then reads: drinks, meals and breaks, yawns and stretches, desk
//!   work and at what, and celebrating (the first builder's condition on
//!   #6543). The record keeps that it did, and a yes whose line did not
//!   name them is owed it once, as posture's. `humans/doing_more` is
//!   neither timed nor said until it has begun for the kept yes, and not
//!   while the opt-in is off ([`SaidBack::said_more`]).
use crate::opt_in::{Said, Store};
use pai_ipc::speak::{self, Line, Look, Says};
use pai_msgs::consent::Kept;
use pai_msgs::{ActProgress, ActSort, ActStatus, LineBy, LineSource, SaidLine, VoiceNow};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Said word for word when the opt-in turns on (the first builder's
/// wording on #6543).
pub const ON_LINE: &str = "I'll look now and then to see if you're eating, drinking or slouching. I keep none of the pictures.";
/// Said instead of [`ON_LINE`] when posture is switched on
/// (`PAI_SEEN_POSTURE`): the same line with posture named. Awaiting the
/// PM's wording (docs/seen.md); this constant is the one place to change it.
pub const POSTURE_ON_LINE: &str = "I'll look now and then to see if you're eating, drinking or slouching, and now and then how you're sitting, so I can remind you to sit back. I keep none of the pictures.";
/// Said instead of [`ON_LINE`] with `PAI_SEEN_MORE_DOINGS` on: every
/// reading the lamp then makes named. Awaiting the PM's wording, as
/// [`POSTURE_ON_LINE`]'s; this constant is the one place to change it.
pub const MORE_ON_LINE: &str = "I'll look now and then to see if you're eating, drinking, taking a break or slouching, if you yawn or stretch, what you're working on at the desk, and if you're celebrating. I keep none of the pictures.";
/// Said with both switched on, in the PM's words (26 Dec, 8082546925 on #12964), with the stretch
/// beside them: it names every reading the lamp then makes.
pub const POSTURE_MORE_ON_LINE: &str = "I'll glance over now and then, to see if you eat, drink, take a break, yawn, stretch or celebrate, how you sit, and what you're working on. I don't keep the pictures.";
/// Said word for word when the opt-in turns off, a forget's included.
pub const OFF_LINE: &str = "Okay, I've stopped looking at the desk.";
/// Not begun within this, it is `expired`.
const WAITS: Duration = Duration::from_secs(120);
/// How long after that its end may still come.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);
/// A line not begun is asked again this long after.
pub const RETRY_US: u64 = 120_000_000;

/// The line that says `said`.
pub fn line(said: Said) -> &'static str {
    match said {
        Said::On {
            posture: false,
            more: false,
            ..
        } => ON_LINE,
        Said::On {
            posture: true,
            more: false,
            ..
        } => POSTURE_ON_LINE,
        Said::On {
            posture: false,
            more: true,
            ..
        } => MORE_ON_LINE,
        Said::On {
            posture: true,
            more: true,
            ..
        } => POSTURE_MORE_ON_LINE,
        Said::Off => OFF_LINE,
    }
}

/// What became of an ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// The voice began the line.
    Begun,
    /// It never began: why.
    NotBegun(String),
}

/// The voice, as this part asks it to say a line.
pub trait Mouth {
    /// Ask for `line`, not waiting for it.
    fn ask(&mut self, line: &str);
    /// What became of the last ask, once known.
    fn heard(&mut self) -> Option<Heard>;
    /// Withdraw the last ask, not waiting: its answer still comes through
    /// [`Mouth::heard`].
    fn cancel(&mut self);
}

/// What one step did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Idle,
    /// A line was asked for: on or off.
    Asked(Said),
    /// An ask is out.
    Waiting,
    /// An ask out is no longer the line owed: its cancel was sent, and its
    /// answer is awaited.
    Withdrawn(Said),
    /// The voice began it; `Err` when keeping that failed (it is still not
    /// said again in this run).
    Said(Said, Result<(), String>),
    /// It never began: asked again after [`RETRY_US`].
    NotSaid(Said, String),
}

/// The said-back's state across steps.
#[derive(Clone, Debug, Default)]
pub struct SaidBack {
    /// The voice reports this from the verdict until it answers or gives up.
    answering: Option<VoiceNow>,
    /// The heard line that changed the desk setting, awaiting its spoken reply.
    answer_to: Option<String>,
    /// The matching reply played. Count it only against a confirmed spoken yes.
    answered: bool,
    /// What an ask out is saying.
    asking: Option<Said>,
    /// What was said back in this run, kept or not.
    said_here: Option<Said>,
    /// A line not begun, and when it may be asked again.
    retry: Option<(Said, u64)>,
    /// The ask out was withdrawn.
    withdrawn: bool,
    /// Posture is switched on: the on line owed names it.
    posture: bool,
    /// `PAI_SEEN_MORE_DOINGS` is on: the on line owed names tiredness,
    /// desk work and celebrating.
    more: bool,
}

impl SaidBack {
    /// With posture switched on or not: on, the on line owed is
    /// [`POSTURE_ON_LINE`].
    pub fn with_posture(posture: bool) -> Self {
        Self {
            posture,
            ..Self::default()
        }
    }

    /// The same, with `PAI_SEEN_MORE_DOINGS` on or not: on, the on line
    /// owed is [`MORE_ON_LINE`] (or [`POSTURE_MORE_ON_LINE`]).
    pub fn with_more(self, more: bool) -> Self {
        Self { more, ..self }
    }

    pub fn answering(&mut self, now: VoiceNow) {
        self.answering = Some(now);
    }

    /// A successful setting carries the person's hearing/line id as its cause.
    pub fn setting(&mut self, act: ActProgress) {
        if act.kind == ActSort::Setting && act.what == "set_setting.watching_desk" {
            self.answer_to = act.cause.filter(|_| act.status == ActStatus::Done);
            self.answered = false;
        }
    }

    /// voice/line names the line answered, even when somebody cut the answer short.
    /// A reply that never played has no such event. No words need to be inspected or kept.
    pub fn reply(&mut self, line: &SaidLine) {
        if line.by == LineBy::Lamp
            && line.source == LineSource::Reply
            && self.answer_to.is_some()
            && line.answers == self.answer_to
        {
            self.answer_to = None;
            self.answered = true;
        }
    }

    /// One step at `now_us`: `opted_in` as the gate takes it, `kept` as the
    /// store read it.
    pub fn step(
        &mut self,
        opted_in: bool,
        kept: &Kept,
        store: &impl Store,
        mouth: &mut impl Mouth,
        now_us: u64,
    ) -> Step {
        // The setting can reach the gate before act reports its end. The
        // voice already knows which caller it owes (contract 0.386). Loss
        // of that obligation, even on restart, leaves the disclosure owed.
        let answering = self
            .answering
            .as_ref()
            .filter(|voice| {
                now_us.saturating_sub(voice.at_us) <= VoiceNow::GOOD_FOR.as_micros() as u64
            })
            .and_then(|voice| voice.answers.as_ref());
        let pending =
            answering.is_some_and(|line| self.answer_to.as_ref().is_none_or(|id| id == line));
        if !pending {
            self.answer_to = None;
        }
        let owed = self
            .owed(opted_in, kept, store)
            .filter(|_| !(pending && opted_in && voice_yes(kept)));
        if let Some(asked) = self.asking {
            return match mouth.heard() {
                None if !self.withdrawn && owed != Some(asked) => {
                    mouth.cancel();
                    self.withdrawn = true;
                    Step::Withdrawn(asked)
                }
                None => Step::Waiting,
                // Begun before the cancel reached it: it was said, if cut.
                Some(Heard::Begun) => {
                    self.asking = None;
                    self.withdrawn = false;
                    self.retry = None;
                    self.begun(asked, store)
                }
                Some(Heard::NotBegun(why)) => {
                    self.asking = None;
                    // Withdrawn, the line now owed is asked at once.
                    self.retry = (!std::mem::take(&mut self.withdrawn))
                        .then(|| (asked, now_us.saturating_add(RETRY_US)));
                    Step::NotSaid(asked, why)
                }
            };
        }
        if std::mem::take(&mut self.answered) && opted_in && voice_yes(kept) {
            let said = Said::on_for(kept, self.posture, self.more);
            if self.last(store) != Some(said) {
                return self.begun(said, store);
            }
        }
        let Some(owed) = owed else {
            return Step::Idle;
        };
        if self
            .retry
            .is_some_and(|(line, at)| line == owed && now_us < at)
        {
            return Step::Idle;
        }
        mouth.ask(line(owed));
        self.asking = Some(owed);
        Step::Asked(owed)
    }

    fn begun(&mut self, said: Said, store: &impl Store) -> Step {
        self.said_here = Some(said);
        Step::Said(
            said,
            store.set_said(said).map_err(|error| error.to_string()),
        )
    }

    /// The last line said back: in this run, else as kept.
    fn last(&self, store: &impl Store) -> Option<Said> {
        self.said_here.or_else(|| store.said())
    }

    /// The line owed now, if any: on for a kept yes not said back (with
    /// posture on, not said back naming posture, and the same for
    /// tiredness, desk work and celebrating), off only after an on line was
    /// said.
    fn owed(&self, opted_in: bool, kept: &Kept, store: &impl Store) -> Option<Said> {
        let last = self.last(store);
        if opted_in && kept.by_default {
            // The default's on, a yes nobody gave, is said by nobody: no
            // told line under `PAI_NOTICING_BY_DEFAULT` (#7767, the first
            // builder's 18 Nov 18:38).
            return None;
        }
        if !opted_in && said_by_the_voice(kept) {
            // A spoken stop's no: the voice's own answer said it (#7767,
            // "say so in one line", the first builder's 19 Nov 13:55).
            return None;
        }
        if opted_in {
            let said = last.is_some_and(|last| {
                last.is_on_for(kept)
                    && (!self.posture || last.names_posture_for(kept))
                    && (!self.more || last.names_more_for(kept))
            });
            (!said).then(|| Said::on_for(kept, self.posture, self.more))
        } else {
            matches!(last, Some(Said::On { .. })).then_some(Said::Off)
        }
    }

    /// Whether the on line for `kept` has begun (in this run, or kept from
    /// an earlier one): the gate asks for no frame before it.
    /// The default's yes ([`Kept::by_default`]) needs no line (#7767).
    pub fn said_on(&self, kept: &Kept, store: &impl Store) -> bool {
        default_yes(kept) || self.last(store).is_some_and(|last| last.is_on_for(kept))
    }

    /// Whether an on line naming posture has begun for `kept`: posture
    /// sends no frame before it.
    pub fn said_posture(&self, kept: &Kept, store: &impl Store) -> bool {
        default_yes(kept)
            || self
                .last(store)
                .is_some_and(|last| last.names_posture_for(kept))
    }

    /// Whether `humans/doing_more` may be timed and said: the opt-in is on
    /// (`opted_in`, as the gate takes it) and a line naming tiredness, desk
    /// work and celebrating has begun for `kept`. Off, none of it is.
    pub fn said_more(&self, opted_in: bool, kept: &Kept, store: &impl Store) -> bool {
        opted_in
            && (default_yes(kept)
                || self
                    .last(store)
                    .is_some_and(|last| last.names_more_for(kept)))
    }
}

/// The default's yes (#7767): no file, read as on, nobody's yes.
fn default_yes(kept: &Kept) -> bool {
    kept.yes && kept.by_default
}

fn voice_yes(kept: &Kept) -> bool {
    kept.yes && kept.by.as_deref() == Some(pai_msgs::consent::BY_VOICE)
}

/// A no kept by the voice (a spoken stop), whose answer already said it.
fn said_by_the_voice(kept: &Kept) -> bool {
    kept.no && kept.by.as_deref() == Some(pai_msgs::consent::BY_VOICE)
}

/// `pai-act`, the one door to the lamp's voice, asked for each line on a thread of its own, so that the gate and the
/// frames never wait for it.
pub struct ActSays {
    bus: pai_bus::Bus,
    answer: Option<Receiver<Heard>>,
    /// The last ask's withdrawal, read by its thread.
    withdrawn: Option<Arc<AtomicBool>>,
}

/// How this part names itself, on the bus and as whose line it is.
const PART: &str = "seen";

impl ActSays {
    pub fn new(bus: pai_bus::Bus) -> Self {
        Self {
            bus,
            answer: None,
            withdrawn: None,
        }
    }
}

/// One line asked, and what became of it: once it begins, how it ends isn't waited for.
fn asked(bus: &pai_bus::Bus, words: &str, withdrawn: &AtomicBool) -> Heard {
    let line = Line {
        part: PART,
        says: Says::Words(words),
        waits: WAITS,
        first: false,
        voice: None,
        only_if_here: false,
    };
    let until = Instant::now() + WAITS + ANSWERS_WITHIN;
    let look = |begun: bool| match (begun, withdrawn.load(Ordering::Acquire)) {
        (true, _) => Look::Enough,
        (false, true) => Look::Back,
        (false, false) => Look::Goes,
    };
    match speak::follow(bus, PART, &line, until, look) {
        Ok(ended) if ended.begun => Heard::Begun,
        Ok(ended) => Heard::NotBegun(ended.to_string()),
        Err(error) => Heard::NotBegun(format!("pai-act: {error}")),
    }
}

impl Mouth for ActSays {
    fn ask(&mut self, line: &str) {
        let (tell, answer) = mpsc::channel();
        let (bus, line) = (self.bus.clone(), line.to_owned());
        let withdrawn = Arc::new(AtomicBool::new(false));
        let its = Arc::clone(&withdrawn);
        std::thread::spawn(move || {
            let _ = tell.send(asked(&bus, &line, &its));
        });
        self.answer = Some(answer);
        self.withdrawn = Some(withdrawn);
    }

    fn cancel(&mut self) {
        if let Some(withdrawn) = self.withdrawn.as_ref() {
            withdrawn.store(true, Ordering::Release);
        }
    }

    fn heard(&mut self) -> Option<Heard> {
        let heard = match self.answer.as_ref()?.try_recv() {
            Ok(heard) => heard,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Heard::NotBegun("the ask was lost".into()),
        };
        self.answer = None;
        self.withdrawn = None;
        Some(heard)
    }
}

#[cfg(test)]
mod act_says_tests {
    use super::*;
    use pai_ipc::speak::fake_act;

    /// The mouth's answer to `line`, taken back at once if `back`.
    fn heard(mouth: &mut ActSays, line: &str, back: bool) -> Heard {
        mouth.ask(line);
        if back {
            mouth.cancel();
        }
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(heard) = mouth.heard() {
                return heard;
            }
            assert!(Instant::now() < until, "no answer");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The promise goes to `pai-act` word for word. Said, it was begun; refused, too late or taken back it wasn't, and
    /// with nobody there the mouth doesn't hang.
    #[test]
    fn the_promise_is_asked_of_pai_act() {
        let root = std::path::PathBuf::from(format!("/tmp/seensay-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut mouth = ActSays::new(bus.clone());
        assert!(matches!(
            heard(&mut mouth, ON_LINE, false),
            Heard::NotBegun(_)
        ));
        let mut ends = ["spoken", "refused:shut", "late", "held"].into_iter();
        let asks = fake_act(&bus, "pai-seen.service", move |_| ends.next().unwrap());
        assert_eq!(heard(&mut mouth, OFF_LINE, false), Heard::Begun);
        let ask = asks.recv().unwrap();
        assert_eq!(ask.source(), Some("part:seen"));
        assert_eq!(ask.piece.unwrap().text, OFF_LINE);
        let not = |why: &str| Heard::NotBegun(why.into());
        assert_eq!(heard(&mut mouth, ON_LINE, false), not("refused (shut)"));
        assert_eq!(heard(&mut mouth, ON_LINE, false), not("expired"));
        assert_eq!(heard(&mut mouth, ON_LINE, true), not("dropped (withdrawn)"));
        let _ = std::fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io;

    /// The said-back record, in memory.
    #[derive(Default)]
    struct Memory {
        said: RefCell<Option<Said>>,
        keeps_nothing: bool,
    }

    impl Store for Memory {
        fn said(&self) -> Option<Said> {
            *self.said.borrow()
        }
        fn set_said(&self, said: Said) -> io::Result<()> {
            if self.keeps_nothing {
                return Err(io::Error::other("read-only"));
            }
            *self.said.borrow_mut() = Some(said);
            Ok(())
        }
    }

    /// The voice, as told.
    #[derive(Default)]
    struct Voice {
        asked: Vec<String>,
        next: Option<Heard>,
        cancels: usize,
    }

    impl Mouth for Voice {
        fn ask(&mut self, line: &str) {
            self.asked.push(line.to_owned());
        }
        fn heard(&mut self) -> Option<Heard> {
            self.next.take()
        }
        fn cancel(&mut self) {
            self.cancels += 1;
        }
    }

    fn yes(at: u64) -> Kept {
        Kept {
            yes: true,
            by: Some("app".into()),
            at_unix_s: Some(at),
            ..Kept::default()
        }
    }

    fn on(at: u64) -> Said {
        Said::On {
            for_at_unix_s: Some(at),
            posture: false,
            more: false,
        }
    }

    fn on_posture(at: u64) -> Said {
        Said::On {
            for_at_unix_s: Some(at),
            posture: true,
            more: false,
        }
    }

    fn on_more(at: u64, posture: bool) -> Said {
        Said::On {
            for_at_unix_s: Some(at),
            posture,
            more: true,
        }
    }

    #[test]
    fn more_doings_on_says_a_line_naming_every_reading() {
        // Off: the lines as before.
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default().with_more(false);
        say(&mut back, true, &yes(7), &store, &mut voice, 0, on(7));
        assert_eq!(voice.asked, [ON_LINE]);
        assert!(!back.said_more(true, &yes(7), &store));
        // On: the line names drinks, meals and breaks, yawns and stretches,
        // desk work and celebrating, with posture's or without.
        for (posture, line_said) in [(false, MORE_ON_LINE), (true, POSTURE_MORE_ON_LINE)] {
            let store = Memory::default();
            let mut voice = Voice::default();
            let mut back = SaidBack::with_posture(posture).with_more(true);
            assert!(!back.said_more(true, &yes(7), &store), "nothing before it");
            say(
                &mut back,
                true,
                &yes(7),
                &store,
                &mut voice,
                0,
                on_more(7, posture),
            );
            assert_eq!(voice.asked, [line_said]);
            assert!(back.said_on(&yes(7), &store));
            assert_eq!(back.said_posture(&yes(7), &store), posture);
            assert!(back.said_more(true, &yes(7), &store));
            assert_eq!(*store.said.borrow(), Some(on_more(7, posture)), "kept");
            for word in [
                "eat",
                "drink",
                "break",
                "yawn",
                "stretch",
                "working",
                "celebrat",
                "the pictures",
            ] {
                assert!(line_said.contains(word), "{word}: {line_said}");
            }
            assert!(line_said.len() <= 900);
        }
    }

    #[test]
    fn more_doings_on_after_the_plain_line_owes_the_more_line_once() {
        let store = Memory::default();
        let mut voice = Voice::default();
        say(
            &mut SaidBack::default(),
            true,
            &yes(7),
            &store,
            &mut voice,
            0,
            on(7),
        );
        // Switched on (a restart with PAI_SEEN_MORE_DOINGS=on).
        let mut back = SaidBack::default().with_more(true);
        assert!(back.said_on(&yes(7), &store), "activity's gate stays open");
        assert!(!back.said_more(true, &yes(7), &store), "nothing said yet");
        say(
            &mut back,
            true,
            &yes(7),
            &store,
            &mut voice,
            10,
            on_more(7, false),
        );
        assert_eq!(voice.asked, [ON_LINE, MORE_ON_LINE]);
        assert!(back.said_more(true, &yes(7), &store));
        // Once: not again, after a restart either.
        assert_eq!(
            SaidBack::default()
                .with_more(true)
                .step(true, &yes(7), &store, &mut voice, 20),
            Step::Idle
        );
        // Posture switched on later owes the line naming both.
        let mut both = SaidBack::with_posture(true).with_more(true);
        say(
            &mut both,
            true,
            &yes(7),
            &store,
            &mut voice,
            30,
            on_more(7, true),
        );
        assert_eq!(voice.asked, [ON_LINE, MORE_ON_LINE, POSTURE_MORE_ON_LINE]);
    }

    #[test]
    fn the_opt_in_off_stops_more_doings() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default().with_more(true);
        say(
            &mut back,
            true,
            &yes(7),
            &store,
            &mut voice,
            0,
            on_more(7, false),
        );
        assert!(back.said_more(true, &yes(7), &store));
        // Off, with the yes still kept (a forget before the voice removes
        // it): nothing at once, before the off line is said.
        assert!(!back.said_more(false, &yes(7), &store));
        say(&mut back, false, &yes(7), &store, &mut voice, 10, Said::Off);
        assert!(!back.said_more(true, &yes(7), &store), "the off line said");
        // A new yes: nothing until its own line naming them began.
        assert!(!back.said_more(true, &yes(30), &store));
        say(
            &mut back,
            true,
            &yes(30),
            &store,
            &mut voice,
            20,
            on_more(30, false),
        );
        assert!(back.said_more(true, &yes(30), &store));
        assert_eq!(voice.asked, [MORE_ON_LINE, OFF_LINE, MORE_ON_LINE]);
    }

    #[test]
    fn posture_on_with_only_the_plain_line_said_owes_the_posture_line_once() {
        let store = Memory::default();
        let mut voice = Voice::default();
        // The plain line said while posture was off.
        say(
            &mut SaidBack::default(),
            true,
            &yes(7),
            &store,
            &mut voice,
            0,
            on(7),
        );
        assert_eq!(voice.asked, [ON_LINE]);
        // Posture switched on (a restart with PAI_SEEN_POSTURE=on).
        let mut back = SaidBack::with_posture(true);
        assert!(back.said_on(&yes(7), &store), "activity's gate stays open");
        assert!(!back.said_posture(&yes(7), &store), "no posture frame yet");
        say(
            &mut back,
            true,
            &yes(7),
            &store,
            &mut voice,
            10,
            on_posture(7),
        );
        assert_eq!(voice.asked, [ON_LINE, POSTURE_ON_LINE]);
        assert!(back.said_posture(&yes(7), &store));
        assert_eq!(*store.said.borrow(), Some(on_posture(7)), "kept");
        // Said once: not again, here or after a restart.
        assert_eq!(back.step(true, &yes(7), &store, &mut voice, 20), Step::Idle);
        assert_eq!(
            SaidBack::with_posture(true).step(true, &yes(7), &store, &mut voice, 21),
            Step::Idle
        );
        // Posture switched off again: the posture line still covers it.
        assert_eq!(
            SaidBack::default().step(true, &yes(7), &store, &mut voice, 22),
            Step::Idle
        );
        assert_eq!(voice.asked.len(), 2);
    }

    #[test]
    fn a_forget_then_a_new_yes_needs_the_posture_line_again() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::with_posture(true);
        say(
            &mut back,
            true,
            &yes(7),
            &store,
            &mut voice,
            0,
            on_posture(7),
        );
        assert!(back.said_posture(&yes(7), &store));
        // The forget: off, said back.
        say(
            &mut back,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            10,
            Said::Off,
        );
        assert!(!back.said_posture(&yes(7), &store));
        // A new yes: no posture frame until its posture line began.
        assert!(!back.said_posture(&yes(30), &store));
        say(
            &mut back,
            true,
            &yes(30),
            &store,
            &mut voice,
            20,
            on_posture(30),
        );
        assert!(back.said_posture(&yes(30), &store));
        assert_eq!(voice.asked, [POSTURE_ON_LINE, OFF_LINE, POSTURE_ON_LINE]);
    }

    /// One step that asks for `said` and has it begun.
    fn say(
        back: &mut SaidBack,
        opted_in: bool,
        kept: &Kept,
        store: &Memory,
        voice: &mut Voice,
        now: u64,
        said: Said,
    ) {
        assert_eq!(
            back.step(opted_in, kept, store, voice, now),
            Step::Asked(said)
        );
        voice.next = Some(Heard::Begun);
        assert!(matches!(
            back.step(opted_in, kept, store, voice, now + 1),
            Step::Said(begun, _) if begun == said
        ));
    }

    /// #7767: the default's yes is said by nobody and needs no line; a
    /// spoken stop's no is not said again; the app's no still is.
    #[test]
    fn the_default_says_no_on_line_and_a_spoken_stop_no_second_off() {
        let by_default = Kept {
            yes: true,
            by: Some(pai_msgs::consent::BY_DEFAULT.into()),
            by_default: true,
            ..Kept::default()
        };
        let no = |by: &str| Kept {
            no: true,
            by: Some(by.into()),
            at_unix_s: Some(9),
            ..Kept::default()
        };
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::with_posture(true).with_more(true);
        assert_eq!(
            back.step(true, &by_default, &store, &mut voice, 0),
            Step::Idle
        );
        assert!(voice.asked.is_empty(), "{:?}", voice.asked);
        assert!(back.said_on(&by_default, &store));
        assert!(back.said_posture(&by_default, &store));
        assert!(back.said_more(true, &by_default, &store));
        assert!(!back.said_more(false, &by_default, &store));
        // A spoken stop after it, and after an on line said before the
        // switch: the voice's answer is the one line.
        let voice_no = no(pai_msgs::consent::BY_VOICE);
        assert_eq!(
            back.step(false, &voice_no, &store, &mut voice, 1),
            Step::Idle
        );
        store.set_said(on(7)).unwrap();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(false, &voice_no, &store, &mut voice, 2),
            Step::Idle
        );
        assert!(voice.asked.is_empty(), "{:?}", voice.asked);
        assert!(!back.said_on(&voice_no, &store));
        // The app's off is heard nowhere else: said once.
        say(
            &mut back,
            false,
            &no(pai_msgs::consent::BY_APP),
            &store,
            &mut voice,
            3,
            Said::Off,
        );
        assert_eq!(voice.asked, [OFF_LINE]);
        // A person's own yes still hears the on line.
        say(&mut back, true, &yes(11), &store, &mut voice, 5, on(11));
        assert_eq!(voice.asked, [OFF_LINE, ON_LINE]);
    }

    #[test]
    fn a_spoken_yes_waits_for_its_own_answer_and_never_interrupts_it() {
        let kept = Kept {
            by: Some(pai_msgs::consent::BY_VOICE.into()),
            ..yes(7)
        };
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        let mut setting = ActProgress::started(
            ("a-1", Some("l-1")),
            ActSort::Setting,
            "set_setting.watching_desk".into(),
            1,
            0,
        );
        let reply = |id: &str| {
            serde_json::from_value::<SaidLine>(serde_json::json!({
                "text":"I keep no pictures.", "by":"lamp", "source":"reply", "answers":id
            }))
            .unwrap()
        };
        back.answering(VoiceNow {
            answers: Some("l-1".into()),
            at_us: 0,
            owed: true,
            silent: false,
            heard: None,
        });
        assert_eq!(back.step(true, &kept, &store, &mut voice, 0), Step::Idle);
        setting.status = ActStatus::Failed;
        back.setting(setting.clone());
        back.reply(&reply("l-1"));
        assert_eq!(back.step(true, &kept, &store, &mut voice, 1), Step::Idle);
        assert!(!back.said_on(&kept, &store));
        setting.status = ActStatus::Done;
        back.setting(setting);
        back.reply(&reply("l-2"));
        assert_eq!(back.step(true, &kept, &store, &mut voice, 2), Step::Idle);
        assert!(!back.said_on(&kept, &store));
        back.answering(VoiceNow {
            answers: None,
            at_us: 3,
            owed: false,
            silent: false,
            heard: None,
        });
        back.reply(&reply("l-1"));
        assert_eq!(
            back.step(true, &kept, &store, &mut voice, 3),
            Step::Said(on(7), Ok(()))
        );
        assert!(back.said_on(&kept, &store));
        assert!(SaidBack::default().said_on(&kept, &store));
        assert!(!back.said_on(&yes(8), &store));
        // Turning on more noticing later needs a new disclosure.
        let mut more = SaidBack::with_posture(true).with_more(true);
        assert!(!more.said_posture(&kept, &store));
        assert!(!more.said_more(true, &kept, &store));
        assert!(voice.asked.is_empty());
        assert_eq!(
            more.step(true, &kept, &store, &mut voice, 4),
            Step::Asked(on_more(7, true))
        );
    }

    #[test]
    fn an_unplayed_reply_leaves_the_spoken_yes_owed() {
        let kept = Kept {
            by: Some(pai_msgs::consent::BY_VOICE.into()),
            ..yes(7)
        };
        for end in [None, Some("someone-else"), Some("l-1")] {
            let store = Memory::default();
            let mut back = SaidBack::default();
            let mut voice = Voice::default();
            let mut setting = ActProgress::started(
                ("a-1", Some("l-1")),
                ActSort::Setting,
                "set_setting.watching_desk".into(),
                1,
                0,
            );
            setting.status = ActStatus::Done;
            back.setting(setting);
            back.answering(VoiceNow {
                answers: Some("l-1".into()),
                at_us: 0,
                owed: true,
                silent: false,
                heard: None,
            });
            assert_eq!(back.step(true, &kept, &store, &mut voice, 1), Step::Idle);
            back.answering(VoiceNow {
                answers: end.map(str::to_owned),
                at_us: 2,
                owed: false,
                silent: false,
                heard: None,
            });
            let time = if end == Some("l-1") {
                VoiceNow::GOOD_FOR.as_micros() as u64 + 3
            } else {
                2
            };
            assert_eq!(
                back.step(true, &kept, &store, &mut voice, time),
                Step::Asked(on(7))
            );
            assert!(!back.said_on(&kept, &store));
            voice.next = Some(Heard::Begun);
            assert_eq!(
                back.step(true, &kept, &store, &mut voice, time + 1),
                Step::Said(on(7), Ok(()))
            );
            assert!(back.said_on(&kept, &store));
        }
        // Restarted after consent but before any speech, nobody owes a reply.
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        let store = Memory::default();
        assert_eq!(
            back.step(true, &kept, &store, &mut voice, 0),
            Step::Asked(on(7))
        );
        assert!(!back.said_on(&kept, &store));
    }

    #[test]
    fn said_once_when_turned_on_and_not_again() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 0),
            Step::Idle
        );
        assert!(voice.asked.is_empty(), "never on: neither line");
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 1),
            Step::Asked(on(7))
        );
        assert_eq!(voice.asked, [ON_LINE]);
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 2),
            Step::Waiting
        );
        voice.next = Some(Heard::Begun);
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 3),
            Step::Said(on(7), Ok(()))
        );
        assert_eq!(store.said(), Some(on(7)));
        for now in 4..100 {
            assert_eq!(
                back.step(true, &yes(7), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked.len(), 1, "said once");
    }

    #[test]
    fn a_restart_while_on_says_nothing_again() {
        let store = Memory::default();
        *store.said.borrow_mut() = Some(on(7));
        let mut voice = Voice::default();
        let mut restarted = SaidBack::default();
        for now in 0..10 {
            assert_eq!(
                restarted.step(true, &yes(7), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert!(voice.asked.is_empty());
    }

    #[test]
    fn not_begun_is_asked_again_later_only() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        voice.next = Some(Heard::NotBegun("expired".into()));
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 1),
            Step::NotSaid(on(7), "expired".into())
        );
        assert_eq!(back.step(true, &yes(7), &store, &mut voice, 2), Step::Idle);
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 1 + RETRY_US),
            Step::Asked(on(7))
        );
        assert_eq!(voice.asked.len(), 2);
        assert_eq!(store.said(), None);
    }

    #[test]
    fn a_said_back_not_kept_is_still_not_said_again_in_this_run() {
        let store = Memory {
            keeps_nothing: true,
            ..Memory::default()
        };
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        voice.next = Some(Heard::Begun);
        assert!(matches!(
            back.step(true, &yes(7), &store, &mut voice, 1),
            Step::Said(_, Err(_))
        ));
        for now in 2..50 {
            back.step(true, &yes(7), &store, &mut voice, now);
        }
        assert_eq!(voice.asked.len(), 1);
        // Nor the off line twice.
        say(
            &mut back,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            50,
            Said::Off,
        );
        for now in 60..100 {
            back.step(false, &Kept::default(), &store, &mut voice, now);
        }
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
    }

    #[test]
    fn turned_off_it_says_so_once_and_not_again_on_restart() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        say(&mut back, true, &yes(7), &store, &mut voice, 0, on(7));
        // The yes taken back in the app.
        say(
            &mut back,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            10,
            Said::Off,
        );
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
        assert_eq!(store.said(), Some(Said::Off));
        for now in 20..100 {
            assert_eq!(
                back.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        // A restart while off.
        let mut restarted = SaidBack::default();
        for now in 0..10 {
            assert_eq!(
                restarted.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked.len(), 2, "said once each way");
        // On again later: the on line again, then off again.
        say(&mut restarted, true, &yes(9), &store, &mut voice, 20, on(9));
        say(
            &mut restarted,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            30,
            Said::Off,
        );
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE, ON_LINE, OFF_LINE]);
    }

    #[test]
    fn a_forget_says_the_off_line() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        say(&mut back, true, &yes(7), &store, &mut voice, 0, on(7));
        // A forget: the gate's opt-in is off, whether or not the voice has
        // removed the kept yes yet.
        say(&mut back, false, &yes(7), &store, &mut voice, 10, Said::Off);
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
        // A yes given again after it is said back again.
        assert_eq!(
            back.step(true, &yes(9), &store, &mut voice, 20),
            Step::Asked(on(9))
        );
    }

    #[test]
    fn no_off_line_when_the_on_line_was_never_said() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        voice.next = Some(Heard::NotBegun("no say service".into()));
        back.step(true, &yes(7), &store, &mut voice, 1);
        for now in [2, 3, 2 + RETRY_US] {
            assert_eq!(
                back.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked, [ON_LINE]);
    }

    #[test]
    fn an_off_line_not_begun_is_asked_again_while_still_off() {
        let store = Memory::default();
        *store.said.borrow_mut() = Some(on(7));
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        let off = Kept::default();
        assert_eq!(
            back.step(false, &off, &store, &mut voice, 0),
            Step::Asked(Said::Off)
        );
        voice.next = Some(Heard::NotBegun("refused".into()));
        back.step(false, &off, &store, &mut voice, 1);
        assert_eq!(back.step(false, &off, &store, &mut voice, 2), Step::Idle);
        // On again before the retry: no off line owed, and the yes kept
        // since is the one said back, so nothing.
        assert_eq!(back.step(true, &yes(7), &store, &mut voice, 3), Step::Idle);
        assert_eq!(
            back.step(false, &off, &store, &mut voice, 1 + RETRY_US),
            Step::Asked(Said::Off)
        );
    }

    #[test]
    fn a_forget_before_the_on_line_begins_withdraws_it_and_says_no_off_line() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(true, &yes(7), &store, &mut voice, 0),
            Step::Asked(on(7))
        );
        // The voice busy: a forget comes while the on line is still queued.
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 1),
            Step::Withdrawn(on(7))
        );
        assert_eq!(voice.cancels, 1);
        // Cancelled once, then its answer awaited.
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 2),
            Step::Waiting
        );
        assert_eq!(voice.cancels, 1);
        voice.next = Some(Heard::NotBegun("dropped: stopped by its asker".into()));
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 3),
            Step::NotSaid(on(7), "dropped: stopped by its asker".into())
        );
        // The on line never began: no off line is owed, now or later.
        for now in [4, 5, 4 + RETRY_US] {
            assert_eq!(
                back.step(false, &Kept::default(), &store, &mut voice, now),
                Step::Idle
            );
        }
        assert_eq!(voice.asked, [ON_LINE]);
        assert_eq!(store.said(), None);
        assert!(!back.said_on(&yes(7), &store));
    }

    #[test]
    fn a_withdrawn_on_line_that_had_begun_is_said_and_the_off_line_follows() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 1),
            Step::Withdrawn(on(7))
        );
        // It began before the cancel reached it: said, if cut.
        voice.next = Some(Heard::Begun);
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 2),
            Step::Said(on(7), Ok(()))
        );
        assert_eq!(
            back.step(false, &Kept::default(), &store, &mut voice, 3),
            Step::Asked(Said::Off)
        );
        assert_eq!(voice.asked, [ON_LINE, OFF_LINE]);
    }

    #[test]
    fn another_yes_while_the_on_line_is_queued_asks_for_the_new_one_at_once() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        back.step(true, &yes(7), &store, &mut voice, 0);
        assert_eq!(
            back.step(true, &yes(8), &store, &mut voice, 1),
            Step::Withdrawn(on(7))
        );
        voice.next = Some(Heard::NotBegun("dropped: stopped by its asker".into()));
        back.step(true, &yes(8), &store, &mut voice, 2);
        // A withdrawn line waits no retry.
        assert_eq!(
            back.step(true, &yes(8), &store, &mut voice, 3),
            Step::Asked(on(8))
        );
        assert_eq!(voice.cancels, 1);
    }

    #[test]
    fn said_on_only_once_the_on_line_for_this_yes_began() {
        let store = Memory::default();
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert!(!back.said_on(&yes(7), &store));
        back.step(true, &yes(7), &store, &mut voice, 0);
        assert!(!back.said_on(&yes(7), &store), "asked, not begun");
        voice.next = Some(Heard::Begun);
        back.step(true, &yes(7), &store, &mut voice, 1);
        assert!(back.said_on(&yes(7), &store));
        assert!(!back.said_on(&yes(8), &store), "another yes");
        assert!(!back.said_on(&Kept::default(), &store), "no yes");
        // Kept from an earlier run.
        assert!(SaidBack::default().said_on(&yes(7), &store));
        say(
            &mut back,
            false,
            &Kept::default(),
            &store,
            &mut voice,
            10,
            Said::Off,
        );
        assert!(!back.said_on(&yes(7), &store), "said off since");
    }

    #[test]
    fn another_yes_is_said_back() {
        let store = Memory::default();
        *store.said.borrow_mut() = Some(on(7));
        let mut voice = Voice::default();
        let mut back = SaidBack::default();
        assert_eq!(
            back.step(true, &yes(8), &store, &mut voice, 0),
            Step::Asked(on(8))
        );
    }
}
