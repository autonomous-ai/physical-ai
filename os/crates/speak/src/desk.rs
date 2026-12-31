//! What is asked of the voice, one ask at a time: which sounds, which waits, and how each ends.
//!
//! It weighs nothing. `pai-act` gives the voice's turn, the gate says what is held, and a person's
//! stop comes from the gate too. Each ask that is taken ends exactly once, and its end names who
//! ended it. No clock of its own: whoever holds it says what time it is.
use crate::talk::{How, Refused, Talk};
use pai_msgs::{
    ActFor, CallKind, CallPause, CallVerdict, GateHold, GateMaySay, GateStop, HearingTurn,
    LineSource, MindCause, MindDecision, Output, Ring, RobotOutcome, SaidLine, SpeakerPlayed,
    StopBy, TalkPiece, TurnState, Voice, VoiceNow, VoiceSaying, Went,
};

/// Who asks, and what for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    /// The ask's own name: its outcome is told under it.
    pub id: String,
    pub cause: Option<String>,
    /// Who asks, as its claim names it.
    pub source: Option<String>,
    /// Whose it is: a hold holds the lamp's own alone.
    pub whose: ActFor,
    pub asked_us: u64,
    /// Heard by then or not at all.
    pub by_us: u64,
    /// While another sounds it waits, for as long as `by_us` leaves it. Without, it is refused.
    pub waits: bool,
    /// The lamp's own remark: nobody asked for it, and it is for this moment.
    pub own: bool,
    /// The mind's, and no answer to a line: a remark, or what is due or was looked up.
    pub answers_nobody: bool,
    /// What `voice/line` tells of it; nothing of a recording. A talk's words come as it ends.
    pub line: Option<SaidLine>,
    /// Local echo rejection needs the words. The call judge must not quote them.
    pub private_read: bool,
    /// Another of the lamp's voices than the one it speaks in, by name: heard before it is chosen.
    pub voice: Option<String>,
    /// Its asker says that it is a sound beside something else, an act's own: any words end it.
    pub gives_way: bool,
    /// Heard on a sleeping lamp too: what a person set to sound at its time, or a warning.
    pub rings: bool,
    /// The ring before its words, as its asker named it.
    pub ring: Option<Ring>,
    /// A warning: somebody may be hurt. It waits for nobody, neither for people who talk nor for the lamp's own words.
    pub warns: bool,
    /// A remark that its asker has judged may be said beside people who talk to each other: a hello to whoever has just come.
    pub beside_talk: bool,
    /// Granted a turn between sentences by the actor or owed to somebody by the mind.
    pub between: bool,
    /// Not for a sound of the lamp's own with no words: a hand that comes while it sounds stops nothing.
    pub speech: bool,
}

impl Ask {
    /// Which remark of the lamp's own it is a part of, by its cause: nobody waits for that, and it neither warns nor rings.
    fn remark(&self) -> Option<&String> {
        let remark = self.own && !self.warns && !self.rings;
        remark.then(|| self.cause.as_ref().unwrap_or(&self.id))
    }

    /// No record may have the talk's words from this piece on: the line says so itself, once it is told.
    fn withholds(&mut self, piece: &TalkPiece) {
        if let Some(line) = &mut self.line {
            line.withheld = line.withheld.or(piece.withheld);
        }
    }

    /// Whether its words are the mind's, to somebody.
    fn answers(&self) -> bool {
        self.line.as_ref().is_some_and(of_a_talk)
    }
}

/// How an ask ended, in `act/progress`'s words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub ask: Ask,
    pub outcome: Went,
    pub why: Option<&'static str>,
    pub by: Option<String>,
    pub heard: u32,
    /// Something goes with its phrases, so their end is told too.
    pub marked: bool,
}

/// What there is to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tell {
    /// The first of it was heard.
    Begun { ask: Box<Ask>, at_us: u64 },
    /// A marked phrase of the speech `of` ([`Ask::speech`]) begins to sound.
    Phrase {
        of: String,
        mark: String,
        at_us: u64,
    },
    /// What a piece of it says, and where it lies in its sound.
    Saying(VoiceSaying),
    /// It is over; so are its phrases, if it had any.
    Over(Box<Outcome>),
}

