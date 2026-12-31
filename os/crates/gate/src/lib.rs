//! pai-gate's judgement, kept apart from the bus so it can be tested alone
//! (`docs/brain-v3.md`, the programs' table; `docs/brain-v3-contract.md`).
//!
//! The gate only closes. It says two things, each kept and said again every
//! second:
//!
//! - `gate/senses`: whether the senses may take anything in. Shut until the
//!   controls first say the slide is open or that none is wired, shut while
//!   the slide is closed, and shut while it can't be read: a slide that can't
//!   be read may be closed. Today's voice stays muted the same way while its
//!   slide is unknown (`voice/src/physical_privacy.rs`).
//! - `gate/hold`: what every actor and the choice must hold.
//!
//! - `act/request`: a person's stop, asked once for each (contract 0.57): a
//!   line `pai-call` judged a stop (`call/verdict`'s `kind: "stop"`), or a
//!   press the controls read as one (`controls/state`'s `latest_stop`), or a
//!   hand on the head while the lamp speaks (`controls/touch`'s
//!   `when_speaking`, by `voice/state`; contract 0.293), or is in the middle of
//!   an act that somebody asked for (`act/now`): who lays a hand on it in a
//!   dance wants it still, as who says "stop" does. A hand on it at rest, or in
//!   something of its own, is a hand.
//!   Every actor ends what it has under way, a person's own included, and
//!   `pai-body` stops the motors on it without waiting for any other part.
//!   After it, `gate/hold` holds `all` (why `stop`) for [`GateStop::HOLDS`], so
//!   nothing the lamp had in hand begins again as the stop ends it. What it does
//!   after that is the thinking's to decide: `pai-thought` is told that it was
//!   stopped, and when (the PM's 8078240533, 4: a lamp told to stop in the evening
//!   greeted nobody in the morning).
//! - A stop word `pai-stop` hears over something to stop (`stop/heard`,
//!   contract 0.308) may be a "wait", or neither: `gate/hold` holds `move`
//!   (why `maybe_stop`) at once, until `pai-mind` says what it was, by
//!   the line's words or by the model that is asked about them, however long
//!   that takes (`stop/settled`, contract 0.338). So the arm is still already
//!   if it was one. What the lamp says goes on until it is known (contract
//!   0.403): most such sounds are its own words. With no mind
//!   there to say it, it was a stop: the first second of a stop waits for no
//!   judgment.
//!
//! The senses open only on a reading that says open, so the gate never says
//! open where today's voice would stay muted (contract 0.2). A lamp built
//! without a slide says open, with why `no_slide`. On a lamp whose controls
//! don't read the slide (`PAI_PRIVACY_CONTROLS` unset), the voice reads it
//! itself and the gate can't, so the senses stay shut (`slide_elsewhere`)
//! until the slide's reading is said on the bus.
//! A person's mute, and a person putting the lamp to sleep, shut the senses
//! too ([`mute`], contract 0.19). The gate keeps them on disk; until the
//! voice asks it on `gate/mute`, the voice's own record is what it reads.
//! Put to sleep, a sound like its name ([`Gate::woken_by`]) opens the ears for
//! one line, a touch for as long as `call/open` stands. The settled word on the
//! line wakes the lamp or lets it sleep on, and so does its end where it had no
//! word ([`Gate::turn`]). Its name read in the line, as a call, wakes it while they
//! still speak.
use pai_msgs::{
    ActNow, Acting, CallKind, CallOpen, CallVerdict, CalledWhy, ControlIntent, ControlsState,
    GateAskStopRequest, GateHold, GateMaySay, GateScope, GateSenses, GateStop, HearingHeard,
    HearingTurn, MaySay, NameHeard, StopBy, StopHeard, StopSettled, ToldToWait, TouchEvent,
    TouchGesture, TouchIntent, TouchSource, TurnState, Voice, VoiceState,
};

pub mod mute;
pub use mute::Mute;

/// `controls/state` comes ten times a second. Silent this long after a slide
/// was seen, it is gone, and the slide with it.
pub const CONTROLS_GONE_US: u64 = 1_000_000;

