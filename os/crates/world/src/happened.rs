//! `world/state`'s `happened` (#12831): what happened, each once and in order, with the words.
//! It is put together here and judged nowhere. The entries are in memory and in the bus's last picture; a forget takes out
//! what was said before it.
use crate::speaker::SaidBy;
use pai_msgs::memory_record::Withheld;
use pai_msgs::{
    CallKind, CallVerdict, Called, Happened, HappenedAct, HappenedCall, HappenedCut, HappenedFace,
    HappenedLine, HappenedSaid, HappenedSign, HearingLine, LightSign, LineBecame, LookFound,
    MindCause, MindDecision, OwnLine, PutRightWhat, PutsRight, ReadAgain, RobotOutcome, SaidLine,
    SeenTurned, SignLooks, SignWhat, Went, WorldEventKind, WorldHappened, WorldPerson,
    WorldPicture,
};
use std::collections::VecDeque;

/// The lines remembered by their ids, without a word: to tell one once, and to know its judgment
/// and whether an answer to it may still be told. More than the entries kept.
const LINES_KEPT: usize = 128;

/// How many of the entries that are of the moment stay in a full list, of its 64.
const OF_THE_MOMENT_KEPT: usize = 16;

/// What is known of a line beside its words.
#[derive(Debug, Default)]
struct Line {
    id: String,
    /// When it was over, once it was read.
    heard_us: Option<u64>,
    care: bool,
    /// Whose voice it was, where the ears gave it a number.
    voice: Option<u64>,
    /// How sure that is: no work is known by a guess.
    sure: Option<u8>,
    /// `pai-call`'s settled word, and whether an entry has told it.
    called: Option<Called>,
    said_to: Option<pai_msgs::SaidTo>,
    to_the_lamp: Option<bool>,
    call: Option<HappenedCall>,
    /// As [`HappenedLine::early`].
    early: Option<CallKind>,
    /// What the talk made of it.
    became: Option<LineBecame>,
}

/// Who said a line as its entry has it, to hold against what is known of it later: the face's id alone, as whose it is comes
/// and goes with memory.
#[derive(Debug, PartialEq, Eq)]
enum WhoSaid {
    Face(String),
    NobodyInView,
    CantTell,
}

fn said_by(line: &HappenedLine) -> WhoSaid {
    match line.said_by() {
        pai_msgs::SaidBy::Somebody { face, .. } => WhoSaid::Face(face.to_owned()),
        pai_msgs::SaidBy::NobodyInView => WhoSaid::NobodyInView,
        pai_msgs::SaidBy::CantTell => WhoSaid::CantTell,
    }
}

/// The list, and what came since it was last told.
#[derive(Debug, Default)]
pub(crate) struct List {
    /// When the lamp's newest words were told, and those before: an announcement is told as it starts, and one cut before a
    /// sound of it was never said.
    said_us: [u64; 2],
    pub(crate) task_faces: std::collections::BTreeMap<String, u64>,
    pub(crate) task_voices: std::collections::BTreeMap<String, u64>,
    n: u64,
    entries: VecDeque<Happened>,
    /// Read since [`Self::told`], not numbered yet: the topics are read one after another, so what
    /// came first may be read last.
    new: Vec<Happened>,
    lines: VecDeque<Line>,
    /// The lines and asks whose answer no record may have the words of, and why.
    withheld: VecDeque<(String, Withheld)>,
    /// The cut ends of the lamp's words, told before those words: the voice says the end at once.
    ends: VecDeque<(String, u64, HappenedCut)>,
    /// Who asked for an act, by its id, as `act/turns` said it.
    asked: VecDeque<(String, String)>,
    /// How the ring looked for an act whose end isn't told yet, by its ask.
    looked: VecDeque<(String, SignLooks)>,
    /// The asks whose cut end is told with their words.
    cut: VecDeque<String>,
    /// What was said by then goes: when the last forget was read here.
    pub(crate) forgot_us: u64,
    /// The forget this knows of, by the time memory gave it ([`WorldHappened::forgot_us`]).
    knows_us: Option<u64>,
    /// The numbers told last, and those of them that were taken back ([`WorldHappened::taken_back`]).
    numbers: Vec<u64>,
    taken_back: VecDeque<u64>,
    /// What was cut before its end, as it was written ([`WorldHappened::unheard`]).
    unheard: VecDeque<Happened>,
    /// The newest forget memory told of, by its own time: a find of before it is none ([`Self::found`]).
    finds_forgot_us: u64,
    /// [`WorldHappened::forgot_mark`].
    mark: Option<String>,
    picture: Option<WorldPicture>,
}

fn entry(kind: WorldEventKind, at_us: u64, since_us: u64, reference: Option<String>) -> Happened {
    Happened {
        n: 0,
        kind,
        at_us,
        since_us: since_us.min(at_us),
        unsure_us: None,
        again_us: None,
        r#ref: reference,
        face: None,
        person: None,
        heard: None,
        said_to: None,
        to_the_lamp: None,
        call: None,
        judged: None,
        said: None,
        went: None,
        sign: None,
        unlike: Vec::new(),
        rights: None,
        turned: None,
        touched: None,
        found: None,
    }
}

