//! `world/state`'s `signals` (contract 0.149): the newest of each message, as it was said. What
//! its writer would no longer say is left out, by the time the writer itself gives it.
use pai_msgs::{
    Activity, AtDesk, Bodies, BodyNow, CallOpen, CallVerdict, ControlGesture, ControlsState,
    DeskWork, FacesAged, GateHold, GateSenses, GateStop, HandHeld, HeadDown, HeadFelt, HeadPet,
    HearingLine, HearingTurn, HumanDoing, HumanDoingMore, HumanPosture, LastSeen, Light, MindState,
    NameHeard, NameSaid, PatNow, RoomActivity, SaidAt, ScheduleDue, SeenAtWork, SeenMore,
    SlideSaid, StoodUp, StopAsked, StopHeard, SuddenSound, TalkState, TouchEvent, TouchSource,
    TouchState, TurnState, VoiceMute, VoiceNow, WorldSignals, WorldTalk,
};

/// The newest of each, and when those that run out were said.
#[derive(Debug, Default)]
pub struct Signals {
    now: WorldSignals,
    due_at: u64,
    turn_at: u64,
    /// The last forget, or the voice gone or begun again: a line begun by then is told no more.
    lines_over_us: u64,
    slide_at: u64,
    held_at: u64,
    /// When a hand last let go of its head.
    head_left_us: Option<u64>,
    /// Whether the gate has the microphones open, a sleeping lamp's too while it is touched.
    ears: bool,
    camera_at: u64,
    hold_at: u64,
    open_at: u64,
    mind_at: u64,
    /// The talk's newest word, when it came, and since when it is about that line.
    talk: TalkState,
    talk_at: u64,
    talk_since: u64,
    /// The line the voice answers, since when, and when it last said so.
    voice: Option<(String, u64)>,
    voice_at: u64,
    /// Memory last forgot then: no words from before it are told.
    forgot_us: u64,
    mute_at: u64,
    body_at: u64,
    /// Whether a move of its own plays, and until when the last one did.
    moves: bool,
    moved_at: u64,
    desk_at: u64,
    /// The sitting's last count, in seconds.
    sat_s: u32,
    /// The newest sitting at the desk: when it began, and when they were last seen in it.
    sat: Option<(u64, u64)>,
    /// The last time they had their head down: since when, and when it was last seen so.
    down: Option<(u64, u64)>,
    /// When whoever sat there before that was last seen.
    sat_before_us: Option<u64>,
    /// When the eyes last began to tell of the desk: with their first word, or again after they had said nothing for
    /// longer than the look away that ends no sitting.
    desk_again_us: Option<u64>,
    /// The same as this sitting began: a gap in the middle of it says nothing of the time before.
    gap_before_us: Option<u64>,
    /// What the one at the desk was last seen doing, and when that was said.
    last_seen: Option<(u64, LastSeen)>,
    seen_more: Option<(u64, SeenMore)>,
    /// How often they were seen celebrating in this sitting, as last said.
    celebrated: Option<u32>,
    posture: Option<(u64, HumanPosture)>,
    /// When today began.
    today_us: Option<u64>,
    pat_at: u64,
}