#[derive(Debug)]
struct Saying {
    ask: Ask,
    /// How long after it was asked it was to begin at the latest ([`Ask::by_us`]).
    within_us: u64,
    /// The name its later pieces come under.
    talk: String,
    words: Talk,
    /// When its first sound was heard.
    begun: Option<u64>,
    /// The lines that somebody began since then: a word in one of them is said by somebody who could hear it.
    over_it: Vec<String>,
    /// Who ended it, once somebody has.
    ended_by: Option<(&'static str, Option<String>)>,
    /// `pai-act` went before its last words had come: it is over once those that came were said. Whoever ends it
    /// before that ended it.
    act_gone: bool,
    /// Somebody said words while it stood still in the middle of its own.
    spoken_over: bool,
    /// It answers somebody in need (contract 0.566): nothing that rings comes in between.
    care: bool,
}

/// A line said to the lamp whose answer nobody has heard yet.
#[derive(Debug)]
struct Owed {
    line: String,
    /// Whether it is known for good that it was said to the lamp.
    settled: bool,
    /// When the line ended, once that is known.
    ended_us: Option<u64>,
    /// It is of a care turn (contract 0.566), whoever it was said to: nothing that rings goes before its answer.
    care: bool,
}

/// A remark of the lamp's own that was begun. It may come in more asks than one, all with the same cause.
#[derive(Debug)]
struct Remark {
    cause: String,
    /// The lines that somebody began since.
    over_it: Vec<String>,
    /// Its moment is over: nothing more of it is said.
    over: bool,
}

/// Lines the desk keeps of those that are over, and of those that leave an answer alone: more than are said while one is
/// under way.
const LEAVES_KEPT: usize = 32;

/// Whether `line`, which is over, leaves what `saying` answers alone.
fn left_alone(leaves: &[(String, String)], line: &str, saying: &Saying) -> bool {
    (leaves.iter()).any(|(newer, stays)| newer == line && saying.answers(stays))
}

#[derive(Debug, Default)]
pub struct Desk {
    /// The first sounds, or begins to; the others wait.
    asks: Vec<Saying>,
    hold: Option<GateHold>,
    /// What the gate said last of what may be said. It stands until the gate says otherwise: one that isn't there takes
    /// back no mute, and has muted nobody.
    may_say: Option<GateMaySay>,
    /// Where the line is that somebody is saying; none if nobody talks.
    talks: Option<HearingTurn>,
    /// The line that was begun last.
    newest: Option<String>,
    /// The one begun before it, other than a voice's that isn't the caller's.
    before: Option<String>,
    /// The lines of a voice that isn't the one who asked: it was speaking already before that, or is known to be another's.
    /// An answer waits for none of them, however many it says before the first is judged.
    goes_on: Vec<String>,
    /// The line whose words so far are said to somebody else, or by a radio, as the mind has it: nor for that.
    to_others: Option<String>,
    /// The line that was read up to a pause and had no word, until it has one: a chair, a cough. Nor for that.
    wordless: Option<String>,
    /// The lines of which it isn't known yet whether anything was said, and to whom.
    unsettled: Vec<String>,
    /// The line read with no word while the gate holds for a word that may be a stop (`maybe_stop`): what stands still
    /// for it waits on until the mind's verdict on it, or until the gate holds for that word no longer. Not `wordless`
    /// before that.
    may_have_stopped: Option<String>,
    /// Lines that are over, each with the older one whose answer it leaves alone, as the mind says: the newest last.
    leaves: Vec<(String, String)>,
    /// The lines that are over and when each ended, as the ear says: the newest last. A verdict that isn't settled doesn't
    /// tell it, and which of two lines is the newer one goes by that.
    ends: Vec<(String, u64)>,
    /// No mind is there to say to whom a line was said.
    nobody_judges: bool,
    /// The minds there are, each by its own start.
    minds: Vec<String>,
    /// Of the unsettled lines those that were over before the mind there is now began: it hasn't heard them, so nothing waits for
    /// its word. Should it come all the same, it counts.
    unheard: Vec<String>,
    /// The newest line said to the lamp whose answer nobody has heard yet, and whether that is for good.
    owed: Option<Owed>,
    /// The lines whose answer is over, or that get none: the newest last. The verdict of a care turn may come only then, as such
    /// words are answered at once: nothing is owed any more.
    answered: Vec<String>,
    /// The line whose answer the mind has begun to give, as it says itself, until that one is over or it begins another.
    given: Option<String>,
    /// The last remark of its own that was heard.
    remark: Option<Remark>,
    /// The lines in which somebody called the lamp, as it stands, and of which it isn't settled yet. More than one, where a
    /// line was parted: `owed` keeps the newest alone.
    called: Vec<String>,
    /// It hears by the ReSpeaker Lite (#13224, as #12837 on the second route): the chip takes the lamp's own voice out,
    /// so what is left of it reads as a person. A line begun over its voice doesn't make it stand still until a word.
    lite: bool,
    /// The lines that may be what is left of its own voice, on any lamp (`hearing/turn`'s `faint`, contract 0.616): they don't
    /// make it stand still until a word either. The newest last.
    faint: Vec<String>,
    /// The lines in which a word was heard: the newest last.
    worded: Vec<String>,
    tell: Vec<Tell>,
}

/// Whether its words are the mind's, written while they are said.
pub fn of_a_talk(line: &SaidLine) -> bool {
    line.source == LineSource::Reply
}

/// The gate as an outcome names it.
const GATE: &str = "pai-gate";
/// Why a talk is over whose rest nobody can bring ([`Desk::act_gone`]), as `pai-body` says it of a move.
const ACT_GONE: &str = "act_gone";
/// A person, as an outcome names them.
const PERSON: &str = "person";
/// Why a remark had no moment, as `pai-act` and the mind say it of one they kept back themselves.
const OTHERS_TALK: &str = "others_are_talking";

/// Why words end that a person stopped so.
fn why_stopped(by: StopBy) -> &'static str {
    match by {
        StopBy::Said => RobotOutcome::STOPPED,
        StopBy::Touch => RobotOutcome::TOUCHED,
        // They may want the rest: `pai-mind` keeps it.
        StopBy::Wait => "user_interrupted",
    }
}

/// The line a stop was said in, as the gate names it; none of a press, or of a word that no mind judged.
fn line_of(stop: &GateStop) -> Option<&str> {
    let line = stop.id.strip_prefix("wait-").unwrap_or(&stop.id);
    let no_line =
        stop.by == StopBy::Touch || ["heard-", "said-"].iter().any(|no| line.starts_with(no));
    (!no_line).then_some(line)
}

impl Desk {
    /// A desk for a lamp that hears by the ReSpeaker Lite (`lite`).
    pub fn on_a_lite() -> Self {
        Self {
            lite: true,
            ..Self::default()
        }
    }