/// Replies arrive already marked cut. Announcements arrive at the start with all
/// their planned words. Only the voice knows how far it played, in non-space characters.
/// With no whole word played, keep just the outcome: there is no `said` to quote.
fn apply_cut(told: &mut Happened, at_us: u64, end: HappenedCut) -> bool {
    let Some(said) = &mut told.said else {
        return false;
    };
    if said.withheld == Some(Withheld::PrivateRead) && end.heard == Some(0) {
        return false;
    }
    if said.ended.is_some() {
        return true;
    }
    if said.cut {
        told.at_us = told.at_us.min(at_us);
        told.since_us = told.at_us;
    } else {
        if let Some(heard) = end.heard
            && let Some((at, _)) = said
                .text
                .char_indices()
                .filter(|(_, c)| !c.is_whitespace())
                .nth(heard as usize)
        {
            said.text.truncate(said.text[..at].trim_end().len());
            if said.text.is_empty() {
                return false;
            }
        }
        told.since_us = told.since_us.min(at_us);
        told.at_us = at_us;
        said.cut = true;
    }
    said.ended = Some(end);
    true
}

/// Why no record may have the words of a line that answers `line`, or is of the ask `ask`.
fn why_withheld(
    withheld: &VecDeque<(String, Withheld)>,
    line: Option<&String>,
    ask: Option<&String>,
) -> Option<Withheld> {
    let its = |id: &String| line == Some(id) || ask == Some(id);
    withheld.iter().find(|(id, _)| its(id)).map(|(_, why)| *why)
}

impl List {
    /// The numbers go on from `n`.
    pub(crate) fn after(&mut self, n: u64) {
        self.n = self.n.max(n);
    }

    /// The list an earlier start left, last told at `left_us`, is taken up again, and that nobody knows what was in between is an entry. Where a forget may
    /// have come meanwhile (`forgot`) without a word, as nobody could tell which it takes, and without whose face it was.
    pub(crate) fn take_up(&mut self, left: WorldHappened, forgot: bool, left_us: u64, now_us: u64) {
        let keeps = |told: &Happened| {
            use WorldEventKind::{Found, Heard, Judged, PutRight, Said};
            let of_words = matches!(told.kind, Heard | Judged | Said | PutRight | Found);
            let speech = told.went.as_ref().is_some_and(HappenedAct::is_speech);
            // Nobody says whether the yes to see what somebody does still stood in between.
            !told.is_of_doing() && (!forgot || !of_words && !speech)
        };
        self.after(left.n);
        // Those that this start leaves out are named as taken back with the first list it tells.
        self.numbers = left.entries.iter().map(|told| told.n).collect();
        self.entries = left.entries.into_iter().filter(keeps).collect();
        if forgot {
            for told in &mut self.entries {
                told.person = None;
            }
        } else {
            self.unheard = left.unheard.into();
            (self.task_faces, self.task_voices) = (left.task_faces, left.task_voices);
            self.knows_us = left.forgot_us;
            self.forgot_us = left.forgot_us.unwrap_or(0);
            // `finds_forgot_us` stays open: `forgot_us` may be the time of an earlier start and no forget's, and a find names a forget by memory's own
            // time. Held against a start's it would be refused from then on (Reviewer 1 on #13331, 31 December).
            self.knows_lines();
            let said = (self.entries.iter().rev()).filter(|told| told.said.is_some());
            for (at, told) in self.said_us.iter_mut().zip(said.map(|told| told.at_us)) {
                *at = told;
            }
        }
        self.mark = left.forgot_mark.filter(|_| !forgot);
        self.taken_back = left.taken_back.into();
        self.new
            .push(entry(WorldEventKind::Anew, now_us, left_us, None));
    }

    /// What an earlier start knew of the lines in its list: that they were told, whom they were for and whose voice it was. So one said again isn't a second
    /// line, and a judgment that comes now finds its own.
    fn knows_lines(&mut self) {
        for told in &self.entries {
            let Some(id) = &told.r#ref else { continue };
            if let Some(heard) = &told.heard {
                let sound = heard.sound.as_ref();
                self.lines.push_back(Line {
                    id: id.clone(),
                    heard_us: Some(told.at_us),
                    care: heard.care,
                    voice: sound.and_then(|sound| sound.voice),
                    sure: sound.and_then(|sound| sound.sure),
                    called: heard.called,
                    said_to: told.said_to,
                    to_the_lamp: told.to_the_lamp,
                    call: told.call,
                    early: heard.early,
                    became: heard.became.clone(),
                });
            } else if let Some(called) = told.judged
                && let Some(line) = self.lines.iter_mut().find(|line| line.id == *id)
            {
                line.called = Some(called);
                (line.said_to, line.to_the_lamp) = (told.said_to, told.to_the_lamp);
                line.call = told.call;
            }
        }
    }

    /// Memory's mark of its newest forget: whether that is another than was known, so that something was forgotten.
    pub(crate) fn marked(&mut self, mark: &str) -> bool {
        let was = self.mark.replace(mark.to_owned());
        was.is_some_and(|was| was != mark)
    }