/// A closed slide is open again once it has read open for this long: a contact that bounces, or a slide
/// left halfway, opens nothing. It closes at once.
pub const OPEN_STEADY_US: u64 = 60_000;

/// What the controls last said of the privacy slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slide {
    /// A level was read: closed or open.
    Read { closed: bool },
    /// The slide is wired but its reading failed.
    Fault,
    /// The controls say no slide is wired on this lamp.
    NotWired,
    /// The controls say nothing of a slide: its reading is off, and the
    /// voice reads it itself.
    Unsaid,
}

/// The slide, as one `controls/state` says it.
pub fn slide_of(state: &ControlsState) -> Slide {
    if state.no_privacy_slide {
        return Slide::NotWired;
    }
    match &state.privacy {
        None => Slide::Unsaid,
        Some(switch) => match switch.muted {
            Some(closed) if switch.check().is_ok() => Slide::Read { closed },
            _ => Slide::Fault,
        },
    }
}

/// The gate's state: the newest of each input, timed by when it was read on
/// this host's clock.
#[derive(Debug, Default)]
pub struct Gate {
    slide: Option<(Slide, u64)>,
    /// A level was read from the slide since the gate started: from then on,
    /// a slide that can't be read shuts the senses.
    slide_seen: bool,
    /// Whether the slide is closed, so that the lamp sleeps ([`mute::Record::says`]), as last known.
    slide_closed: Option<bool>,
    /// Since when a closed slide has read open.
    opening_us: Option<u64>,
    /// A person's mute, as read at start and as asked since.
    mute: Option<Mute>,
    /// The newest stop said, kept for the hold after it.
    stop: Option<GateStop>,
    /// What the lamp's voice last said it does, and when.
    voice: Option<(Voice, u64)>,
    /// The newest press the controls read as a stop, by its session and
    /// sequence: `None` until the controls are first read. The press kept
    /// in the first reading is an old one, never acted on.
    touch_seen: Option<Option<(String, u64)>>,
    /// The newest stop said's id ([`said_id`]): its verdict read again is
    /// no second stop, whatever came between.
    stopped_line: Option<(String, StopBy)>,
    /// The "wait" said to the lamp, until somebody speaks to it or touches it: the newest, last, and any before it for as long as nobody
    /// knows whether that newest was for the lamp. Said to somebody else, it takes none of the others along.
    told_to_wait: Vec<ToldToWait>,
    /// The newest word heard that may be a stop ([`StopHeard::word_us`]), until it is known what it was.
    word_us: Option<u64>,
    /// What a person last let the lamp say, and since when that is less than before.
    wanted: Option<(MaySay, Option<u64>)>,
    /// Until when `pai-mind`'s word holds that a line may begin now, as somebody touched the lamp (`call/open`).
    ear_until_us: u64,
    /// What opened the ears of the sleeping lamp, while it may be followed by a word.
    ajar: Option<Ajar>,
    /// Somebody spoke to the sleeping lamp then: it is to be woken.
    spoken_awake: bool,
    /// When `pai-hear` last said how far it has listened (`hearing/heard`).
    ear_us: Option<u64>,
    /// Whether an act that somebody asked for has its turn, as "stop" goes by it too.
    acting: Acting,
}

/// A short touch on a lamp that somebody sent to sleep, or a sound like its name, wakes it quietly: its ears open, and nothing
/// else. The sleep still stands, and unless they speak to it, it sleeps on.
#[derive(Clone, Debug)]
struct Ajar {
    by: OpenedAsleep,
    /// The line begun since, until whom it is for is known.
    line: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenedAsleep {
    /// For as long as the mind says that a line may begin.
    Hand,
    /// Until the ear has listened past this moment, the hearing's end by `pai-name`'s stamp, and nobody spoke; then no longer
    /// than their one line.
    /// `sure`: as sure as a call has to be. Only then is a line without any word a call.
    Name { over_us: u64, sure: bool },
}

impl Gate {
    pub fn new() -> Self {
        Self::default()
    }