    /// The first of an ask's words. Refused, nothing is told of it: its asker has the answer.
    pub fn ask(&mut self, ask: Ask, piece: TalkPiece) -> Result<(), &'static str> {
        if self.has(&ask) {
            return Ok(());
        }
        let answers: Vec<String> = ask.lines().map(str::to_owned).collect();
        let taken = self.takes_words(ask, piece);
        if taken.is_err() {
            self.no_longer_owed(|line| answers.iter().any(|one| one == line));
        }
        taken
    }

    fn takes_words(&mut self, mut ask: Ask, piece: TalkPiece) -> Result<(), &'static str> {
        ask.withholds(&piece);
        let talk = piece.talk.clone();
        let mut words = match ask.ring {
            Some(ring) => Talk::ringing(&ask.id, ring),
            None => Talk::new(&ask.id),
        };
        // Silence as an answer makes no sound: there is nothing to hold, and nothing in its way.
        if !piece.has_nothing() {
            self.may(&ask)?;
        }
        words.take(piece).map_err(Refused::code)?;
        self.takes(ask, talk, words);
        Ok(())
    }

    /// An ask to play a recording.
    pub fn play(&mut self, ask: Ask) -> Result<(), &'static str> {
        if self.has(&ask) {
            return Ok(());
        }
        self.may(&ask)?;
        let (talk, words) = (ask.id.clone(), Talk::recording(&ask.id));
        self.takes(ask, talk, words);
        Ok(())
    }

    /// Asked twice, as its asker didn't hear the answer: it is one ask.
    fn has(&self, ask: &Ask) -> bool {
        self.asks.iter().any(|one| one.ask.id == ask.id)
    }

    fn may(&self, ask: &Ask) -> Result<(), &'static str> {
        if self.holds(ask.whose) {
            return Err("held");
        }
        if ask.warns {
            return Ok(());
        }
        // It came just after the verdict that would have ended it here ([`Desk::settled`]). Kept to wait, it
        // would have the voice's turn, for which that answer waits. What a person set to sound at its time is said now, and the
        // answer behind it, but for the answer of a care turn, to its end.
        let first = |owed: &Owed| if ask.rings { owed.care } else { owed.settled };
        let care = self.asks.iter().any(|one| one.care);
        if ask.answers_nobody && (self.owed.as_ref().is_some_and(first) || ask.rings && care) {
            return Err(VoiceNow::ANSWER_FIRST);
        }
        // The rest of a remark whose moment went by while it was written.
        let over = |remark: &Remark| remark.over && ask.remark() == Some(&remark.cause);
        if self.remark.as_ref().is_some_and(over) {
            return Err(Refused::Over.code());
        }
        let goes_before =
            |one: &Saying| one.stands_behind(ask) || one.ask.gives_way && !ask.gives_way;
        if !ask.waits && !self.asks.iter().all(goes_before) {
            return Err("busy");
        }
        Ok(())
    }

    fn takes(&mut self, ask: Ask, talk: String, words: Talk) {
        // What a person set to sound at its time goes before all that hasn't begun but what is due as well, and a warning.
        let rings = |one: &Saying| {
            ask.rings && !one.ask.rings && !one.ask.warns && !one.words.way.under_way()
        };
        let at = (self.asks.iter()).position(|one| one.stands_behind(&ask) || rings(one));
        let at = at.unwrap_or(self.asks.len());
        let source = ask.source.clone();
        let mut saying = Saying {
            within_us: ask.by_us.saturating_sub(ask.asked_us),
            ask,
            talk,
            words,
            begun: None,
            over_it: Vec::new(),
            ended_by: None,
            act_gone: false,
            spoken_over: false,
            care: false,
        };
        let owed = self.owed.as_ref().filter(|owed| owed.care);
        saying.care = owed.is_some_and(|owed| saying.answers(&owed.line));
        // Its sound may be there at once: what may not be said is over before anything looks for sound.
        if let Some(may) = &self.may_say {
            saying.goes_by(may);
        }
        if saying.ended_by.is_none() {
            for other in self.asks.iter_mut().filter(|one| one.ask.gives_way) {
                other.end("outranked", source.clone());
            }
        }
        self.asks.insert(at, saying);
    }

    /// A ring that has sounded to its end is followed by its words.
    pub fn rings_out(&mut self) {
        for saying in &mut self.asks {
            saying.words.rings_out();
        }
    }

    /// Whether something rings until somebody is awake.
    pub fn rings_on(&self) -> bool {
        (self.asks.iter()).any(|saying| saying.begun.is_some() && saying.words.rings_on())
    }

    /// Somebody was seen or felt to stir at `at_us` (contract 0.479): what rang before that has woken them, as a word of
    /// theirs would have shown.
    pub fn stirred(&mut self, at_us: u64) {
        let rang = |saying: &&mut Saying| saying.begun.is_some_and(|us| us < at_us);
        for saying in self.asks.iter_mut().filter(rang) {
            saying.words.rang();
        }
    }

    /// More of a talk's words.
    pub fn more(&mut self, piece: TalkPiece) -> Result<(), &'static str> {
        let saying = self.asks.iter_mut().find(|one| one.talk == piece.talk);
        let saying = saying.ok_or(Refused::Over.code())?;
        saying.ask.withholds(&piece);
        saying.words.take(piece).map_err(Refused::code)
    }

    /// Its asker takes it back: whether there was anything to take back.
    pub fn cancel(&mut self, id: &str) -> bool {
        let saying = self.asks.iter_mut().find(|one| one.ask.id == id);
        saying.is_some_and(|saying| {
            saying.end("cancelled", saying.ask.source.clone());
            true
        })
    }

    /// A person's stop: all that was asked before they said it ends, but for a warning they hadn't heard.
    pub fn stop(&mut self, stop: &GateStop) {
        let why = why_stopped(stop.by);
        self.owed.take_if(|owed| owed.care);
        for saying in &mut self.asks {
            if saying.meant_by(stop.said(), line_of(stop)) {
                saying.end(why, Some(PERSON.to_owned()));
            }
        }
    }

    /// `pai-act` is gone, and nobody else brings the rest of a talk.
    pub fn act_gone(&mut self) {
        for saying in &mut self.asks {
            saying.act_gone |= saying.words.no_more();
        }
    }

    /// The words it has begun to say that aren't over.
    fn begun(&self) -> impl Iterator<Item = &Saying> {
        let begun = |saying: &&Saying| saying.ask.speech && saying.begun.is_some();
        self.asks.iter().filter(begun)
    }

    /// Whether the lamp is speaking: its words sound.
    pub fn speaks(&self) -> bool {
        self.begun().any(|saying| saying.words.way.sounds())
    }

    /// Whether it has begun to say something that isn't over, and none of it sounds.
    pub fn holds_the_rest(&self) -> bool {
        !self.speaks() && self.begun().next().is_some()
    }

    /// Whether it speaks, listens, or thinks of what to say. It speaks while its words sound, and no longer. It listens
    /// while somebody says a line to it, or what it says stands still as somebody speaks. It thinks from that line's end
    /// until its answer is heard, or it is known that none comes, and while its next words aren't there. It rests only
    /// with nothing begun.
    pub fn state(&self) -> Voice {
        if self.speaks() {
            return Voice::Speaking;
        }
        let still_said = |line: &str| self.talks.as_ref().is_some_and(|turn| turn.line == line);
        let silent = (self.asks.first()).is_none_or(|saying| self.quiet(saying));
        let begun = self.begun().next();
        match &self.owed {
            _ if begun.is_some_and(|saying| self.quiet(saying)) => Voice::Listening,
            Some(Owed { line, .. }) if silent && still_said(line) => Voice::Listening,
            Some(_) => Voice::Thinking,
            None if begun.is_some() => Voice::Thinking,
            None => Voice::Resting,
        }
    }

    fn no_longer_owed(&mut self, answered: impl Fn(&str) -> bool) {
        self.owed.take_if(|owed| answered(&owed.line));
        self.called.retain(|line| !answered(line));
    }

    /// The answer to `lines` is over, or none comes.
    fn answered(&mut self, lines: Vec<String>) {
        self.no_longer_owed(|line| lines.iter().any(|one| one == line));
        self.answered.retain(|line| !lines.contains(line));
        self.answered.extend(lines);
        let old = self.answered.len().saturating_sub(LEAVES_KEPT);
        self.answered.drain(..old);
    }

    /// What the mind made of a line: one it says nothing to gets no answer, and none is owed once its
    /// answer is over, also when none of it came here.
    /// One it begins to answer goes before a line whose answer comes behind it.
    pub fn decided(&mut self, decision: &MindDecision) {
        if decision.cause != MindCause::Line {
            return;
        }
        if decision.said && decision.over.is_none() {
            self.given = Some(decision.cause_id.clone());
        } else {
            self.given.take_if(|line| *line == decision.cause_id);
            let also = decision.also.iter().cloned();
            self.answered(also.chain([decision.cause_id.clone()]).collect());
        }
    }

    /// The mind that owed an answer is gone, and the answer with it.
    pub fn mind_gone(&mut self) {
        self.owed = None;
        self.given = None;
        self.called.clear();
    }

    /// Something the mind said of a line was lost on the way, or it is another mind than before: it may have been that a call
    /// was for nobody here, and that is said once. What isn't settled by then and still counts comes with its own verdict.
    pub fn missed_a_verdict(&mut self) {
        self.called.clear();
    }

    /// Whether what it says answers nobody: a remark of the lamp's own, or a line somebody else had it say. One that
    /// doesn't sound now is none while somebody is owed an answer: the state is that answer's.
    pub fn remarks(&self) -> bool {
        let answers = |saying: &Saying| saying.answers_somebody();
        self.begun().next().is_some_and(|saying| !answers(saying))
            && (self.speaks() || self.owed.is_none())
    }

    /// Where somebody's line is; none if nobody is there who hears. From its beginning until it is
    /// settled the lamp says nothing ([`Desk::quiet`]); of a faint line begun over its voice, and on the
    /// ReSpeaker Lite of any, from its first word (#13224).
    pub fn talks(&mut self, turn: Option<HearingTurn>) {
        let words = turn.as_ref().is_some_and(|turn| turn.words == Some(true));
        let line = turn.as_ref().map(|turn| turn.line.clone());
        let stood = self.stands_still();
        self.turns(turn);
        if words
            && (stood || self.stands_still())
            && let Some(first) = self.asks.first_mut()
        {
            first.spoken_over = true;
            if first.ask.remark().is_some() && first.begun.is_some() {
                self.remark_over("user_interrupted", Some(PERSON.to_owned()));
                return;
            }
        }
        let since = |remark: &Remark| remark.over_it.iter().any(|one| Some(one) == line.as_ref());
        if words && self.remark.as_ref().is_some_and(since) {
            self.remark_over("user_interrupted", Some(PERSON.to_owned()));
        }
    }

    /// Nobody waits for the rest of the lamp's own remark, and its moment is over: with the part that sounds goes what of it
    /// waits, and what is still to come. An answer, news somebody waits for, a warning and what rings go on.
    fn remark_over(&mut self, why: &'static str, by: Option<String>) {
        let Some(remark) = &mut self.remark else {
            return;
        };
        remark.over = true;
        for saying in &mut self.asks {
            if saying.ask.remark() == Some(&remark.cause) {
                saying.end(why, by.clone());
            }
        }
    }

    /// Whether what it has begun to say waits for somebody who speaks.
    fn stands_still(&self) -> bool {
        (self.asks.first()).is_some_and(|saying| saying.begun.is_some() && self.quiet(saying))
    }

    fn turns(&mut self, turn: Option<HearingTurn>) {
        let Some(turn) = turn else {
            (self.talks, self.newest, self.before) = (None, None, None);
            self.goes_on.clear();
            (self.to_others, self.wordless) = (None, None);
            self.may_have_stopped = None;
            self.worded.clear();
            self.faint.clear();
            self.unsettled.clear();
            self.unheard.clear();
            // Nobody will say of a line only half heard whom it was for.
            self.owed.take_if(|owed| !owed.settled);
            self.called.clear();
            return;
        };
        self.faint.retain(|line| *line != turn.line);
        if turn.faint {
            self.faint.push(turn.line.clone());
            let old = self.faint.len().saturating_sub(LEAVES_KEPT);
            self.faint.drain(..old);
        }
        let new = turn.state != TurnState::Ended && self.newest.as_ref() != Some(&turn.line);
        let begun = |saying: &&mut Saying| saying.begun.is_some_and(|us| us <= turn.since_us);
        // A voice that was there already, a radio, hasn't woken by it.
        let somebody = new && turn.state != TurnState::GoesOn;
        for saying in self.asks.iter_mut().filter(|_| somebody).filter(begun) {
            saying.over_it.push(turn.line.clone());
        }
        if let Some(remark) = self.remark.as_mut().filter(|_| somebody) {
            remark.over_it.push(turn.line.clone());
        }
        match turn.words {
            Some(false) if self.maybe_stop() => {
                if self.may_have_stopped.as_ref() != Some(&turn.line) {
                    self.lets_go();
                    self.may_have_stopped = Some(turn.line.clone());
                }
            }
            Some(false) => self.wordless = Some(turn.line.clone()),
            Some(true) => {
                if !self.worded.contains(&turn.line) {
                    self.worded.push(turn.line.clone());
                    let old = self.worded.len().saturating_sub(LEAVES_KEPT);
                    self.worded.drain(..old);
                }
                self.wordless.take_if(|line| *line == turn.line);
                self.may_have_stopped.take_if(|line| *line == turn.line);
                // Somebody is awake. What was said before the ring, and is only read now, tells nothing of that.
                let over_it = |saying: &&mut Saying| saying.over_it.contains(&turn.line);
                for saying in self.asks.iter_mut().filter(over_it) {
                    saying.words.rang();
                }
            }
            // Nobody has read what came last. Without a word so far it stays a noise.
            None => {}
        }
        if turn.state != TurnState::Ended {
            if new {
                // Another voice's lines in between don't make the caller's a settled one.
                let last = self.newest.replace(turn.line.clone());
                if !last
                    .as_ref()
                    .is_some_and(|line| self.goes_on.contains(line))
                {
                    self.before = last;
                }
                self.unsettled.push(turn.line.clone());
            }
            let unsettled = &self.unsettled;
            (self.goes_on).retain(|line| *line != turn.line && unsettled.contains(line));
            if turn.state == TurnState::GoesOn {
                self.goes_on.push(turn.line.clone());
            }
            self.talks = Some(turn);
            return;
        }
        self.talks.take_if(|talks| talks.line == turn.line);
        if !self.ends.iter().any(|(line, _)| *line == turn.line) {
            self.ends.push((turn.line.clone(), turn.since_us));
            let old = self.ends.len().saturating_sub(LEAVES_KEPT);
            self.ends.drain(..old);
        }
        match turn.words {
            // Its words are still being read.
            None => {}
            // A stop may be in it: what stands still for it stays so until the mind says (E25).
            Some(false) if self.may_have_stopped.as_ref() == Some(&turn.line) => {}
            Some(false) => self.settled(&turn.line, false),
            Some(true) if self.nobody_judges => self.settled(&turn.line, true),
            Some(true) => {}
        }
    }

    /// Whom the words of a line still being said are for, where the mind can say it by then.
    pub fn so_far(&mut self, said: &CallPause) {
        if let Some(stays) = &said.leaves {
            let one = (said.line.clone(), stays.clone());
            self.leaves.retain(|known| *known != one);
            self.leaves.push(one);
            let old = self.leaves.len().saturating_sub(LEAVES_KEPT);
            self.leaves.drain(..old);
        }
        match said.to_others {
            // Not of one that called the lamp since: an answer about its words before that comes late.
            Some(true) if (self.owed.as_ref()).is_none_or(|owed| owed.line != said.line) => {
                self.to_others = Some(said.line.clone());
            }
            Some(true) => {}
            Some(false) => {
                self.to_others.take_if(|line| *line == said.line);
            }
            None => {}
        }
    }

    /// Whom the line was for, as the mind says.
    pub fn judged(&mut self, verdict: &CallVerdict) {
        let waited = self.may_have_stopped.as_ref() == Some(&verdict.line);
        if waited {
            self.lets_go();
        }
        if verdict.called.open {
            self.to_others.take_if(|line| *line == verdict.line);
            self.wordless.take_if(|line| *line == verdict.line);
        }
        // One said again for the line's second reading may come after its answer.
        if verdict.again.is_none() {
            let quiet = matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause));
            if verdict.called.open && !quiet && !verdict.line.is_empty() {
                self.owes(verdict);
                if !verdict.settled && !self.called.contains(&verdict.line) {
                    self.called.push(verdict.line.clone());
                }
            } else {
                self.no_longer_owed(|line| line == verdict.line);
            }
        }
        self.quieted(verdict);
        if !verdict.settled {
            return;
        }
        self.called.retain(|line| *line != verdict.line);
        self.settled(&verdict.line, verdict.called.open);
        if verdict.care {
            self.cares(verdict);
        }
    }

    /// Somebody is in need: nothing rings before their answer is over. What of it is here already says so itself, and what is still to
    /// come is owed, whoever the line was said to. A newer line said to the lamp takes the place of that, as ever, and a stop ends it.
    fn cares(&mut self, verdict: &CallVerdict) {
        self.nothing_rings();
        let mut here = false;
        for one in (self.asks.iter_mut()).filter(|one| one.answers(&verdict.line)) {
            one.care = true;
            here = true;
        }
        if !here && !self.answered.contains(&verdict.line) {
            self.owes(verdict);
            // Or that of a newer line, which is answered with this one.
            if let Some(owed) = self.owed.as_mut() {
                owed.care = true;
            }
        }
    }

    /// What a person set to sound at its time ends, also as it sounds: somebody is in need, and is answered first. It ends as by any
    /// line of theirs, and nothing tells more of it. The mind offers it again behind the answer.
    fn nothing_rings(&mut self) {
        for saying in self.asks.iter_mut().filter(|one| one.ask.rings) {
            saying.end("user_interrupted", Some(PERSON.to_owned()));
        }
    }

    /// The stop itself comes from the gate ([`Self::stop`]), at the first verdict that says so. The mind hears that one too and
    /// takes its words back, which may be here first: it was that person all the same. The words end now, also those that only
    /// stood still while the line was said: settled, the line no longer keeps them quiet, and until the gate's stop is read the
    /// speaker would be handed more of them, heard after the person said stop (Nova 31 Dec, E2 k3#1).
    fn quieted(&mut self, verdict: &CallVerdict) {
        let by = match verdict.kind {
            Some(CallKind::Stop) => StopBy::Said,
            Some(CallKind::Pause) => StopBy::Wait,
            _ => return,
        };
        self.owed.take_if(|owed| owed.care);
        // What was asked since they said it isn't what they stopped.
        let said_us = verdict.ended_us.unwrap_or(verdict.at_us);
        for saying in self
            .asks
            .iter_mut()
            .filter(|one| one.meant_by(said_us, Some(&verdict.line)))
        {
            saying.end(why_stopped(by), Some(PERSON.to_owned()));
        }
    }

    /// Whether the gate holds for a word that may be a stop.
    fn maybe_stop(&self) -> bool {
        let why = self.hold.as_ref().and_then(|hold| hold.why.as_deref());
        why == Some(GateHold::MAYBE_STOP)
    }

    /// The line read with no word is that, as it would have been without the stop that may have been in it.
    fn lets_go(&mut self) {
        let Some(line) = self.may_have_stopped.take() else {
            return;
        };
        let ended = self.ends.iter().any(|(one, _)| *one == line);
        self.wordless = Some(line.clone());
        if ended {
            self.settled(&line, false);
        }
    }

    /// The answer to that line is owed. Each line is settled by itself, so one said earlier may be settled
    /// later: it doesn't take the place of a newer one, whose answer is the one the mind gives.
    fn owes(&mut self, verdict: &CallVerdict) {
        let ended = |line: &str| {
            self.ends
                .iter()
                .find(|(one, _)| one == line)
                .map(|end| end.1)
        };
        let ended_us = verdict.ended_us.or_else(|| ended(&verdict.line));
        let newer = |owed: &Owed| {
            let its = owed.ended_us.or_else(|| ended(&owed.line));
            let after = its.zip(ended_us).is_some_and(|(its, now)| its > now);
            // The newest line, which isn't over yet or was just said, is newer than any other.
            let newest = !owed.settled && self.newest.as_ref() == Some(&owed.line);
            owed.line != verdict.line && (after || newest)
        };
        if !self.owed.as_ref().is_some_and(newer) {
            // One line more behind it: the mind answers both in one. The answer to the first may be here and ends by this line: they
            // haven't had it.
            let owed = self.owed.as_ref().is_some_and(|owed| owed.care);
            let care = owed || self.asks.iter().any(|one| one.care);
            // An answer that the mind began stays named beside this one, whichever of the two is judged first: words of need are
            // answered before their verdict. The mind says once that it begins one, and again as it is over or another is begun.
            self.owed = Some(Owed {
                line: verdict.line.clone(),
                settled: verdict.settled,
                ended_us,
                care,
            });
        }
    }

    /// The lines that are over and of which it isn't known yet for whom they were, where something waits for that.
    pub fn waits_for_a_word(&self) -> Vec<String> {
        let open = self.talks.as_ref().map(|turn| &turn.line);
        let over = |line: &&String| Some(*line) != open;
        let some = !self.asks.is_empty();
        (self.unsettled.iter().filter(|_| some).filter(over).cloned()).collect()
    }

    /// The last word on `line` as `pai-world` heard it, which tells it once a second: what the mind said of it can be lost on the way
    /// here, and it says it once. Comes that one all the same, it finds nothing left to do. `open` as the verdict has it: of a stop it
    /// is no, and what the gate stops ends by the gate. `in_need`: the world knows of somebody in need, which that verdict would have said.
    pub fn told_by_the_world(&mut self, line: &str, open: bool, in_need: bool) {
        if !open {
            self.no_longer_owed(|one| one == line);
        }
        self.called.retain(|one| one != line);
        self.settled(line, open);
        if in_need {
            self.nothing_rings();
        }
    }

    /// Which minds are there to say it. None, or another than before: what the last one had still to say nobody says. An answer that
    /// stood still for a line over by then never went on, until somebody spoke again (29 Dec, #13122). One that died is listed for some
    /// seconds more, so what counts is one that wasn't there before.
    pub fn judged_by(&mut self, minds: Vec<String>) {
        self.nobody_judges = minds.is_empty();
        if minds.is_empty() {
            self.unsettled.clear();
            self.unheard.clear();
            self.mind_gone();
        } else if !self.minds.is_empty() && minds.iter().any(|mind| !self.minds.contains(mind)) {
            self.mind_gone();
            // One still being said the new mind hears to its end.
            let open = self.talks.as_ref().map(|turn| &turn.line);
            let over = self.unsettled.iter().filter(|line| Some(*line) != open);
            self.unheard = over.cloned().collect();
        }
        self.minds = minds;
    }

    /// A line said to the lamp ends the words it was said over, and what the mind had yet to begin: an answer, as it
    /// answers both, and a remark of the lamp's own, whose moment is over. What somebody is owed waits on, and so do what a
    /// person set to sound at its time and an answer that the mind says it leaves alone (contract 0.506). A warning is said to its
    /// end, also into a line to the lamp: "what?" is no answer to "don't move!". Any other line leaves them all, and they go on.
    fn settled(&mut self, line: &str, to_the_lamp: bool) {
        let Some(at) = self.unsettled.iter().position(|one| one == line) else {
            return;
        };
        self.unsettled.remove(at);
        self.unheard.retain(|one| one != line);
        for (at, saying) in self.asks.iter_mut().enumerate() {
            let sounds = at == 0 && saying.words.way.under_way();
            let minds = !saying.ask.rings && (saying.ask.answers() || saying.ask.own);
            let stays = left_alone(&self.leaves, line, saying);
            let ends = !saying.ask.warns && (sounds || minds);
            if to_the_lamp && !saying.answers(line) && !stays && ends {
                saying.end("user_interrupted", Some(PERSON.to_owned()));
            }
        }
    }

    /// Whether the lamp lets somebody talk, or finds out whether they do.
    fn quiet(&self, saying: &Saying) -> bool {
        if saying.ended_by.is_some() || saying.ask.gives_way || saying.ask.warns {
            return false;
        }
        // A faint line begun over its voice, and on the Lite any, is the lamp's own until a word is heard in it, also one that
        // may have called it (#13224). A stop the stop model may have heard in it stands it still as ever.
        let unworded = |line: &String| {
            (self.lite || self.faint.contains(line))
                && saying.over_it.contains(line)
                && !self.worded.contains(line)
                && !self.maybe_stop()
                && self.may_have_stopped.as_ref() != Some(line)
        };
        // Somebody called in a line, and it isn't known yet whether it was for the lamp. That may be an older line than the
        // newest, or one in a voice that was there already: a long line is parted where they called (contract 0.331).
        if self
            .called
            .iter()
            .any(|line| !saying.answers(line) && !unworded(line))
        {
            return true;
        }
        // What a person asked for, or is owed, waits for no voice that was there already, nor for people who talk to each
        // other, nor for a noise. What the lamp says of its own accord does, a talk that it begins itself too. A remark of the
        // mind's waits for people who talk to each other, and for no radio or noise: a hello is one too, unless the mind has
        // judged that it may be said beside them (contract 0.581).
        let own = saying.ask.whose == ActFor::Own;
        let remark = saying.ask.remark().is_some() && !saying.ask.beside_talk;
        let there_already = |line: &String| {
            let is = |one: &Option<String>| one.as_ref() == Some(line);
            !own && (self.goes_on.contains(line)
                || is(&self.wordless)
                || !remark && is(&self.to_others))
        };
        // It may begin in a pause of the very line it answers.
        let talks = self.talks.as_ref().is_some_and(|turn| {
            let pauses = saying.answers(&turn.line) && turn.state == TurnState::Pausing;
            !pauses && !there_already(&turn.line) && !unworded(&turn.line)
        });
        // A call cut out of a longer line is over before the rest of that line begins, a voice that was there already. Both
        // are asked about: whoever waits for no such voice still waits for the call.
        let rest = |line: &String| self.goes_on.contains(line);
        let call = (self.before.as_ref()).filter(|_| self.newest.as_ref().is_some_and(rest));
        let unsettled = self.newest.iter().chain(call).any(|line| {
            !saying.answers(line)
                && !there_already(line)
                && !unworded(line)
                && !left_alone(&self.leaves, line, saying)
                && self.unsettled.contains(line)
                && !self.unheard.contains(line)
        });
        talks || unsettled
    }

    /// What the gate holds now; none if it holds nothing, or isn't there.
    pub fn hold(&mut self, hold: Option<GateHold>) {
        self.hold = hold;
        // Its word is known, or the gate is gone: nobody says more of that line's stop.
        if !self.maybe_stop() {
            self.lets_go();
        }
        for at in 0..self.asks.len() {
            if self.holds(self.asks[at].ask.whose) {
                self.asks[at].end("held", Some(GATE.to_owned()));
            }
        }
    }

    /// What the gate lets the lamp say: nothing else begins, and what was asked before a person wanted less ends,
    /// whoever's words they are.
    pub fn may_say(&mut self, may: GateMaySay) {
        for saying in &mut self.asks {
            saying.goes_by(&may);
        }
        self.may_say = Some(may);
    }

    fn holds(&self, whose: ActFor) -> bool {
        self.hold
            .as_ref()
            .is_some_and(|hold| hold.holds(whose, Output::Speak))
    }

    /// A due call can be made while something else sounds. Don't hand over
    /// the following sentence until that call ends. What sounded keeps its
    /// place, its marks, its answer and its one eventual outcome. A remark
    /// of the lamp's own ends there: nobody waits for the rest of it. A
    /// warning goes on.
    fn between_sentences(&mut self) {
        let Some((story, rest)) = self.asks.split_first_mut() else {
            return;
        };
        story.words.way.through = None;
        let Some(at) = rest.iter().position(|call| {
            story.lets_in(call) && call.words.way.due().is_some_and(|b| !b.header.drop)
        }) else {
            return;
        };
        let Some(end) = story.words.next_sentence() else {
            return;
        };
        if story.words.way.heard() < end {
            story.words.way.through = Some(end);
            return;
        }
        if story.ask.remark().is_some() {
            let source = rest[at].ask.source.clone();
            self.remark_over("outranked", source);
            return;
        }
        rest[at].words.way.before = Some(story.ask.id.clone());
        self.asks[..=at + 1].rotate_right(1);
    }

    /// A warning whose sound is there goes before all else, in the middle of a word too: what sounds is heard to the end of
    /// what the speaker has of it, no more is handed over, and it begins that sentence once more afterwards. A remark of
    /// the lamp's own ends there. Whether the warning still waits for that end.
    fn warning_first(&mut self) -> bool {
        let ready = |saying: &Saying| {
            let begins = || saying.words.way.due().is_some_and(|b| !b.header.drop);
            saying.ask.warns && saying.ended_by.is_none() && begins()
        };
        let Some(at) = self.asks.iter().position(ready) else {
            return false;
        };
        let first = &self.asks[0];
        if at == 0 || first.ask.warns || first.ended_by.is_some() {
            return false;
        }
        if first.words.way.sounds() {
            return true;
        }
        if first.ask.remark().is_some() && first.words.way.under_way() {
            let source = self.asks[at].ask.source.clone();
            self.remark_over("outranked", source);
            return false;
        }
        let story = &mut self.asks[0];
        let before = story.words.way.under_way().then(|| story.ask.id.clone());
        story.spoken_over = before.is_some();
        story.words.way.through = None;
        self.asks[at].words.way.before = before;
        self.asks[..=at].rotate_right(1);
        false
    }

    /// The talk that sounds, for the service and the speaker.
    pub fn sounding(&mut self) -> Option<&mut Talk> {
        if self.warning_first() {
            return None;
        }
        self.between_sentences();
        let quiet = self.quiet(self.asks.first()?);
        let first = self.asks.first_mut()?;
        // After words of somebody else nobody has the half sentence in their ear any more. After a noise they have.
        if !quiet && std::mem::take(&mut first.spoken_over) {
            first.words.once_more();
        }
        (!quiet).then_some(&mut first.words)
    }

    /// The person's line it answers, or owes an answer: from when it is settled that the line was said to
    /// the lamp until that answer is over, or it is known that none comes (contract 0.120). What it said
    /// only once the answer was asked let a remark of the lamp's own come between the two. And whether
    /// that answer is only owed: none of it is here yet. Where two lines are owed one, it is the line the mind answers
    /// first: `pai-act` keeps the voice for the line named here, and each answer would wait for the other.
    pub fn answers(&self) -> Option<(&str, bool)> {
        let asked = (self.asks.iter()).filter_map(|saying| saying.ask.line.as_ref());
        let asked = asked.filter_map(|line| line.answers.as_deref()).next();
        let owed = self.owed.as_ref().filter(|owed| owed.settled);
        let owed = owed.map(|owed| self.given.as_deref().unwrap_or(&owed.line));
        (asked.map(|line| (line, false))).or(owed.map(|line| (line, true)))
    }

    /// Where the answer to that line stands, while somebody speaks and it waits: what its end will tell of it if they
    /// speak to the lamp (contract 0.405). Told only then, whoever answers them knew it too late. How many of its
    /// characters were heard is none inside when nobody heard any of it.
    pub fn silent(&self) -> Option<Option<u32>> {
        let saying = self.asks.iter().find(|saying| saying.answers_somebody())?;
        let heard = || saying.begun.map(|_| saying.words.characters_heard());
        (saying.ask.answers() && self.quiet(saying)).then(heard)
    }

    /// The ask that sounds.
    pub fn sounds(&self) -> Option<&str> {
        self.asks.first().map(|saying| saying.ask.id.as_str())
    }

    /// The words of the ask `id`, for the sound that comes for it.
    pub fn words(&mut self, id: &str) -> Option<&mut Talk> {
        let saying = self.asks.iter_mut().find(|one| one.ask.id == id)?;
        Some(&mut saying.words)
    }

    /// `speaker/played` came.
    pub fn played(&mut self, played: &SpeakerPlayed) {
        let Some(saying) = self.asks.first_mut() else {
            return;
        };
        let phrases = saying.words.played(played);
        if saying.begun.is_none() && saying.words.way.heard() > 0 {
            saying.begun = Some(played.start_us);
            let new = |cause: &&String| {
                (self.remark.as_ref()).is_none_or(|remark| remark.cause != **cause)
            };
            if let Some(cause) = saying.ask.remark().filter(new) {
                self.remark = Some(Remark {
                    cause: cause.clone(),
                    over_it: Vec::new(),
                    over: false,
                });
            }
            self.tell.push(Tell::Begun {
                ask: Box::new(saying.ask.clone()),
                at_us: played.start_us,
            });
            self.owed
                .take_if(|owed| saying.ask.lines().any(|one| one == owed.line));
        }
        for (mark, at_us) in phrases {
            self.tell.push(Tell::Phrase {
                of: saying.ask.speech().to_owned(),
                mark,
                at_us,
            });
        }
    }

    /// What there is to tell at `now_us`, in its order. An ask nobody has heard by its time is over. The time of one that
    /// has the next break counts from that break: people who talk into a story make its sentence long, and what somebody
    /// set to sound is as true behind it. So does the time of an answer behind what rings: whoever asked is there still.
    pub fn tell(&mut self, now_us: u64) -> Vec<Tell> {
        if let Some((story, rest)) = self.asks.split_first_mut() {
            let rings = story.ask.rings && story.begun.is_some() && story.ended_by.is_none();
            let answers = |call: &Saying| call.ask.answers() && !call.ask.answers_nobody;
            let waits = |call: &&mut Saying| story.lets_in(call) || rings && answers(call);
            for call in rest.iter_mut().filter(waits) {
                let by_us = now_us.saturating_add(call.within_us);
                call.ask.by_us = call.ask.by_us.max(by_us);
            }
        }
        for at in 0..self.asks.len() {
            let saying = &self.asks[at];
            if saying.begun.is_none() && now_us > saying.ask.by_us {
                // Whoever wished to say it can tell this from a voice that couldn't: they haven't heard it, and may yet.
                let others = saying.ask.remark().is_some() && self.quiet(saying);
                let why = if others { OTHERS_TALK } else { "expired" };
                self.asks[at].end(why, None);
            }
        }
        for saying in &mut self.asks {
            for mut piece in saying.words.saying(&saying.ask.id) {
                piece.private_read = saying.ask.private_read;
                self.tell.push(Tell::Saying(piece));
            }
        }
        while let Some(at) = self.asks.iter().position(|one| one.words.ended().is_some()) {
            let over = self.asks.remove(at);
            let lines: Vec<String> = over.ask.lines().map(str::to_owned).collect();
            // One that nobody heard is asked for again.
            if over.begun.is_some() {
                self.answered(lines);
            } else {
                self.no_longer_owed(|line| lines.iter().any(|one| one == line));
            }
            self.tell.extend(over.over(now_us));
        }
        std::mem::take(&mut self.tell)
    }
}