    /// Whether an entry of `kind` is about `of`.
    pub(crate) fn tells(&self, kind: WorldEventKind, of: &str) -> bool {
        (self.entries.iter().chain(&self.new))
            .any(|told| told.kind == kind && told.r#ref.as_deref() == Some(of))
    }

    /// Whether this find stands there: one picture shows one.
    pub(crate) fn tells_find(&self, found: &LookFound) -> bool {
        (self.entries.iter().chain(&self.new))
            .any(|told| told.at_us == found.at_us && told.found.as_ref() == Some(&found.find))
    }

    /// Whether `line` stands there just as it is told, with its words and how its second reading stands, or that second reading has come already.
    pub(crate) fn tells_line(&self, line: &HearingLine) -> bool {
        let first = |again| matches!(again, None | Some(ReadAgain::Coming));
        (self.entries.iter().chain(&self.new)).any(|told| {
            told.r#ref.as_ref() == Some(&line.line)
                && told.heard.as_ref().is_some_and(|heard| {
                    let same = heard.words == line.words && heard.again == line.again;
                    same || first(line.again) && !first(heard.again)
                })
        })
    }

    pub(crate) fn picture(&mut self, at_us: u64) {
        self.picture = Some(WorldPicture { at_us });
    }

    fn line(&mut self, id: &str) -> &mut Line {
        let at = self.lines.iter().position(|line| line.id == id);
        let at = at.unwrap_or_else(|| {
            if self.lines.len() == LINES_KEPT {
                self.lines.pop_front();
            }
            self.lines.push_back(Line {
                id: id.to_owned(),
                ..Line::default()
            });
            self.lines.len() - 1
        });
        &mut self.lines[at]
    }

    /// A change in the room or in the lamp, as `world/events` tells it.
    pub(crate) fn room(
        &mut self,
        kind: WorldEventKind,
        at_us: u64,
        reference: Option<String>,
        since_us: u64,
        (face, person): (Option<HappenedFace>, Option<String>),
    ) {
        self.new.push(Happened {
            face,
            person,
            ..entry(kind, at_us, since_us, reference)
        });
    }

    /// Which way they are seen turned at `at_us`, if the eyes can tell. Their last turn says since when they can't, until it is
    /// seen so again, and since when it is. Who leaves the picture keeps both, as nobody can ask the eyes about them any more.
    pub(crate) fn seen_turned(&mut self, person: &WorldPerson, at_us: u64) {
        let (track, seen) = (&person.track, person.turned);
        let turn = (self.entries.iter_mut().chain(&mut self.new)).rfind(|told| {
            matches!(
                told.kind,
                WorldEventKind::Facing | WorldEventKind::FacingAway
            ) && told.r#ref.as_ref() == Some(track)
        });
        let Some(turn) = turn else { return };
        match (seen, turn.kind) {
            (None, _) => turn.unsure_us = turn.unsure_us.or(Some(at_us.max(turn.since_us))),
            (Some(SeenTurned::To), WorldEventKind::Facing)
            | (Some(SeenTurned::Away), WorldEventKind::FacingAway) => {
                turn.unsure_us = None;
                turn.again_us = person.again_us.filter(|again| *again >= turn.since_us);
            }
            // The other way: a turn of its own once it has held.
            (Some(_), _) => {}
        }
    }

    /// A fact turned ([`crate::turned`]).
    pub(crate) fn turned(&mut self, turned: pai_msgs::FactTurned, since_us: u64, at_us: u64) {
        self.new.push(Happened {
            turned: Some(turned),
            ..entry(WorldEventKind::Turned, at_us, since_us, None)
        });
    }

    /// A look found something, by a mind that knew of the forget it names. One that a forget met on its way is let go of here.
    pub(crate) fn found(&mut self, found: LookFound) {
        if found.forgot_us.unwrap_or(0) < self.finds_forgot_us {
            return;
        }
        self.new.push(Happened {
            found: Some(found.find),
            ..entry(WorldEventKind::Found, found.at_us, found.since_us, None)
        });
    }

    /// Memory told of a forget at `told_us`: every find goes, as nobody can tell which has what was forgotten.
    pub(crate) fn finds_forgotten(&mut self, told_us: u64) {
        self.finds_forgot_us = self.finds_forgot_us.max(told_us);
        self.entries.retain(|told| told.found.is_none());
        self.new.retain(|told| told.found.is_none());
    }

    /// A contact is over: one entry for each, from when till when.
    pub(crate) fn touched(&mut self, touched: pai_msgs::HappenedTouch, since_us: u64, at_us: u64) {
        self.new.push(Happened {
            touched: Some(touched),
            ..entry(WorldEventKind::Touch, at_us, since_us, None)
        });
    }

    /// What was told of the face `n` since it `came` is put right, if anything was: the last entry about them, by its number.
    /// What isn't told yet says it itself, and the number may have been another's before.
    pub(crate) fn put_right(&mut self, (n, came): (u64, u64), what: PutRightWhat, at_us: u64) {
        let of_them = |told: &&Happened| {
            told.face.is_some_and(|face| face.n == n)
                && told.kind != WorldEventKind::PutRight
                && told.heard.is_none()
                && told.at_us >= came
        };
        let told = self.entries.iter().rev().find(of_them);
        if let Some((entry, face)) = told.map(|told| (told.n, told.face)) {
            self.rights(PutsRight { n: entry, what }, at_us, face);
        }
    }

    pub(crate) fn rights(&mut self, rights: PutsRight, at_us: u64, face: Option<HappenedFace>) {
        if self.new.iter().any(|new| new.rights == Some(rights)) {
            return;
        }
        self.new.push(Happened {
            rights: Some(rights),
            face,
            ..entry(WorldEventKind::PutRight, at_us, at_us, None)
        });
    }

    /// The face `n` is plainly none of `others`: each entry of it says so.
    pub(crate) fn unlike(&mut self, n: u64, others: &[u64]) {
        let of_it = |told: &&mut Happened| told.face.is_some_and(|face| face.n == n);
        for told in (self.entries.iter_mut().chain(&mut self.new)).filter(of_it) {
            others.clone_into(&mut told.unlike);
        }
    }

    /// A line that is over, and who said it when that is known, or that nobody in view did (`unseen`). The
    /// voice says one again when `pai-call` comes back: it was said once.
    pub(crate) fn heard(
        &mut self,
        line: &HearingLine,
        unseen: bool,
        face_n: Option<u64>,
        person: Option<String>,
        at_us: u64,
    ) {
        let known = self.line(&line.line);
        let (voice, sure) = (known.voice, known.sure);
        if known.heard_us.is_some() {
            // Coming goes on with the first words and NotRead found no others.
            if matches!(line.again, Some(ReadAgain::Better | ReadAgain::None)) {
                known.care |= line.care;
                let forgotten = known.heard_us.is_some_and(|at| at <= self.forgot_us);
                let mut put_right = None;
                for told in self.entries.iter_mut().chain(&mut self.new) {
                    if told.r#ref.as_ref() == Some(&line.line)
                        && let Some(heard) = &mut told.heard
                    {
                        // Same speaker, time, number and judgment, even when read whole as silence. Whoever has taken that number
                        // learns of its new words by one of its own (contract 0.585). Not numbered yet, it isn't told yet either.
                        let was = (heard.words.clone(), heard.words_unknown);
                        heard.read_again(line);
                        if told.n > 0
                            && !forgotten
                            && was != (line.words.clone(), line.words_unknown)
                        {
                            let what = PutRightWhat::ItsWords;
                            put_right = Some((PutsRight { n: told.n, what }, told.face));
                        }
                        // It is read again, and whose voice it is may be known better since the first time (`voices`).
                        if let Some(sound) = &mut heard.sound {
                            (sound.voice, sound.sure) = (voice, sure);
                        }
                    }
                    if line.care
                        && let Some(said) = &mut told.said
                        && said.answers.as_ref() == Some(&line.line)
                    {
                        said.care = true;
                    }
                }
                if let Some((rights, face)) = put_right {
                    self.rights(rights, at_us, face);
                }
            } else if let Some(again @ (ReadAgain::Coming | ReadAgain::NotRead)) = line.again {
                // The first words stand. Whoever takes the line from here learns that a second reading is on its way, also of a line
                // that was called only once it was over, and that none comes (contract 0.589). One that is there already stays.
                let of_it = |told: &&mut Happened| told.r#ref.as_ref() == Some(&line.line);
                for told in (self.entries.iter_mut().chain(&mut self.new)).filter(of_it) {
                    if let Some(heard) = &mut told.heard
                        && (again == ReadAgain::NotRead || heard.again.is_none())
                    {
                        heard.again = Some(again);
                    }
                }
            }
            return;
        }
        // How a second reading went, of a line this never heard: it was forgotten before this began, and its better words come behind that. One that
        // wasn't is said to it with its first words, right before (`world/missed`).
        if matches!(
            line.again,
            Some(ReadAgain::Better | ReadAgain::None | ReadAgain::NotRead)
        ) {
            return;
        }
        known.heard_us = Some(at_us);
        known.voice = line.sound.and_then(|sound| sound.voice);
        known.sure = line.sound.and_then(|sound| sound.sure);
        known.care = line.care;
        let (said_to, to_the_lamp, call) = (known.said_to, known.to_the_lamp, known.call);
        let heard = HappenedLine {
            person,
            unseen,
            called: known.called,
            early: known.early,
            became: known.became.clone(),
            ..HappenedLine::of(line)
        };
        self.new.push(Happened {
            face: face_n.map(|n| HappenedFace { n, away_s: None }),
            heard: Some(heard),
            said_to,
            to_the_lamp,
            call,
            ..entry(
                WorldEventKind::Heard,
                at_us,
                line.start_us,
                Some(line.line.clone()),
            )
        });
    }

    /// Whose voice `line` is, by all that has been heard since it was said (contract 0.512): its entry says so from now on, and
    /// so does the work it gave.
    pub(crate) fn voice_is(&mut self, known: &pai_msgs::VoiceOf, has_work: bool) {
        let (line, voice, sure) = (known.of.as_str(), known.voice, known.sure);
        if let Some(known) = self.lines.iter_mut().find(|known| known.id == line) {
            (known.voice, known.sure) = (voice, sure);
        }
        for told in self.entries.iter_mut().chain(&mut self.new) {
            if told.r#ref.as_deref() == Some(line)
                && let Some(sound) = told.heard.as_mut().and_then(|heard| heard.sound.as_mut())
            {
                (sound.voice, sound.sure) = (voice, sure);
            }
        }
        if (self.task_voices.remove(line).is_some() || has_work)
            && let Some(voice) = voice.filter(|_| !pai_msgs::HeardSound::a_guess(sure))
        {
            self.task_voices.insert(line.to_owned(), voice);
        }
    }

    /// The line that `work` came of, if whose voice it was is kept with it: not from before the last forget.
    pub(crate) fn line_of<'a>(&self, work: &'a pai_msgs::TaskWork) -> Option<&'a String> {
        let line = work.cause.as_ref()?;
        (work.goal.is_some() && work.line_us > self.forgot_us).then_some(line)
    }

    /// The number of the voice that said `line`, where that is no guess.
    pub(crate) fn voice_of(&self, line: &str) -> Option<u64> {
        let known = self.lines.iter().find(|known| known.id == line)?;
        known
            .voice
            .filter(|_| !pai_msgs::HeardSound::a_guess(known.sure))
    }

    /// Whether `line` was over before.
    pub(crate) fn was_heard(&self, line: &str) -> bool {
        (self.lines.iter()).any(|known| known.id == line && known.heard_us.is_some())
    }

    /// Who said `line` is known only now, or that nobody in view did, or that it wasn't whom its entry names: the entry
    /// says so from now on.
    pub(crate) fn said_by(
        &mut self,
        line: &str,
        by: &SaidBy,
        (face_n, person): (Option<u64>, Option<String>),
        not_by: Vec<u64>,
        at_us: u64,
    ) {
        let mut put_right = None;
        let mut its = (self.entries.iter_mut().chain(&mut self.new))
            .filter(|told| told.r#ref.as_deref() == Some(line));
        if let Some(entry) = its.find(|told| told.heard.is_some())
            && let Some(heard) = &mut entry.heard
        {
            let was = said_by(heard);
            heard.unseen = matches!(by, SaidBy::Unseen(_));
            heard.not_by = not_by;
            heard.seen_by = by.told();
            (heard.face, heard.who) = match by {
                SaidBy::Face { face, who, .. } => (Some(face.clone()), *who),
                _ => (None, None),
            };
            heard.person = person;
            entry.face = face_n.map(|n| HappenedFace { n, away_s: None });
            let is = said_by(heard);
            let what = match was {
                WhoSaid::CantTell => PutRightWhat::WhoSaidIt,
                _ => PutRightWhat::NotWhoSaidIt,
            };
            // Not numbered yet, it isn't told yet either.
            put_right =
                (was != is && entry.n > 0).then_some((PutsRight { n: entry.n, what }, entry.face));
        }
        if let Some((rights, face)) = put_right {
            self.rights(rights, at_us, face);
        }
    }

    /// `pai-call`'s last word on a line: in the line's own entry while that isn't told yet.
    pub(crate) fn judged(&mut self, verdict: &CallVerdict) {
        if !verdict.settled {
            self.taken_early(verdict);
            return;
        }
        let known = self.line(&verdict.line);
        known.call = HappenedCall::of(verdict);
        let told = known.called.replace(verdict.called).is_some();
        known.said_to = verdict.said_to;
        known.to_the_lamp = verdict.to_the_lamp();
        if told || known.heard_us.is_none() {
            return;
        }
        let its = self
            .new
            .iter_mut()
            .find(|new| new.r#ref.as_deref() == Some(&verdict.line) && new.heard.is_some());
        if let Some(heard) = its {
            if let Some(line) = &mut heard.heard {
                line.called = Some(verdict.called);
            }
            heard.said_to = verdict.said_to;
            heard.to_the_lamp = verdict.to_the_lamp();
            heard.call = HappenedCall::of(verdict);
            return;
        }
        self.new.push(Happened {
            judged: Some(verdict.called),
            said_to: verdict.said_to,
            to_the_lamp: verdict.to_the_lamp(),
            call: HappenedCall::of(verdict),
            ..entry(
                WorldEventKind::Judged,
                verdict.at_us,
                verdict.at_us,
                Some(verdict.line.clone()),
            )
        });
    }

    /// A line is taken for the lamp before that is settled: the first word of it stays. In its entry at once, also in one that was told:
    /// whoever waits for the lamp waits from now on.
    fn taken_early(&mut self, verdict: &CallVerdict) {
        let halts = (verdict.kind).filter(|kind| matches!(kind, CallKind::Stop | CallKind::Pause));
        let early = halts.or(verdict.called.open.then_some(CallKind::Start));
        if verdict.line.is_empty() || early.is_none() {
            return;
        }
        let known = self.line(&verdict.line);
        if known.called.is_some() || known.early.is_some() {
            return;
        }
        known.early = early;
        for told in self.entries.iter_mut().chain(&mut self.new) {
            if told.r#ref.as_ref() == Some(&verdict.line)
                && let Some(heard) = &mut told.heard
            {
                heard.early = early;
            }
        }
    }

    /// The last word on a line, once more by its better words: whether it says something else than the one told, which stands from
    /// now on.
    pub(crate) fn corrected(&mut self, verdict: &CallVerdict) -> bool {
        let known = self.line(&verdict.line);
        let was = known.to_the_lamp;
        let other = verdict.settled && was.is_some() && was != verdict.to_the_lamp();
        if other {
            known.called = None;
            self.judged(verdict);
        }
        other
    }

    /// What `pai-mind` decided: an answer whose words no record may have is told so with them. It is
    /// told before they are heard, and read here in any order.
    pub(crate) fn decision(&mut self, decision: &MindDecision, at_us: u64) {
        self.became(decision, at_us);
        let Some(why) = decision.withheld else { return };
        for id in std::iter::once(&decision.cause_id).chain(&decision.says) {
            if self.withheld.len() == LINES_KEPT {
                self.withheld.pop_front();
            }
            self.withheld.push_back((id.clone(), why));
        }
        let told = self.entries.iter_mut().chain(&mut self.new);
        for told in told.chain(&mut self.unheard) {
            let ask = told.r#ref.as_ref();
            if let Some(said) = &mut told.said {
                // A mark stays, though its name goes from the list in time.
                let why = why_withheld(&self.withheld, said.answers.as_ref(), ask);
                said.withheld = said.withheld.or(why);
            }
        }
    }

    /// The lines it was made of say what became of them. Told again as its words are over, it was made long before.
    fn became(&mut self, decision: &MindDecision, at_us: u64) {
        if decision.cause != MindCause::Line || decision.over.is_some() {
            return;
        }
        let of = || decision.also.iter().chain([&decision.cause_id]);
        let became = LineBecame {
            answered: decision.answered(),
            by_model: decision.model_answered(),
            together: match decision.also.is_empty() {
                true => Vec::new(),
                false => of().cloned().collect(),
            },
        };
        for id in of() {
            self.line(id).became = Some(became.clone());
        }
        let mut otherwise = Vec::new();
        for told in self.entries.iter_mut().chain(&mut self.new) {
            if told
                .r#ref
                .as_ref()
                .is_some_and(|id| of().any(|one| one == id))
                && let Some(heard) = &mut told.heard
            {
                let was = heard.became.replace(became.clone());
                // Whoever has taken that number learns of it by one of its own, as of better words (contract 0.585). Not numbered yet, it isn't told yet.
                if told.n > 0 && was.is_some_and(|was| was != became) {
                    let what = PutRightWhat::WhatBecame;
                    otherwise.push((PutsRight { n: told.n, what }, told.face));
                }
            }
        }
        for (rights, face) in otherwise {
            self.rights(rights, at_us, face);
        }
    }

    /// The lamp's words, as `voice/line` says them.
    pub(crate) fn said(&mut self, line: &SaidLine, at_us: u64) {
        let own_care = line.own == Some(OwnLine::Care);
        let text = if own_care || line.private_read {
            ""
        } else {
            line.text.trim()
        };
        if text.is_empty() && !own_care && !line.private_read {
            return;
        }
        let said = HappenedSaid {
            text: text.to_owned(),
            answers: line.answers.clone(),
            cut: line.cut,
            ended: None,
            source: Some(line.source),
            by: line.by,
            app: line.app.clone(),
            own: line.own,
            care: own_care,
            withheld: if line.private_read {
                Some(Withheld::PrivateRead)
            } else {
                // The line says it itself. Beside it stands what the mind decided, which may come sooner or later.
                (line.withheld).or_else(|| {
                    why_withheld(&self.withheld, line.answers.as_ref(), line.ask.as_ref())
                })
            },
        };
        let mut told = Happened {
            said: Some(said),
            ..entry(WorldEventKind::Said, at_us, at_us, line.ask.clone())
        };
        if let Some(ask) = &line.ask
            && let Some(at) = self.ends.iter().position(|(of, _, _)| of == ask)
            && let Some((ask, cut_us, ended)) = self.ends.remove(at)
        {
            if !self.cut_short(&mut told, cut_us, ended) {
                return;
            }
            self.told_with_its_words(ask);
        }
        self.said_us = [at_us, self.said_us[0]];
        self.new.push(told);
    }

    /// As [`apply_cut`], and what was written stays for the talk where not all of it was heard.
    fn cut_short(&mut self, told: &mut Happened, at_us: u64, end: HappenedCut) -> bool {
        let written = told.clone();
        let stays = apply_cut(told, at_us, end.clone());
        let text = |told: &Happened| told.said.as_ref().map(|said| said.text.clone());
        let written_out = text(&written).is_some_and(|text| !text.is_empty());
        if written_out && (!stays || text(&written) != text(told)) {
            let mut written = Happened { at_us, ..written };
            if let Some(said) = &mut written.said {
                (said.cut, said.ended) = (true, Some(end));
            }
            if self.unheard.len() == WorldHappened::UNHEARD_KEPT {
                self.unheard.pop_front();
            }
            self.unheard.push_back(written);
        }
        stays
    }

    /// The words told at `at_us` were cut before a sound of them.
    fn unsaid(&mut self, at_us: u64) {
        if self.said_us[0] == at_us {
            self.said_us[0] = self.said_us[1];
        }
    }

    /// The lamp has said something after `at_us` that was heard.
    pub(crate) fn said_since(&self, at_us: u64) -> bool {
        self.said_us[0] > at_us
    }

    fn told_with_its_words(&mut self, ask: String) {
        if self.cut.len() == LINES_KEPT {
            self.cut.pop_front();
        }
        self.cut.push_back(ask);
    }

    /// A cut read with its words is one entry. After publication the end keeps its own
    /// number too, for readers already past the announcement (contract 0.234).
    pub(crate) fn finish_say(&mut self, outcome: &RobotOutcome) {
        // A cut is measured on a single line. The enclosing talk has its own ask.
        // The voice can play a kept phrase and fail to make the rest. Its count
        // still tells us what was heard. The failure stays a separate outcome.
        let measured_failure = outcome.outcome == Went::Failed && outcome.heard.is_some();
        if outcome.verb() != RobotOutcome::SAY
            || !(outcome.outcome == Went::Cut || measured_failure)
        {
            return;
        }
        let ended = HappenedCut::from(outcome);
        let its =
            |told: &Happened| told.r#ref.as_ref() == Some(&outcome.ask) && told.said.is_some();
        if let Some(at) = self.new.iter().position(its) {
            let mut told = self.new[at].clone();
            let said_us = told.at_us;
            if self.cut_short(&mut told, outcome.at_us, ended) {
                self.new[at] = told;
                self.told_with_its_words(outcome.ask.clone());
            } else {
                self.unsaid(said_us);
                self.new.remove(at);
            }
            return;
        }
        if let Some(at) = self.entries.iter().position(its) {
            let mut told = self.entries[at].clone();
            let said_us = told.at_us;
            if self.cut_short(&mut told, outcome.at_us, ended) {
                self.entries[at] = told;
            } else {
                self.unsaid(said_us);
                self.entries.remove(at);
            }
            return;
        }
        if self.ends.len() == LINES_KEPT {
            self.ends.pop_front();
        }
        let end = (outcome.ask.clone(), outcome.at_us, ended);
        self.ends.push_back(end);
    }

    /// The act `id` was asked for in `by`. Told on another topic than its end, so either may be read first.
    pub(crate) fn asked(&mut self, id: &str, by: &str) {
        let mut told = self.entries.iter_mut().chain(&mut self.new);
        if let Some(went) = told
            .find(|told| told.went.is_some() && told.r#ref.as_deref() == Some(id))
            .and_then(|told| told.went.as_mut())
        {
            went.asked_by = Some(by.to_owned());
            return;
        }
        if self.asked.iter().any(|(ask, _)| ask == id) {
            return;
        }
        if self.asked.len() == LINES_KEPT {
            self.asked.pop_front();
        }
        self.asked.push_back((id.to_owned(), by.to_owned()));
    }

    /// In what a person asked for the act `id`, if anybody has said so.
    pub(crate) fn asked_by(&self, id: &str) -> Option<String> {
        let waits = self.asked.iter().find(|(ask, _)| ask == id);
        waits.map(|(_, by)| by.clone()).or_else(|| {
            let mut told = self.entries.iter().chain(&self.new);
            let told =
                told.find(|told| told.went.is_some() && told.r#ref.as_deref() == Some(id))?;
            told.went.as_ref()?.asked_by.clone()
        })
    }

    /// What an act came to.
    pub(crate) fn outcome(&mut self, outcome: &RobotOutcome) {
        let mut went = HappenedAct::from(outcome);
        if let Some(at) = self.asked.iter().position(|(id, _)| *id == outcome.ask) {
            went.asked_by = self.asked.remove(at).map(|(_, by)| by);
        }
        if let Some(at) = self.looked.iter().position(|(id, _)| *id == outcome.ask) {
            went.looks = self.looked.remove(at).map(|(_, looks)| looks);
        }
        self.new.push(Happened {
            went: Some(went),
            ..entry(
                WorldEventKind::Outcome,
                outcome.at_us,
                // When it was asked for: `took_ms` counts from there.
                outcome
                    .at_us
                    .saturating_sub(outcome.took_ms.saturating_mul(1_000)),
                Some(outcome.ask.clone()),
            )
        });
    }

    /// The ring showed `sign` until `until_us`. One that came of an ask is that ask's act, which has or gets its own entry:
    /// how it looked goes there. What its voice and a hand on its head showed is told by themselves.
    pub(crate) fn signed(&mut self, sign: LightSign, until_us: u64) {
        let LightSign {
            what: Some(what),
            since_us: Some(since_us),
            looks: Some(looks),
            of,
        } = sign
        else {
            return;
        };
        if matches!(what, SignWhat::Speaks | SignWhat::Hand) {
            return;
        }
        let Some(ask) = of else {
            self.new.push(Happened {
                sign: Some(HappenedSign { what, looks }),
                ..entry(WorldEventKind::Sign, until_us.max(since_us), since_us, None)
            });
            return;
        };
        let mut ends = self.entries.iter_mut().chain(&mut self.new);
        let its = ends.find(|told| told.went.is_some() && told.r#ref.as_ref() == Some(&ask));
        if let Some(went) = its.and_then(|told| told.went.as_mut()) {
            went.looks = Some(looks);
            return;
        }
        if self.looked.len() == LINES_KEPT {
            self.looked.pop_front();
        }
        self.looked.push_back((ask, looks));
    }

    /// Lets go of the ends of `act`'s pieces, and gives their asks.
    pub(crate) fn no_piece_of(&mut self, act: &str) -> Vec<String> {
        let mut asks = Vec::new();
        let mut keeps = |told: &Happened| {
            let cause = told.went.as_ref().and_then(|went| went.cause.as_deref());
            let of_it = cause == Some(act);
            asks.extend(told.r#ref.clone().filter(|_| of_it));
            !of_it
        };
        self.new.retain(&mut keeps);
        self.entries.retain(&mut keeps);
        asks
    }

    /// Memory forgot something at `at_us`. It doesn't say what, so every line and every word of the
    /// lamp's from before goes, and an answer to such a line when it comes.
    pub(crate) fn forget(&mut self, at_us: u64) {
        self.forgot_us = self.forgot_us.max(at_us);
        self.task_faces.clear();
        self.task_voices.clear();
        for told in self.entries.iter_mut().chain(&mut self.new) {
            told.person = None;
        }
    }

    /// The yes to see what somebody does at the desk is gone, and what they were seen at with it.
    pub(crate) fn doing_gone(&mut self) {
        self.entries.retain(|told| !told.is_of_doing());
        self.new.retain(|told| !told.is_of_doing());
    }

    /// The forget told at `told_us` is one of those let go for.
    pub(crate) fn knows(&mut self, told_us: u64) {
        self.knows_us = self.knows_us.max(Some(told_us));
    }

    fn known(&self, id: Option<&String>) -> Option<&Line> {
        self.lines.iter().find(|line| Some(&line.id) == id)
    }

    /// Said before the last forget, or about a line that was.
    fn is_forgotten(&self, told: &Happened) -> bool {
        let of_somebody = told
            .turned
            .is_some_and(|turned| turned.fact.is_of_somebody())
            || told.rights.is_some_and(|rights| rights.what.is_of_a_line());
        if of_somebody {
            return told.at_us <= self.forgot_us;
        }
        let line = match (&told.said, told.kind) {
            (Some(_), _) if told.since_us <= self.forgot_us => return true,
            (Some(said), _) => said.answers.as_ref(),
            (None, WorldEventKind::Heard | WorldEventKind::Judged) => told.r#ref.as_ref(),
            _ => return false,
        };
        let line_us = self.known(line).and_then(|line| line.heard_us);
        told.at_us <= self.forgot_us || line_us.is_some_and(|at| at <= self.forgot_us)
    }

    /// A talk and its lines have already been told by their words.
    fn told_by_its_words(&self, told: &Happened) -> bool {
        let Some(went) = &told.went else { return false };
        let cut = || {
            told.r#ref
                .as_ref()
                .is_some_and(|ask| self.cut.contains(ask))
        };
        went.is_speech() && (went.outcome == Went::Did || (went.outcome == Went::Cut && cut()))
    }

    /// Which goes first: the oldest, but for the newest [`WorldHappened::FOUND_KEPT`] finds.
    fn oldest(&self) -> usize {
        let finds = self.entries.iter().filter(|told| told.found.is_some());
        let mut over = finds.count().saturating_sub(WorldHappened::FOUND_KEPT);
        let goes = |told: &Happened| {
            let was = over;
            over -= usize::from(told.found.is_some() && over > 0);
            told.found.is_none() || was > 0
        };
        self.entries.iter().position(goes).unwrap_or(0)
    }

    /// The list is full. How somebody stood to the lamp and whom a line was for are of the moment, and some 4 in 10 of all entries at a
    /// full desk: the oldest of them goes before what somebody did or said, but for the newest [`OF_THE_MOMENT_KEPT`]. Else the
    /// oldest of all goes. Faces stay with the comings and goings they belong to, and the lamp's own acts as long as those, as it
    /// is asked why it did them (Bus on #13196).
    fn one_gives_way(&mut self) {
        let of_the_moment = |told: &Happened| {
            matches!(
                told.kind,
                WorldEventKind::Facing
                    | WorldEventKind::FacingAway
                    | WorldEventKind::Near
                    | WorldEventKind::MovedBack
                    | WorldEventKind::Judged
            )
        };
        let mut theirs = (self.entries.iter().enumerate()).filter(|(_, told)| of_the_moment(told));
        let oldest = theirs.next().map(|(at, _)| at);
        let at = oldest.filter(|_| theirs.count() >= OF_THE_MOMENT_KEPT);
        let Some(gone) = self.entries.remove(at.unwrap_or_else(|| self.oldest())) else {
            return;
        };
        // The line it was of stays, and says itself now whom it was for.
        if let Some(called) = gone.judged
            && let Some(line) = (self.entries.iter_mut())
                .find(|told| told.heard.is_some() && told.r#ref == gone.r#ref)
            && let Some(heard) = &mut line.heard
        {
            heard.called = Some(called);
            (line.said_to, line.to_the_lamp) = (gone.said_to, gone.to_the_lamp);
            line.call = gone.call;
        }
    }

    /// The list now: what is new is numbered in the order of its time.
    pub(crate) fn told(&mut self) -> WorldHappened {
        let mut entries = std::mem::take(&mut self.entries);
        // Of an answer told in pieces the end comes first, and its words later: it gives way to them.
        entries.retain(|told| !self.is_forgotten(told) && !self.told_by_its_words(told));
        self.entries = entries;
        let mut unheard = std::mem::take(&mut self.unheard);
        unheard.retain(|told| !self.is_forgotten(told));
        for said in unheard.iter_mut().filter_map(|told| told.said.as_mut()) {
            let of = self.known(said.answers.as_ref());
            said.care |= of.is_some_and(|line| line.care);
        }
        self.unheard = unheard;
        // Whatever went since the last time, before anything gives way: it was let go of on purpose, wherever that was done.
        for n in std::mem::take(&mut self.numbers) {
            if self.entries.iter().all(|told| told.n != n) {
                self.taken_back.push_back(n);
            }
        }
        while self.taken_back.len() > WorldHappened::ENTRIES_MOST + WorldHappened::FOUND_KEPT {
            self.taken_back.pop_front();
        }
        let mut new = std::mem::take(&mut self.new);
        new.retain(|told| !self.is_forgotten(told) && !self.told_by_its_words(told));
        new.sort_by_key(|told| told.at_us);
        for mut told in new {
            if let Some(said) = &mut told.said {
                let of = self.known(said.answers.as_ref());
                said.care |= of.is_some_and(|line| line.care);
            }
            let told = Happened {
                n: self.n + 1,
                ..told
            };
            // One that is no entry is left out by itself: the list's reader refuses a list with it.
            if told.check().is_ok() {
                self.n = told.n;
                self.entries.push_back(told);
            } else {
                // Its kind alone: why it was refused may quote what it says. A fact that is lost has to show somewhere.
                eprintln!(
                    "pai-world: an entry of what happened was refused: {:?}",
                    told.kind
                );
            }
        }
        let words =
            |entries: &VecDeque<Happened>| entries.iter().map(Happened::words).sum::<usize>();
        // The finds that stay have places of their own: what was said reaches as far back as without them.
        let finds = self.entries.iter().filter(|told| told.found.is_some());
        let most = WorldHappened::ENTRIES_MOST + finds.count().min(WorldHappened::FOUND_KEPT);
        while self.entries.len() > most {
            self.one_gives_way();
        }
        while self.entries.len() > 1 && words(&self.entries) > WorldHappened::WORDS_MOST {
            self.entries.remove(self.oldest());
        }
        self.numbers = self.entries.iter().map(|told| told.n).collect();
        WorldHappened {
            taken_back: self.taken_back.iter().copied().collect(),
            unheard: self.unheard.iter().cloned().collect(),
            task_faces: self.task_faces.clone(),
            task_voices: self.task_voices.clone(),
            picture: self.picture,
            n: self.n,
            entries: self.entries.iter().cloned().collect(),
            forgot_us: self.knows_us,
            forgot_mark: self.mark.clone(),
        }
    }
}