    /// A `controls/state` read at `now_us`; a new press read as a stop is
    /// returned, to be asked on `act/request`.
    pub fn controls(&mut self, state: &ControlsState, now_us: u64) -> Option<GateStop> {
        let slide = self.steady(slide_of(state), now_us);
        self.slide_closed = match slide {
            Slide::Read { closed } => Some(closed),
            Slide::NotWired => Some(false),
            // Its reading is elsewhere, or lost: as it was.
            Slide::Unsaid => self.slide_closed.or(Some(false)),
            Slide::Fault => self.slide_closed,
        };
        self.slide_seen |= matches!(slide, Slide::Read { .. });
        self.slide = Some((slide, now_us));
        let press = state
            .latest_stop
            .as_ref()
            .filter(|press| state.enabled && press.enabled && press.intent == ControlIntent::Stop)
            .map(|press| (press.session_id.clone(), press.stamp.sequence));
        let first = self.touch_seen.is_none();
        let seen = self.touch_seen.replace(press.clone()).flatten();
        // A press on a lamp muted or put to sleep wakes it: no stop, but of an alarm that sounds.
        let wakes = self.resting() && !self.speaks(now_us);
        if first || press.is_none() || press == seen || wakes {
            return None;
        }
        Some(self.stopped(
            // Its own also after `pai-gate` begins again: a count would name the last one's.
            format!("touch-{now_us}"),
            StopBy::Touch,
            now_us,
            now_us,
        ))
    }

    /// A `call/verdict` read at `now_us`. A fresh verdict of kind `stop`
    /// (contract 0.56) for a line not stopped for yet is returned, to be said
    /// on `act/request`. The verdict is kept on the bus, so one read at start,
    /// or read again, is never a second stop.
    ///
    /// A `settled` stop (contract 0.114) repeats one said before it, which may
    /// have had no line's id yet: it is no second stop.
    ///
    /// A "wait" ends what a stop ends (contract 0.346), and the lamp knows that it was told so until
    /// somebody speaks to it.
    pub fn verdict(&mut self, verdict: &CallVerdict, now_us: u64) -> Option<GateStop> {
        self.spoken_to(verdict);
        let by = match verdict.kind {
            Some(CallKind::Stop) => StopBy::Said,
            Some(CallKind::Pause) => StopBy::Wait,
            _ => return None,
        };
        if verdict.settled
            || now_us.saturating_sub(verdict.at_us) >= GateStop::FRESH.as_micros() as u64
            || self.stopped_line.as_ref() == Some(&(said_id(verdict), by))
        {
            return None;
        }
        self.stopped_line = Some((said_id(verdict), by));
        // As old as its line's end, or as it was heard in a line still open. Not as its line's start:
        // a story asked for since is what they stop. Nor as its verdict, which comes after the words
        // are read: a line said meanwhile is still answered.
        let said_us = verdict.ended_us.unwrap_or(verdict.at_us);
        let line = said_id(verdict);
        if by == StopBy::Said {
            return Some(self.stopped(line, by, said_us, now_us));
        }
        // An id of its own: "wait, no, stop" is both in one line, and each is acted on once.
        let wait = asked(format!("wait-{line}"), by, said_us, now_us);
        // One heard before its line had begun has no id that a settled verdict could name: the next is that word again, under its line.
        self.told_to_wait
            .pop_if(|told| told.line.starts_with(BEFORE_A_LINE));
        self.told_to_wait.push(ToldToWait {
            line,
            since_us: wait.said(),
        });
        Some(wait)
    }