impl Ask {
    /// The person's line it answers. The mind names its own decision as the cause, and the line beside it.
    fn lines(&self) -> impl Iterator<Item = &str> {
        let line = self.line.as_ref().and_then(|line| line.answers.as_deref());
        self.cause.as_deref().into_iter().chain(line)
    }

    /// What its phrases are of on `voice/phrase`, as whoever marked them named it: of a talk the person's
    /// line it answers, and this ask of one that answers none and of a line said as written.
    pub fn speech(&self) -> &str {
        let talk = self.line.as_ref().filter(|line| of_a_talk(line));
        let line = talk.and_then(|line| line.answers.as_deref());
        line.unwrap_or(&self.id)
    }
}

impl Saying {
    fn answers(&self, line: &str) -> bool {
        self.ask.lines().any(|one| one == line)
    }

    /// It is the answer to a line somebody said.
    fn answers_somebody(&self) -> bool {
        let line = self.ask.line.as_ref();
        line.is_some_and(|line| line.answers.is_some())
    }

    /// It may wait, and none of it is on its way yet.
    fn waits_still(&self) -> bool {
        self.ask.waits && !self.words.way.under_way()
    }

    /// What is said now doesn't stand behind a line that may wait, and nor does an answer, which may
    /// wait too. An answer itself stands behind nothing: somebody asked.
    fn stands_behind(&self, ask: &Ask) -> bool {
        self.waits_still() && !self.ask.answers() && (!ask.waits || ask.answers())
    }