pub(crate) fn us(time: std::time::Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// How long what is on a topic holds, as its declaration says.
fn lasts(declaration: &pai_bus::Declaration) -> u64 {
    declaration
        .lifespan_ms
        .map_or(u64::MAX, |lasts| lasts.saturating_mul(1_000))
}

/// When something was seen that is told as `ago_s` at `at_us`. A count that goes on is of the same time
/// as it `was`, though it is told in whole seconds.
fn seen_at(ago_s: u32, was: Option<u64>, at_us: u64) -> u64 {
    let at = at_us.saturating_sub(u64::from(ago_s) * 1_000_000);
    was.filter(|was| at.abs_diff(*was) <= 1_000_000)
        .unwrap_or(at)
}

impl Signals {
    /// The eyes' newest look, with who is somebody in it (`World::look`).
    pub fn faces(&mut self, look: FacesAged, at_us: u64) {
        self.now.faces = Some(SaidAt { at_us, it: look });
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

    /// The newest line has ended, and the hearing still owes whether it had words.
    pub fn owes_words(&self) -> bool {
        let turn = self.now.turn.as_ref();
        turn.is_some_and(|turn| turn.state == TurnState::Ended && turn.words.is_none())
    }

    /// The hearing is gone: what it owed never comes, and nobody waits for it.
    pub fn hearing_gone(&mut self) {
        if self.owes_words() {
            self.now.turn = None;
        }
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

    /// The line somebody is saying now, since when, and when they paused, if they do: none once its turn
    /// has ended.
    pub fn being_said(&self) -> Option<(String, u64, Option<u64>)> {
        let line = self.now.line.as_ref()?;
        let turn = self.now.turn.as_ref().filter(|turn| turn.line == line.line);
        let state = turn.map(|turn| turn.state);
        let paused_us = turn.map(|turn| turn.since_us);
        let paused_us = paused_us.filter(|_| state == Some(TurnState::Pausing));
        (state != Some(TurnState::Ended)).then(|| (line.line.clone(), line.start_us, paused_us))
    }

    /// Memory forgot at `at_us`, or the voice was gone or begun again then: the line begun before
    /// goes, however often it is said again.
    pub fn lines_over(&mut self, at_us: u64) {
        self.lines_over_us = self.lines_over_us.max(at_us);
        let line = self.now.line.take();
        self.now.line = line.filter(|line| line.start_us > self.lines_over_us);
    }

    /// The voice is gone or began again: a line it hadn't told whole never comes.
    pub fn voice_gone(&mut self) {
        self.now.turn = None;
    }

    pub fn name(&mut self, heard: &NameHeard, at_us: u64) {
        self.now.name = Some(NameSaid {
            hearing: heard.hearing,
            began_us: heard.began_us(at_us),
            at_us,
            // Whole percents reached: 0.9 is 90, and 0.899 isn't yet.
            sure_percent: (heard.score.clamp(0.0, 1.0) * 100.0 + 0.001) as u8,
            rising: heard.rising,
        });
    }

    pub fn opens(&mut self, said: &CallOpen, at_us: u64) {
        (self.now.open, self.open_at) = (said.open, at_us);
    }

    /// The newest one stays: one of the time this program was gone may come behind it (`world/missed`).
    pub fn verdict(&mut self, verdict: &CallVerdict) {
        let newest = self.now.verdict.as_ref();
        if newest.is_none_or(|newest| newest.at_us <= verdict.at_us) {
            self.now.verdict = Some(verdict.clone());
        }
    }

    /// Whether nothing else was judged since `line`.
    pub fn judged_last(&self, line: &str) -> bool {
        (self.now.verdict.as_ref()).is_some_and(|verdict| verdict.line == line)
    }

    /// The gate's stop, however a person asked it: by a word, the button, or a hand on the head while
    /// the lamp speaks. The gate alone knows which of these is one.
    pub fn stopped(&mut self, stop: &GateStop) {
        self.now.stop = Some(StopAsked {
            id: stop.id.clone(),
            by: stop.by,
            said_us: stop.said(),
            at_us: stop.at_us,
        });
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
    }

    pub fn touch(&mut self, touch: &TouchEvent, at_us: u64) {
        self.now.touch = Some(touch.clone());
        // One so short that no state had it: the head has been free only since it left.
        if touch.enabled
            && touch.source == TouchSource::Head
            && let Some(head) = &mut self.now.head
            && head.hand == Some(false)
        {
            head.since_us = Some(at_us);
            self.head_left_us = Some(at_us);
        }
    }

    pub fn press(&mut self, press: &ControlGesture) {
        self.now.press = Some(press.clone());
    }

    /// Told back: what lies on it now, in the places it feels a hand.
    pub fn held(&mut self, state: &TouchState, at_us: u64) -> Vec<(TouchSource, Option<u64>)> {
        let heard = at_us.saturating_sub(self.held_at) <= lasts(&TouchState::declaration());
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
        let pads = (state.sources.iter()).find(|source| source.source == TouchSource::Head);
        let pads = pads.filter(|pads| state.enabled && pads.ready && pads.armed);
        // Pressed, and no hand that counts: the body pushed its head against something.
        let hand = pads.and_then(|pads| match (pads.held_us, pads.active) {
            (Some(_), _) => Some(true),
            (None, Some(false)) => Some(false),
            (None, _) => None,
        });
        // After a silence nobody knows who was there meanwhile: the time begins anew.
        if !heard || self.now.head.is_none_or(|head| head.hand != hand) {
            let was = self.now.head.and_then(|head| head.hand);
            if heard && was == Some(true) && hand == Some(false) {
                self.head_left_us = Some(at_us);
            }
            self.now.head = Some(HeadFelt {
                hand,
                since_us: hand.map(|_| at_us),
                left_us: None,
            });
        }
        let lies = self.now.held.iter();
        lies.map(|hand| (hand.source, hand.contact_id)).collect()
    }

    pub fn sudden(&mut self, sound: &SuddenSound, at_us: u64) {
        self.now.sudden = Some(SaidAt { at_us, it: *sound });
    }

    pub fn due(&mut self, due: &ScheduleDue, at_us: u64) {
        self.due_at = at_us;
        self.now.schedule = Some(pai_msgs::ScheduleStands::of(due));
        if due.enabled && due.ready {
            self.now.told.clone_from(&due.told);
        } else {
            self.now.told.clear();
        }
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

    pub fn mute(&mut self, mute: &VoiceMute, at_us: u64) {
        self.mute_at = at_us;
        self.now.mute = Some(*mute);
    }

    /// The gate's word of a "wait" said to the lamp.
    pub fn hold(&mut self, hold: &GateHold, at_us: u64) {
        self.hold_at = at_us;
        self.now.told_to_wait.clone_from(&hold.told_to_wait);
    }

    pub(crate) fn gate_open(&self, now: u64) -> bool {
        self.now.camera && now.saturating_sub(self.camera_at) <= us(GateSenses::LASTS)
    }

    /// The gate's word: whether the lamp's senses, so its camera too, may be open.
    pub fn camera(&mut self, senses: &GateSenses, at_us: u64) {
        use pai_msgs::{EyesShut, EyesShutBy};
        let valid = senses.check().is_ok();
        let fresh = at_us.saturating_sub(self.camera_at) <= us(GateSenses::LASTS);
        let was_open = fresh && self.now.camera;
        self.now.camera = valid && senses.may_see();
        self.ears = valid && senses.open;
        let why = match (valid && !senses.open, senses.why.as_deref()) {
            (true, Some("slide")) => Some(EyesShutBy::Slide),
            (true, Some("muted")) => Some(EyesShutBy::Mute),
            _ => None,
        };
        self.now.eyes_shut = why.map(|why| {
            self.now
                .eyes_shut
                .filter(|held| fresh && held.why == why)
                .unwrap_or(EyesShut {
                    why,
                    since_us: was_open.then_some(at_us),
                })
        });
        self.camera_at = at_us;
    }

    pub fn camera_gone(&mut self) {
        self.now.camera = false;
        self.ears = false;
        self.now.eyes_shut = None;
    }

    pub fn own_light(&mut self, light: &Light) {
        self.now.own_light = Some(light.clone());
    }

    pub fn body_now(&mut self, now: &BodyNow, at_us: u64) {
        self.now.sits_since_us = now.sits_since_us;
        self.now.arm_seat = now.arm_seat;
        self.body_at = at_us;
        self.moves = now.ask.is_some() || now.reflex.is_some() || now.other;
        // At rest since then: also where the move itself was never told here.
        self.moved_at = if self.moves {
            at_us
        } else {
            now.since_us.min(at_us)
        };
    }

    /// When the lamp's own head moved last, as far as the body has told: now, while it moves.
    pub fn moved_us(&self, now_us: u64) -> u64 {
        let moves = self.moves && now_us.saturating_sub(self.body_at) <= us(BodyNow::LASTS);
        if moves { now_us } else { self.moved_at }
    }

    pub fn desk(&mut self, seen: &RoomActivity, at_us: u64) {
        let still = at_us.saturating_sub(self.desk_at) <= us(RoomActivity::LASTS);
        let was = self.now.desk.filter(|_| still);
        let gap_us = u64::from(RoomActivity::SITTING_GAP_S) * 1_000_000;
        // Their first word ends a gap too: until then nobody knows that they looked.
        if self.desk_at == 0 || at_us.saturating_sub(self.desk_at) > gap_us {
            self.desk_again_us = Some(at_us);
        }
        self.desk_at = at_us;
        // The eyes count in whole seconds: the first count stands, so that one state is no change.
        let began = |count_s: u32| at_us.saturating_sub(u64::from(count_s) * 1_000_000);
        // A count that went back is another sitting's.
        let same_sitting = std::mem::replace(&mut self.sat_s, seen.sitting_s) <= seen.sitting_s;
        let sits = seen.state != Activity::Away;
        let sitting_since_us = sits.then(|| {
            was.filter(|_| same_sitting)
                .and_then(|was| was.sitting_since_us)
                .unwrap_or(began(seen.sitting_s))
        });
        if let Some(since) = sitting_since_us {
            // One that began after the last was seen to its end is another. An empty chair ends none
            // yet: the eyes forgive a short look away.
            if self.sat.is_none_or(|(_, until)| since > until) {
                self.sat_before_us = self.sat.map(|(_, until)| until);
                self.gap_before_us = self.desk_again_us;
                self.doing_gone();
            }
            self.sat = Some((since, at_us));
        }
        let since_us = was
            .filter(|was| was.state == seen.state)
            .map_or(began(seen.for_s), |was| was.since_us);
        let down = seen.state == Activity::HeadDown;
        if down {
            // A glance up ends it no more than a look away ends the sitting: counted to when it went
            // down again, as the eyes may be quiet for a while since.
            let gap_us = u64::from(RoomActivity::SITTING_GAP_S) * 1_000_000;
            let goes_on = self
                .down
                .filter(|(_, until)| since_us.saturating_sub(*until) <= gap_us);
            self.down = Some((goes_on.map_or(since_us, |(since, _)| since), at_us));
        }
        let this_sitting = |since: u64| sitting_since_us.is_some_and(|sat| since >= sat);
        self.now.desk = Some(AtDesk {
            state: seen.state,
            baseline: seen.baseline,
            since_us,
            sitting_since_us,
            sat_until_us: match sits {
                true => self.sat_before_us,
                false => self.sat.map(|(_, until)| until),
            },
            left_by: seen.left_by.filter(|_| !sits),
            unwatched: false,
            first_today: None,
            last_seen: None,
            seen_more: None,
            posture: None,
            head_down: (self.down.filter(|(since, _)| this_sitting(*since))).map(
                |(since_us, until_us)| HeadDown {
                    since_us,
                    until_us: (!down).then_some(until_us),
                },
            ),
        });
    }

    /// `humans/doing`: when the one at the desk was last seen drinking, eating and on a break.
    pub fn doing(&mut self, doing: &HumanDoing, at_us: u64) {
        // Until a picture was read in this count nobody knows of any: what was seen before it is over.
        let Some(seen) = doing.seen else {
            self.last_seen = None;
            return;
        };
        let was = self.last_seen.map(|(_, was)| was);
        let when = |seen: bool, ago_s, was| seen.then(|| seen_at(ago_s, was, at_us));
        let now = LastSeen {
            since_us: seen_at(seen.looked_s, was.map(|was| was.since_us), at_us),
            watched_s: seen.watched_s,
            drank_us: when(
                seen.drank,
                doing.drank_s_ago,
                was.and_then(|was| was.drank_us),
            ),
            ate_us: when(seen.ate, doing.ate_s_ago, was.and_then(|was| was.ate_us)),
            break_us: when(
                seen.broke,
                doing.break_s_ago,
                was.and_then(|was| was.break_us),
            ),
        };
        self.last_seen = Some((at_us, now));
    }

    /// `humans/doing_more`: the same for a yawn, a stretch, celebrating and work at the desk.
    pub fn doing_more(&mut self, doing: &HumanDoingMore, at_us: u64) {
        let was = self.seen_more.map(|(_, was)| was).unwrap_or_default();
        let when = |times: u32, ago_s: u32, was| (times > 0).then(|| seen_at(ago_s, was, at_us));
        // Only how often is said of that one: it was just now when the count goes up.
        let before = self.celebrated.replace(doing.celebrate_seen);
        let again = before.is_some_and(|before| doing.celebrate_seen > before);
        let worked = (doing.desk_work != DeskWork::Nothing).then(|| SeenAtWork {
            what: doing.desk_work,
            last_us: seen_at(
                doing.desk_work_s_ago,
                was.work.map(|was| was.last_us),
                at_us,
            ),
            for_s: doing.desk_s,
        });
        let now = SeenMore {
            yawned_us: when(doing.yawn_seen, doing.yawn_s_ago, was.yawned_us),
            stretched_us: when(doing.stretch_seen, doing.stretch_s_ago, was.stretched_us),
            celebrated_us: again.then_some(at_us).or(was.celebrated_us),
            work: worked,
            drank_times: doing.drank_seen,
            ate_times: doing.ate_seen,
        };
        self.seen_more = Some((at_us, now));
    }

    /// `humans/posture`: how they have sat over the window it names.
    pub fn posture(&mut self, posture: &HumanPosture, at_us: u64) {
        self.posture = Some((at_us, *posture));
    }

    /// The owner's yes to seen activity is gone, or memory forgot: nothing of it is kept.
    pub fn doing_gone(&mut self) {
        self.last_seen = None;
        self.seen_more = None;
        self.celebrated = None;
        self.posture = None;
    }

    /// When today began, by the lamp's own zone.
    pub fn today(&mut self, began_us: u64) {
        self.today_us = Some(began_us);
    }

    pub fn stood_up(&mut self, stood: &StoodUp, at_us: u64) {
        self.now.stood_up = Some(SaidAt { at_us, it: *stood });
    }

    pub fn pat(&mut self, pet: &HeadPet, at_us: u64) {
        self.pat_at = at_us;
        // The pads' own state counts no hand that pats, so it can't say that this one left.
        if pet.enabled && pet.ended {
            self.head_left_us = Some(at_us);
        }
        self.now.pat = (pet.enabled && !pet.ended).then_some(PatNow {
            contact_id: pet.contact_id,
            began_us: pet.began_us,
            resting: pet.resting,
        });
    }

    pub fn mind(&mut self, said: MindState, at_us: u64) {
        // Gone is this program's own word for a mind that says nothing.
        if said.check().is_ok() && said.why.as_deref() != Some(MindState::GONE) {
            self.mind_at = at_us;
            self.now.mind = Some(said);
        }
    }

    pub fn talk(&mut self, said: TalkState, at_us: u64) {
        if said.check().is_ok() {
            if said.answers != self.talk.answers {
                self.talk_since = at_us;
            }
            (self.talk, self.talk_at) = (said, at_us);
        }
    }

    /// The line the voice answers now, or nobody's.
    pub fn answers(&mut self, now: &VoiceNow, at_us: u64) {
        if now.check().is_err() {
            return;
        }
        let lapsed = at_us.saturating_sub(self.voice_at) > us(VoiceNow::GOOD_FOR);
        let was = self.voice.take().filter(|_| !lapsed);
        self.voice_at = at_us;
        self.now.voice = Some(now.clone());
        self.voice = (now.answers.as_ref()).map(|line| {
            was.filter(|was| was.0 == *line)
                .unwrap_or((line.clone(), at_us))
        });
    }

    /// Whether the talk says anything at `now_us`, as it does each second from its start.
    pub(crate) fn talk_is_there(&self, now_us: u64) -> bool {
        self.talk_at > 0 && now_us.saturating_sub(self.talk_at) <= us(TalkState::LASTS)
    }

    /// The line being answered at `now_us`: the talk's while it is at it, else the voice's.
    fn talk_at(&self, now_us: u64) -> Option<WorldTalk> {
        let holds = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        let talk = holds(self.talk_at, us(TalkState::LASTS)).then_some(&self.talk);
        let voice = (self.voice.as_ref()).filter(|_| holds(self.voice_at, us(VoiceNow::GOOD_FOR)));
        let at_it = talk.filter(|talk| talk.at_it);
        let line = (at_it.and_then(|talk| talk.answers.clone()))
            .or_else(|| voice.map(|(line, _)| line.clone()))?;
        let words = talk.filter(|talk| talk.answers.as_ref() == Some(&line));
        let since = (voice.filter(|voice| voice.0 == line).map(|voice| voice.1))
            .into_iter()
            .chain(words.map(|_| self.talk_since));
        let since_us = since.min()?;
        // What was told from before a forget may say what was forgotten, and so may the rest of it.
        let words = words.filter(|talk| self.knows(talk.forgot_us));
        Some(WorldTalk {
            line,
            since_us,
            said: words.map(|talk| talk.said.clone()).unwrap_or_default(),
            withheld: words.and_then(|talk| talk.withheld),
            forgot_us: words.and_then(|talk| talk.forgot_us),
        })
    }

    /// What was written from facts that know of the forget at `forgot_us` knows of the last one.
    fn knows(&self, forgot_us: Option<u64>) -> bool {
        forgot_us.unwrap_or(0) >= self.forgot_us
    }

    /// Memory told of a forget at `at_us`: what the thinking noticed and the talk said goes, unless it
    /// says that it knows of it.
    pub fn forget(&mut self, at_us: u64) {
        self.forgot_us = self.forgot_us.max(at_us);
    }

    /// What an earlier start had of what is said once and never again: each goes on until there is a newer one.
    pub fn take_up(&mut self, left: WorldSignals) {
        self.now.name = left.name;
        self.now.stop = left.stop;
        self.now.stop_heard = left.stop_heard;
        self.now.touch = left.touch;
        self.now.press = left.press;
        self.now.sudden = left.sudden;
        self.now.stood_up = left.stood_up;
    }

    /// The signals that hold at `now_us`, by a pai-world that began at `begun_us`.
    pub fn at(&self, now_us: u64, begun_us: u64) -> WorldSignals {
        let holds = |at: u64, within: u64| now_us.saturating_sub(at) <= within;
        let mut now = self.now.clone();
        if !holds(self.due_at, lasts(&ScheduleDue::declaration())) {
            now.due = None;
            now.told.clear();
            now.schedule = None;
        }
        now.voice
            .take_if(|_| !holds(self.voice_at, us(VoiceNow::GOOD_FOR)));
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
            now.head = Some(HeadFelt::default());
        }
        let mute = holds(self.mute_at, lasts(&VoiceMute::declaration()));
        now.mute = now.mute.filter(|_| mute);
        let open = holds(self.open_at, us(CallOpen::LASTS));
        // The mind's word is that a line begun now is for the lamp. If the gate has its microphone shut, nobody hears that line,
        // and no light may say so: asleep and muted by a computer, or with the slide closed.
        let ears = self.ears && holds(self.camera_at, us(GateSenses::LASTS));
        now.open = now.open.filter(|ear| open && ears && now_us < ear.until_us);
        now.told_to_wait
            .take_if(|_| !holds(self.hold_at, us(GateHold::LASTS)));
        if !holds(self.camera_at, us(GateSenses::LASTS)) {
            now.camera = false;
            now.eyes_shut = None;
        }
        let body = holds(self.body_at, us(BodyNow::LASTS));
        now.sits_since_us = now.sits_since_us.filter(|_| body);
        now.arm_seat = now.arm_seat.filter(|_| body);
        let desk = holds(self.desk_at, us(RoomActivity::LASTS));
        now.desk = now.desk.filter(|_| desk);
        if let Some(desk) = now.desk.as_mut()
            && let Some(since) = desk.sitting_since_us
        {
            // Who sat there before the lamp looked, nobody knows.
            let before = desk.sat_until_us.unwrap_or(begun_us);
            desk.first_today = self.today_us.and_then(|today| match desk.sat_until_us {
                None if begun_us >= today => None,
                _ => Some(before < today && since >= today),
            });
            // Of a chair nobody was seen in, it is today that is told.
            let of = desk.sat_until_us.or(self.today_us).unwrap_or(begun_us);
            desk.unwatched = self.gap_before_us.is_some_and(|again| again > of);
            desk.last_seen = (self.last_seen)
                .filter(|(at, _)| holds(*at, us(HumanDoing::LASTS)))
                .map(|(_, seen)| seen);
            desk.seen_more = (self.seen_more)
                .filter(|(at, _)| holds(*at, us(HumanDoingMore::LASTS)))
                .map(|(_, seen)| seen);
            desk.posture = (self.posture)
                .filter(|(at, _)| holds(*at, us(HumanPosture::LASTS)))
                .map(|(_, posture)| posture);
        }
        now.stood_up = now
            .stood_up
            .filter(|stood| holds(stood.at_us, us(StoodUp::LASTS)));
        let pat = holds(self.pat_at, lasts(&HeadPet::declaration()));
        now.pat = now.pat.filter(|_| pat);
        // A hand that pats counts towards no sleep, so the pads' own state has none (`held`): it is
        // there all the same, from when it came.
        if let Some(pat) = now.pat {
            now.head = Some(HeadFelt {
                hand: Some(true),
                since_us: Some(pat.began_us),
                left_us: None,
            });
        }
        if let Some(head) = &mut now.head
            && head.hand == Some(false)
        {
            head.left_us = self.head_left_us;
        }
        // Gone from the moment its last word ran out, so that it is one state and not a new one at
        // every look. One never heard is given as long from the start, and isn't known till then.
        let since_us = now.mind.as_ref().map_or(begun_us, |_| self.mind_at);
        let gone_us = since_us.saturating_add(us(MindState::LASTS));
        if now_us > gone_us {
            now.mind = Some(MindState::gone(gone_us));
        }
        if let Some(mind) = &mut now.mind {
            let after = |at_us: u64| at_us > self.forgot_us;
            mind.aware.take_if(|aware| !self.knows(aware.forgot_us));
            mind.saw.take_if(|saw| !self.knows(saw.forgot_us));
            (mind.people).take_if(|people| !self.knows(people.forgot_us));
            (mind.chose).retain(|why| self.knows(why.notice.forgot_us));
            mind.withheld.take_if(|told| !after(told.at_us));
        }
        now.talk = self.talk_at(now_us);
        if holds(self.talk_at, us(TalkState::LASTS)) {
            now.looking.clone_from(&self.talk.looking);
            // Words from before a forget go at once, not only as the talk lets go of the look.
            for look in &mut now.looking {
                if look.since_us <= self.forgot_us {
                    look.what.clear();
                }
            }
            now.waits_for.clone_from(&self.talk.waits_for);
            now.keeps.clone_from(&self.talk.keeps);
            now.rang = self.talk.rang;
        }
        // The talk's last word of it stands until it says another, or the time is over: a mind that begins
        // again goes on with it, and until then nobody has said that they are well.
        let in_need = self.talk.in_need_us;
        now.in_need_us = in_need.filter(|said_us| pai_care::still_in_need(*said_us, now_us));
        now
    }
}

#[cfg(test)]
mod schedule_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_due_timer_becomes_a_deed_then_goes_with_the_schedule() {
        let words = json!({"kind":"timer", "text":"eggs"});
        let mut state: ScheduleDue = serde_json::from_value(json!({
            "stamp":{"clock_id":"test-boot","at_us":100,"sequence":1},
            "store_id":"a".repeat(32),"revision":2,"enabled":true,"ready":true,
            "pending":1,"waiting_for_clock":0,
            "oldest":{"id":1,"delivery":1,"late":false,"due_unix_ms":1000,"words":words}
        }))
        .unwrap();
        let mut signals = Signals::default();
        signals.due(&state, 100);
        let first = signals.at(110, 0);
        assert_eq!(first.due, state.oldest);
        assert!(first.told.is_empty());
        state.oldest = None;
        state.pending = 0;
        state.told = serde_json::from_value(json!([{
            "id":1,"delivery":1,"words":words,"said_unix_ms":2000
        }]))
        .unwrap();
        signals.due(&state, 200);
        signals.due(&state, 300);
        let after = signals.at(310, 0);
        assert!(after.due.is_none());
        assert_eq!(after.told, state.told);
        assert!(signals.at(4_000_000, 0).told.is_empty());
        state.ready = false;
        signals.due(&state, 4_000_001);
        assert!(signals.at(4_000_002, 0).told.is_empty());
    }
}