    /// Whether `verdict`, for good, says that somebody spoke to the lamp since it was told to wait, or
    /// that the "wait" was none.
    fn spoken_to(&mut self, verdict: &CallVerdict) {
        // A line heard in its sleep: for the lamp, it wakes. A "stop" is for what sounds. By the settled word, or by one that says that its
        // name was read in it, written as a call (contract 0.562): the line can be open for long yet, beside a television. Never by the first
        // word alone, which is said as the line begins, before anybody knows whether it has words at all.
        if (verdict.settled || verdict.name_read)
            && let Some(ajar) = &mut self.ajar
            && ajar.line.as_ref() == Some(&verdict.line)
        {
            let stops = matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause));
            self.spoken_awake |= verdict.called.open && !stops;
            ajar.line = None;
            self.name_alone_shuts();
        }
        if !verdict.settled {
            return;
        }
        let its_own = |told: &ToldToWait| told.line == verdict.line;
        if verdict.kind == Some(CallKind::Pause) {
            // It was for the lamp: it stands in place of those before it.
            if let Some(at) = self.told_to_wait.iter().position(its_own) {
                self.told_to_wait.drain(..at);
            }
            return;
        }
        let said_us = verdict.ended_us.unwrap_or(verdict.at_us);
        self.told_to_wait.retain(|told| {
            let goes_on = verdict.called.open && said_us > told.since_us;
            !its_own(told) && !goes_on
        });
    }

    /// `act/now` read at `now_us`.
    pub fn act(&mut self, act: &ActNow, now_us: u64) {
        self.acting.act(act, now_us);
    }

    /// A `controls/touch` read at `now_us`: a hand that means stop while the lamp speaks, or does what somebody asked of it, is a stop
    /// to ask, once for each hand. A button's press comes in `controls/state`, spoken over or not.
    pub fn touched(&mut self, touch: &TouchEvent, now_us: u64) -> Option<GateStop> {
        let fresh = now_us.saturating_sub(touch.observed_us) < GateStop::FRESH.as_micros() as u64;
        self.told_to_wait
            .retain(|told| !(fresh && touch.enabled && touch.began_us > told.since_us));
        if self.mute == Some(Mute::PutToSleep)
            && self.slide_closed == Some(false)
            && fresh
            && touch.enabled
            && (touch.source, touch.gesture) == (TouchSource::Head, TouchGesture::Tap)
        {
            // A line begun since something like its name was heard goes on.
            let line = self.ajar.take().and_then(|ajar| ajar.line);
            let by = OpenedAsleep::Hand;
            self.ajar = Some(Ajar { by, line });
        }
        let speaks = self.speaks(now_us);
        // Asleep it says only what they set: the hand that wakes it ends that too.
        let asks = fresh
            && touch.enabled
            && touch.source != TouchSource::Primary
            && touch.intent(
                speaks || self.acting.told_to(now_us),
                self.resting() && !speaks,
            ) == Some(TouchIntent::Stop);
        let stopped_by_it =
            (self.stop.as_ref()).is_some_and(|stop| stop.said() >= touch.began_us.max(1));
        (asks && !stopped_by_it).then(|| {
            self.stopped(
                format!("touch-{now_us}"),
                StopBy::Touch,
                touch.began_us,
                now_us,
            )
        })
    }

    fn speaks(&self, now_us: u64) -> bool {
        self.voice.is_some_and(|(voice, at_us)| {
            voice == Voice::Speaking
                && now_us.saturating_sub(at_us) < VoiceState::LASTS.as_micros() as u64
        })
    }

    /// Whether the lamp is asleep or muted, by the slide or by a person: a hand wakes it then.
    fn resting(&self) -> bool {
        self.slide_closed == Some(true) || self.mute != Some(Mute::Open)
    }

    /// `voice/state` read at `now_us`.
    pub fn voice(&mut self, state: VoiceState, now_us: u64) {
        self.voice = Some((state.with_what_it_holds(), now_us));
    }

    /// A stop word heard (`stop/heard`): over something to stop, the lamp is held for it.
    pub fn heard(&mut self, heard: &StopHeard) {
        if !heard.over.is_nothing() {
            self.word_us = self.word_us.max(Some(heard.word_us));
        }
    }

    /// What this gate last said before it began again (`gate/hold`): a word it held for, it holds for
    /// still, and told to wait, it knows it still.
    pub fn held_before(&mut self, hold: &GateHold) {
        self.word_us = self.word_us.max(hold.word_us);
        self.told_to_wait = hold.told_to_wait.iter().cloned().collect();
    }

    /// `pai-mind` knows what the words were (`stop/settled`): the lamp is let go once that has reached the
    /// newest. A stop among them was said as one.
    pub fn settled(&mut self, settled: &StopSettled) {
        self.word_us = self.word_us.filter(|word_us| *word_us > settled.until_us);
    }

    /// `pai-mind` is not there, and nobody else can say that a word heard was no
    /// stop: it was one, to be asked on `act/request`.
    pub fn unjudged(&mut self, now_us: u64) -> Option<GateStop> {
        self.ajar = None;
        let word_us = self.word_us.take()?;
        Some(self.stopped(format!("heard-{word_us}"), StopBy::Said, word_us, now_us))
    }

    fn stopped(&mut self, id: String, by: StopBy, said_us: u64, now_us: u64) -> GateStop {
        let stop = asked(id, by, said_us, now_us);
        self.told_to_wait.clear();
        self.stop = Some(stop.clone());
        stop
    }

    /// The model that answered a line found it a stop (`gate/ask_stop`,
    /// contract 0.122), read at `now_us`: the stop to ask on `act/request`, or
    /// none when one asked no earlier has ended all this one would, or this very
    /// line was a stop already, so nothing is stopped twice.
    pub fn ask_stop(&mut self, ask: &GateAskStopRequest, now_us: u64) -> Option<GateStop> {
        if self
            .stop
            .as_ref()
            .is_some_and(|stop| stop.said() >= ask.said_us)
            || self.stopped_line.as_ref() == Some(&(ask.line.clone(), StopBy::Said))
        {
            return None;
        }
        self.stopped_line = Some((ask.line.clone(), StopBy::Said));
        Some(self.stopped(ask.line.clone(), StopBy::Said, ask.said_us, now_us))
    }

    /// A person's mute, as kept ([`mute::load`]) or as just asked: it shuts
    /// the senses at once, before it is kept.
    pub fn muted(&mut self, mute: Mute) {
        self.mute = Some(mute);
        self.ajar = None;
    }

    /// `call/open` read at `now_us`: whether the ear of the lamp is open to whoever touched it. It may be read before the
    /// touch it is for.
    pub fn ear(&mut self, said: &CallOpen, now_us: u64) {
        let touched = said.open.filter(|open| open.why == CalledWhy::Touch);
        let until_us = touched.map_or(0, |open| {
            open.until_us
                .min(now_us + CallOpen::LASTS.as_micros() as u64)
        });
        let closes = std::mem::replace(&mut self.ear_until_us, until_us) > 0 && until_us == 0;
        if closes {
            (self.ajar).take_if(|ajar| ajar.by == OpenedAsleep::Hand && ajar.line.is_none());
        }
    }

    /// `hearing/turn` read: a line begun since the ears opened keeps them open until it is known whom it was for.
    pub fn turn(&mut self, turn: &HearingTurn, now_us: u64) {
        let Some(ajar) = &mut self.ajar else {
            return;
        };
        let may_begin = match ajar.by {
            OpenedAsleep::Hand => self.ear_until_us > now_us,
            // One line: the next is no longer about that sound.
            OpenedAsleep::Name { .. } => ajar.line.is_none(),
        };
        if turn.may_ask() && may_begin {
            ajar.line = Some(turn.line.clone());
        } else if turn.words == Some(false) && ajar.line.as_ref() == Some(&turn.line) {
            let by_its_name = ajar.by != OpenedAsleep::Hand;
            let sure = matches!(ajar.by, OpenedAsleep::Name { sure: true, .. });
            // "Lamp?" and no more: surely heard, and no reader made a word of it. They may go on; once it is over, it was a call.
            if by_its_name && turn.state != TurnState::Ended {
                return;
            }
            self.spoken_awake |= sure;
            ajar.line = None;
            self.name_alone_shuts();
        }
    }

    /// `hearing/heard` read at `now_us`: how far the ear has listened. Past a sound like its name with no line begun, nobody spoke.
    pub fn listened(&mut self, said: &HearingHeard, now_us: u64) {
        self.ear_us = Some(now_us);
        let nobody = |ajar: &mut Ajar| {
            let OpenedAsleep::Name { over_us, .. } = ajar.by else {
                return false;
            };
            let none_begun = ajar.line.is_none() && said.line.is_none();
            none_begun && said.until_us > over_us
        };
        self.ajar.take_if(nobody);
    }

    /// Another ear than before says `hearing/heard`: it knows nothing of what was said before it began. One that only wasn't heard for a
    /// while, as it or this gate had no time, still knows its line.
    pub fn ear_began_again(&mut self) {
        (self.ajar).take_if(|ajar| ajar.by != OpenedAsleep::Hand);
    }

    /// Whether anybody listens where the senses are open, by the ear's own word.
    fn ear_there(&self, now_us: u64) -> bool {
        let lasts = HearingHeard::LASTS.as_micros() as u64;
        (self.ear_us).is_some_and(|at_us| now_us.saturating_sub(at_us) < lasts)
    }

    /// Something the mind said was lost before `next`, or it is another mind than before: whom the awaited line was for may have been
    /// that, and it is said once (Welcome, 28 Dec: the ears stayed open for hours, and no call woke it). The line that `next` is about
    /// was said into the same open ears, so it is the one that is awaited now. None: `next` can't be read.
    pub fn missed_a_verdict(&mut self, next: Option<&CallVerdict>) {
        if let Some(ajar) = &mut self.ajar
            && ajar.line.is_some()
        {
            ajar.line = next.map(|next| next.line.clone());
            self.name_alone_shuts();
        }
    }

    /// Ears that only a sound like its name opened: nothing is awaited any more, they shut.
    fn name_alone_shuts(&mut self) {
        (self.ajar).take_if(|ajar| ajar.by != OpenedAsleep::Hand && ajar.line.is_none());
    }

    /// Whether somebody is in the middle of a line, or it isn't known yet whom it was for, in its sleep.
    fn spoken_to_asleep(&self) -> bool {
        self.ajar.as_ref().is_some_and(|ajar| ajar.line.is_some())
    }

    /// Whether the ears of a lamp put to sleep are open at `now_us`.
    fn listens_asleep(&self, now_us: u64) -> bool {
        let open = |ajar: &Ajar| match ajar.by {
            OpenedAsleep::Hand => ajar.line.is_some() || self.ear_until_us > now_us,
            OpenedAsleep::Name { .. } => self.ear_there(now_us),
        };
        self.ajar.as_ref().is_some_and(open)
    }

    /// Nobody tells of a line now: one begun after a touch will not be told as over. One that hasn't begun may still begin. Ears that a
    /// sound like its name opened go by `hearing/heard`, which is said in the quiet too: a line is told of only while somebody speaks.
    pub fn deaf(&mut self) {
        if let Some(ajar) = &mut self.ajar
            && ajar.by == OpenedAsleep::Hand
        {
            ajar.line = None;
        }
    }

    /// Whether somebody has spoken to the sleeping lamp since this was last asked: the sleep is over.
    pub fn spoken_awake(&mut self) -> bool {
        std::mem::take(&mut self.spoken_awake)
    }

    /// `slide` as it counts: a closed one that reads open is closed until it has done so for
    /// [`OPEN_STEADY_US`].
    fn steady(&mut self, slide: Slide, now_us: u64) -> Slide {
        let opens = slide == (Slide::Read { closed: false }) && self.slide_closed == Some(true);
        self.opening_us = opens.then(|| self.opening_us.unwrap_or(now_us));
        match self.opening_us {
            Some(since) if now_us.saturating_sub(since) < OPEN_STEADY_US => {
                Slide::Read { closed: true }
            }
            _ => slide,
        }
    }

    /// Whether a person's slide is closed, as last known; `None` until it is.
    pub fn slide_closed(&self) -> Option<bool> {
        self.slide_closed
    }

    /// What the gate that ran before this one last let the lamp say (`gate/may_say`): a person who asked for
    /// less then asked for it then, not as this one begins.
    pub fn let_say_before(&mut self, may: &GateMaySay) {
        self.wanted = Some((may.may, may.ends_before_us));
    }

    /// The gate that ran before this one said last that the slide was closed.
    pub fn slide_was_closed(&mut self) {
        self.slide_closed = Some(true);
    }

    /// `gate/senses` at `now_us`: the slide's reading first, then a
    /// person's mute, which shuts whatever the slide says.
    pub fn senses(&self, now_us: u64) -> GateSenses {
        let senses = self.slide_senses(now_us);
        if !senses.open {
            return senses;
        }
        let shut = |why: &str| GateSenses {
            open: false,
            why: Some(why.to_owned()),
            name: false,
        };
        match self.mute {
            None => shut("unknown"),
            Some(Mute::Muted) => shut("muted"),
            Some(Mute::PutToSleep) if self.listens_asleep(now_us) => GateSenses {
                open: true,
                why: Some(match self.ajar.as_ref().map(|ajar| ajar.by) {
                    Some(OpenedAsleep::Name { .. }) => GateSenses::LIKE_ITS_NAME.to_owned(),
                    _ => GateSenses::TOUCHED.to_owned(),
                }),
                name: false,
            },
            Some(Mute::PutToSleep) => GateSenses {
                name: true,
                ..shut(GateSenses::PUT_TO_SLEEP)
            },
            Some(Mute::PutToSleepAndMuted) => shut(GateSenses::PUT_TO_SLEEP),
            Some(Mute::Open) => senses,
        }
    }

    /// Its name, `heard` at `sent_us`, heard well enough to listen: put to sleep and with its slide open, the lamp pricks up its ears.
    /// Whether somebody called it is told by what they said, as awake. Not while it is still being said:
    /// open ears are given another sound than sleeping ones, and `pai-name` would hear the name cut in two.
    ///
    /// Whether that wakes it: only where no ear is there to listen, and then as surely as a name has to be heard to call it.
    pub fn woken_by(&mut self, heard: &NameHeard, sent_us: u64, now_us: u64) -> bool {
        // Where the ear can tell that it was no greeting, "Lamp" and no more wakes nobody; and it tells so, or takes it all back, with the
        // hearing's last word (contract 0.570).
        let sure =
            !heard.rising && heard.score >= NameHeard::ITS_NAME && heard.greeted != Some(false);
        // Called once more, and surely now, while a name nearly heard has its ears open: "Lamp? Lamp!" is as sure as the second.
        if let Some(Ajar {
            by: OpenedAsleep::Name { sure: was, .. },
            ..
        }) = &mut self.ajar
        {
            *was |= sure;
        }
        let since = self.wanted.and_then(|(_, since)| since);
        let called =
            self.senses(now_us).name && since.is_some_and(|since| heard.first_us(sent_us) >= since);
        if !called {
            return false;
        }
        // Open ears send what they hear out to be read, to a server: a lamp that somebody sent to sleep does that for its name alone.
        // One hardly heard as well, as only what is written of it wakes the lamp then.
        if heard.score < NameHeard::OPENS_EARS {
            return false;
        }
        if !self.ear_there(now_us) {
            return sure;
        }
        if !heard.rising {
            self.ajar = Some(Ajar {
                by: OpenedAsleep::Name {
                    over_us: sent_us,
                    sure,
                },
                line: None,
            });
        }
        false
    }

    /// What a person lets the lamp say, by their mute and the slide as last known. None: not known yet.
    fn wanted(&self) -> Option<MaySay> {
        match (self.slide_closed, self.mute) {
            (Some(true), _) | (_, Some(Mute::Muted)) => Some(MaySay::Nothing),
            (Some(false), Some(Mute::PutToSleep | Mute::PutToSleepAndMuted)) => Some(MaySay::Set),
            (Some(false), Some(Mute::Open)) => Some(MaySay::All),
            _ => None,
        }
    }

    /// `gate/may_say` at `now_us`. A fault that shuts the senses is nobody's wish for quiet: an alarm
    /// still sounds, and no more than that, since the lamp hears nobody. None: not known yet, so there is
    /// nothing to say of it, and what was said last stands for as long as it is good.
    pub fn may_say(&mut self, now_us: u64) -> Option<GateMaySay> {
        let wanted = self.wanted()?;
        let since = match self.wanted {
            _ if wanted == MaySay::All => None,
            Some((was, since)) if was <= wanted => since,
            _ => Some(now_us.max(1)),
        };
        self.wanted = Some((wanted, since));
        // Somebody is speaking to it in its sleep, after a touch or its name: it may answer them, however soon its answer is there. Waiting
        // for the word that this wakes it, an answer that is quicker than that was passed over for good (Sounds, Pipeline: one
        // in twelve is there within 150 ms of the settled word, the first after 2). A cough takes it back, and the sleep is as
        // old as it was, so that nothing that rings meanwhile ends by it. With its ears shut by a fault it answers nobody.
        if self.mute == Some(Mute::PutToSleep)
            && self.spoken_to_asleep()
            && self.senses(now_us).open
        {
            return Some(GateMaySay::of(MaySay::All));
        }
        let deaf = wanted == MaySay::All && !self.senses(now_us).open;
        Some(GateMaySay {
            may: if deaf { MaySay::Set } else { wanted },
            ends_before_us: since,
        })
    }

    fn slide_senses(&self, now_us: u64) -> GateSenses {
        let shut = |why: &str| GateSenses {
            open: false,
            why: Some(why.to_owned()),
            name: false,
        };
        let open = GateSenses {
            open: true,
            why: None,
            name: false,
        };
        let Some((slide, at_us)) = self.slide else {
            return shut("unknown");
        };
        if self.slide_seen && now_us.saturating_sub(at_us) >= CONTROLS_GONE_US {
            return shut("controls_gone");
        }
        match slide {
            Slide::Read { closed: true } => shut("slide"),
            Slide::Read { closed: false } => open,
            Slide::NotWired => GateSenses {
                open: true,
                why: Some("no_slide".to_owned()),
                name: false,
            },
            Slide::Fault => shut("slide_fault"),
            Slide::Unsaid if self.slide_seen => shut("slide_unsaid"),
            Slide::Unsaid => shut("slide_elsewhere"),
        }
    }

    /// `gate/hold` at `now_us`: `all` for [`GateStop::HOLDS`] after a stop, and
    /// `move` while a word heard may be one. Neither hides the other: a second "stop" right after a
    /// first is still a word nobody knows yet, and a move a person asked for between the two stands
    /// still for it.
    pub fn hold(&self, now_us: u64) -> GateHold {
        let stopped = self.stop.as_ref().is_some_and(|stop| {
            now_us.saturating_sub(stop.said()) < GateStop::HOLDS.as_micros() as u64
        });
        let scopes: &[GateScope] = if stopped {
            &[GateScope::All]
        } else if self.word_us.is_some() {
            &[GateScope::Move]
        } else {
            &[]
        };
        let why = if self.word_us.is_some() {
            Some(GateHold::MAYBE_STOP)
        } else {
            stopped.then_some(GateStop::WHY)
        };
        GateHold {
            scopes: scopes
                .iter()
                .map(|scope| scope.as_str().to_owned())
                .collect(),
            why: why.map(str::to_owned),
            word_us: self.word_us,
            told_to_wait: self.told_to_wait.last().cloned(),
        }
    }
}

/// A stop taken at `now_us`, asked for at `said_us`.
fn asked(id: String, by: StopBy, said_us: u64, now_us: u64) -> GateStop {
    GateStop {
        id,
        by,
        at_us: now_us,
        said_us: Some(said_us.clamp(1, now_us.max(1))),
    }
}

/// How the id of a word begins that was heard before any line had.
const BEFORE_A_LINE: &str = "said-";

/// A stop said's id: its line's, or, before any line began, the verdict's
/// own time (`said-<at_us>`), which is one for each verdict.
fn said_id(verdict: &CallVerdict) -> String {
    if verdict.line.is_empty() {
        format!("{BEFORE_A_LINE}{}", verdict.at_us)
    } else {
        verdict.line.clone()
    }
}

#[cfg(test)]
mod tests;