    /// Whether `call` comes at the next break of this one, which sounds.
    fn lets_in(&self, call: &Self) -> bool {
        let sounds = self.begun.is_some()
            && self.ended_by.is_none()
            && !self.ask.rings
            && !self.words.unbroken
            && self.words.way.ended().is_none();
        // An answer lets in all that somebody is owed, anything else what they set to sound at its time.
        let answers = self.ask.answers() && !self.ask.answers_nobody;
        sounds && call.ask.between && (answers || call.ask.rings) && call.ended_by.is_none()
    }

    /// Ends it if the gate doesn't let it begin, or a person asked for less since it was asked. For as long as a person wants
    /// quiet it is theirs, also of an answer that was on its way here as they asked for it. In a fault it is the gate's.
    fn goes_by(&mut self, may: &GateMaySay) {
        // What the speaker has of it sounds in the next moment, before that is told here: cut then, it would be half a word.
        let unheard = !self.words.way.under_way() && !may.lets(self.ask.rings);
        if unheard || may.ends(self.ask.asked_us) {
            let by = may.ends_before_us.map_or(GATE, |_| PERSON);
            self.end("shut", Some(by.to_owned()));
        }
    }

    /// Whether a stop said at `said_us`, in `line`, was meant for it. What was asked since isn't; nor is a warning they hadn't
    /// heard any of as they began to say it: it was the story they wanted stopped. When a line was judged tells nothing of that.
    /// A press, or a word heard while no mind is there, has its own time and no line.
    fn meant_by(&self, said_us: u64, line: Option<&str>) -> bool {
        let heard = || match line {
            Some(line) => self.over_it.iter().any(|one| one == line),
            None => self.begun.is_some_and(|us| us <= said_us),
        };
        self.ask.asked_us <= said_us && (!self.ask.warns || heard())
    }

