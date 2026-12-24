//! `world/state`'s `signals` (contract 0.149): the newest of each message, as it was said. What
//! its writer would no longer say is left out, by the time the writer itself gives it.
use pai_msgs::{
    Bodies, BodyNow, CallKind, CallVerdict, CameraPermit, ControlGesture, ControlIntent,
    ControlsState, FacesAged, HandHeld, HearingLine, HearingTurn, Light, MindState, MoodState,
    NameHeard, NameSaid, SaidAt, ScheduleDue, SlideSaid, StopAsked, StopBy, StopHeard, SuddenSound,
    TouchEvent, TouchState, TurnState, VoiceMute, WorldSignals,
};

/// The newest of each, and when those that run out were said.
#[derive(Debug, Default)]
pub struct Signals {
    now: WorldSignals,
    turn_at: u64,
    /// The last forget, or the voice gone or begun again: a line begun by then is told no more.
    lines_over_us: u64,
    slide_at: u64,
    held_at: u64,
    mood_at: u64,
    camera_at: u64,
    mind_at: u64,
    mute_at: u64,
    /// The line a stop was last told of: its verdict read again is no second stop.
    stopped_line: Option<String>,
    body_at: u64,
}

fn us(time: std::time::Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// How long what is on a topic holds, as its declaration says.
fn lasts(declaration: &pai_bus::Declaration) -> u64 {
    declaration
        .lifespan_ms
        .map_or(u64::MAX, |lasts| lasts.saturating_mul(1_000))
}

impl Signals {
    pub fn faces(&mut self, look: &FacesAged, at_us: u64) {
        self.now.faces = Some(SaidAt {
            at_us,
            it: look.clone(),
        });
    }

    pub fn bodies(&mut self, bodies: &Bodies, at_us: u64) {
        let surest = bodies
            .bodies
            .iter()
            .max_by(|a, b| a.score.total_cmp(&b.score));
        self.now.body = surest.map(|body| SaidAt {
            at_us,
            it: body.clone(),
        });
    }

    pub fn turn(&mut self, turn: &HearingTurn, at_us: u64) {
        self.now.turn = Some(turn.clone());
        self.turn_at = at_us;
    }

    /// A line still being said, as it is now, until it is final. An older one's final words can
    /// come once a newer one has begun: they leave that one as it is.
    pub fn line(&mut self, line: &HearingLine) {
        if !line.r#final {
            self.now.line = Some(line.clone()).filter(|line| line.start_us > self.lines_over_us);
        } else if self
            .now
            .line
            .as_ref()
            .is_some_and(|open| open.line == line.line)
        {
            self.now.line = None;
        }
    }

    /// Memory forgot at `at_us`, or the voice was gone or begun again then: the line begun before
    /// goes, however often it is said again.
    pub fn lines_over(&mut self, at_us: u64) {
        self.lines_over_us = self.lines_over_us.max(at_us);
        let line = self.now.line.take();
        self.now.line = line.filter(|line| line.start_us > self.lines_over_us);
    }

    pub fn name(&mut self, heard: &NameHeard, sure: bool, at_us: u64) {
        self.now.name = Some(NameSaid {
            began_us: at_us.saturating_sub(u64::from(heard.ago_ms) * 1_000),
            at_us,
            sure,
        });
    }

    pub fn verdict(&mut self, verdict: &CallVerdict) {
        // One settled repeats a stop told before it, which may have had no line's id yet.
        if verdict.kind == Some(CallKind::Stop) && !verdict.settled {
            let id = if verdict.line.is_empty() {
                format!("said-{}", verdict.at_us)
            } else {
                verdict.line.clone()
            };
            if self.stopped_line.as_ref() != Some(&id) {
                self.stopped_line = Some(id.clone());
                self.stop(id, StopBy::Said, verdict.at_us, verdict.at_us);
            }
        }
        self.now.verdict = Some(verdict.clone());
    }

    /// The newest asked for. The controls say their last press again with every message, so one
    /// that isn't newer changes nothing.
    fn stop(&mut self, id: String, by: StopBy, said_us: u64, at_us: u64) {
        let newer = |was: &StopAsked| at_us > was.at_us;
        if pai_msgs::is_id(&id) && self.now.stop.as_ref().is_none_or(newer) {
            self.now.stop = Some(StopAsked {
                id,
                by,
                said_us,
                at_us,
            });
        }
    }

    pub fn stop_heard(&mut self, heard: &StopHeard, at_us: u64) {
        self.now.stop_heard = Some(SaidAt { at_us, it: *heard });
    }

    pub fn controls(&mut self, state: &ControlsState, at_us: u64) {
        self.slide_at = at_us;
        self.now.slide = match &state.privacy {
            _ if state.no_privacy_slide => Some(SlideSaid::NotWired),
            None => None,
            Some(switch) => Some(match switch.muted {
                Some(true) => SlideSaid::Closed,
                Some(false) => SlideSaid::Open,
                None => SlideSaid::Fault,
            }),
        };
        let press = state.latest_stop.as_ref();
        if let Some(press) = press
            .filter(|press| state.enabled && press.enabled && press.intent == ControlIntent::Stop)
        {
            let at_us = press.stamp.at_us;
            let began_us = press.released_us.saturating_sub(press.duration_us);
            self.stop(format!("touch-{at_us}"), StopBy::Touch, began_us, at_us);
        }
    }

    pub fn touch(&mut self, touch: &TouchEvent) {
        self.now.touch = Some(touch.clone());
    }

    pub fn press(&mut self, press: &ControlGesture) {
        self.now.press = Some(press.clone());
    }

    pub fn held(&mut self, state: &TouchState, at_us: u64) {
        self.held_at = at_us;
        let held = state.sources.iter();
        // `held_us` is the controls' own word for a hand that counts: it lasts through the short gap a
        // hand on the head reads as let go, and ends once a push of the body spoiled the touch.
        let held = held.filter(|source| state.enabled && source.held_us.is_some());
        self.now.held = held
            .map(|source| HandHeld {
                source: source.source,
                name: source.name.clone(),
                contact_id: source.contact_id,
                began_us: source.began_us,
            })
            .collect();
    }

    pub fn sudden(&mut self, sound: &SuddenSound, at_us: u64) {
        self.now.sudden = Some(SaidAt { at_us, it: *sound });
    }

    pub fn due(&mut self, due: &ScheduleDue) {
        let oldest = due.oldest.as_ref();
        // How late it is by now is the reader's to work out: it is no change.
        self.now.due =
            oldest
                .filter(|_| due.enabled && due.ready)
                .map(|notice| pai_msgs::ScheduleNotice {
                    late_by_ms: None,
                    ..notice.clone()
                });
    }

    pub fn mood(&mut self, mood: &MoodState, at_us: u64) {
        self.mood_at = at_us;
        self.now.asleep = Some(mood.asleep);
        self.now.felt = mood.felt;
    }

    pub fn mute(&mut self, mute: &VoiceMute, at_us: u64) {
        self.mute_at = at_us;
        self.now.mute = Some(*mute);
    }

    pub fn camera(&mut self, permit: &CameraPermit, at_us: u64) {
        self.now.camera = permit.allowed;
        self.camera_at = at_us;
    }

    pub fn camera_gone(&mut self) {
        self.now.camera = false;
    }

    pub fn own_light(&mut self, light: &Light) {
        self.now.own_light = Some(light.clone());
    }

    pub fn body_now(&mut self, now: &BodyNow, at_us: u64) {
        self.now.sits_since_us = now.sits_since_us;
        self.body_at = at_us;
    }

    pub fn mind(&mut self, said: MindState, at_us: u64) {
        // Gone is this program's own word for a mind that says nothing.
        if said.check().is_ok() && said.why.as_deref() != Some(MindState::GONE) {
            self.mind_at = at_us;
            self.now.mind = Some(said);
        }
    }

    /// The signals that hold at `now_us`.
    pub fn at(&self, now_us: u64) -> WorldSignals {
        let holds = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        let mut now = self.now.clone();
        now.faces = now.faces.filter(|look| holds(look.at_us, crate::SEEN_US));
        now.body = now.body.filter(|body| holds(body.at_us, us(Bodies::LASTS)));
        now.turn = now.turn.filter(|turn| {
            turn.state == TurnState::Ended || holds(self.turn_at, us(HearingTurn::LASTS))
        });
        // A voice that is gone says no final line either: this one goes with its turn.
        let turn = now.turn.as_ref();
        now.line = now
            .line
            .filter(|line| turn.is_some_and(|turn| turn.line == line.line));
        let controls = holds(self.slide_at, lasts(&ControlsState::declaration()));
        now.slide = now.slide.filter(|_| controls);
        if !holds(self.held_at, lasts(&TouchState::declaration())) {
            now.held.clear();
        }
        let mood = holds(self.mood_at, pai_msgs::MOOD_STATE_TTL_US);
        now.asleep = now.asleep.filter(|_| mood);
        now.felt = now.felt.filter(|felt| mood && now_us < felt.until_us);
        let mute = holds(self.mute_at, lasts(&VoiceMute::declaration()));
        now.mute = now.mute.filter(|_| mute);
        now.camera &= holds(self.camera_at, us(CameraPermit::LIFESPAN));
        let body = holds(self.body_at, us(BodyNow::LASTS));
        now.sits_since_us = now.sits_since_us.filter(|_| body);
        // Gone from the moment its last word ran out, so that it is one state and not a new one at
        // every look.
        let gone_us = self.mind_at.saturating_add(us(MindState::LASTS));
        if now.mind.is_some() && now_us > gone_us {
            now.mind = Some(MindState::gone(gone_us));
        }
        now
    }
}