    /// Nothing more of it is said. The first to end it is who ended it.
    fn end(&mut self, why: &'static str, by: Option<String>) {
        if self.words.ended().is_none() && self.ended_by.is_none() {
            self.ended_by = Some((why, by));
            self.words.stop();
        }
    }

    fn over(mut self, now_us: u64) -> Vec<Tell> {
        let Some(end) = self.words.ended() else {
            return Vec::new();
        };
        if let Some(line) = self.ask.line.as_mut().filter(|line| of_a_talk(line)) {
            line.text = self.words.words();
            line.cut = end.how != How::Whole;
        }
        let left = self.act_gone.then_some((ACT_GONE, None));
        let (outcome, why, by) = match (end.how, self.ended_by.take().or(left)) {
            (How::Whole, _) => (Went::Did, None, None),
            (How::Cut | How::Failed, Some((why, by))) if self.begun.is_some() => {
                (Went::Cut, Some(why), by)
            }
            (_, Some((why, by))) => (Went::Dropped, Some(why), by),
            _ => (Went::Failed, Some("unavailable"), None),
        };
        let mut tell: Vec<Tell> = self
            .words
            .left()
            .0
            .into_iter()
            .map(|mark| Tell::Phrase {
                of: self.ask.speech().to_owned(),
                mark,
                at_us: now_us,
            })
            .collect();
        tell.push(Tell::Over(Box::new(Outcome {
            ask: self.ask,
            outcome,
            why,
            by,
            heard: end.heard,
            marked: self.words.marked,
        })));
        tell
    }
}

#[cfg(test)]
mod tests;
