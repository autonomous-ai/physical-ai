//! `world/state`'s `happened` (#12831): what happened, each once and in order, with the words.
//! It is put together here and judged nowhere. The entries are in memory alone; a forget takes out
//! what was said before it.
use crate::speaker::SaidBy;
use pai_msgs::memory_record::Withheld;
use pai_msgs::{
    Actor, CallVerdict, Called, Happened, HappenedAct, HappenedCut, HappenedFace, HappenedLine,
    HappenedSaid, HearingLine, LineSource, MindDecision, OwnLine, RobotOutcome, SaidLine,
    SoundGuess, Went, WorldEventKind, WorldHappened, WorldPicture,
};
use std::collections::VecDeque;

/// The lines remembered by their ids, without a word: to tell one once, and to know its judgment
/// and whether an answer to it may still be told. More than the entries kept.
const LINES_KEPT: usize = 128;

/// What is known of a line beside its words.
#[derive(Debug, Default)]
struct Line {
    id: String,
    /// When it was over, once it was read.
    heard_us: Option<u64>,
    care: bool,
    /// `pai-call`'s settled word, and whether an entry has told it.
    called: Option<Called>,
}

/// The list, and what came since it was last told.
#[derive(Debug, Default)]
pub(crate) struct List {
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
    /// The asks whose cut end is told with their words.
    cut: VecDeque<String>,
    /// What was said by then goes: when the last forget was read here.
    forgot_us: u64,
    /// The forget this knows of, by the time memory gave it ([`WorldHappened::forgot_us`]).
    knows_us: Option<u64>,
    picture: Option<WorldPicture>,
}

fn entry(kind: WorldEventKind, at_us: u64, since_us: u64, reference: Option<String>) -> Happened {
    Happened {
        n: 0,
        kind,
        at_us,
        since_us: since_us.min(at_us),
        r#ref: reference,
        face: None,
        heard: None,
        judged: None,
        said: None,
        went: None,
        sounded_like: Vec::new(),
        goes_on: false,
    }
}

fn is_say(what: &str) -> bool {
    what == "say" || what.starts_with("say.")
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
        face: Option<HappenedFace>,
    ) {
        self.new.push(Happened {
            face,
            ..entry(kind, at_us, since_us, reference)
        });
    }

    /// A sound, and what it was like. One that wasn't sudden takes the place of the last such one, its own beginning too:
    /// somebody who types all day is one entry, with when it was heard last.
    pub(crate) fn sound(
        &mut self,
        kind: WorldEventKind,
        at_us: u64,
        since_us: u64,
        sounded_like: Vec<SoundGuess>,
        goes_on: bool,
    ) {
        let of = |list: &[SoundGuess], other: &[SoundGuess]| {
            (list.first()).is_some_and(|surest| other.iter().any(|one| one.name == surest.name))
        };
        let like = |told: &Happened| {
            told.kind == WorldEventKind::Sound
                && (of(&told.sounded_like, &sounded_like) || of(&sounded_like, &told.sounded_like))
        };
        if kind == WorldEventKind::Sound {
            self.entries.retain(|told| !like(told));
            self.new.retain(|told| !like(told));
        }
        self.new.push(Happened {
            sounded_like,
            goes_on,
            ..entry(kind, at_us, since_us, None)
        });
    }

    /// A line that is over, and who said it when that is known. The voice says one again when
    /// `pai-call` comes back: it was said once.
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
        if known.heard_us.is_some() {
            return;
        }
        known.heard_us = Some(at_us);
        known.care = line.care;
        let heard = HappenedLine {
            words: line.words.clone(),
            who: line.who,
            face: line.face.clone(),
            person,
            unseen,
            faced: line.faced,
            called: known.called,
            opened: line.opened,
            sound: line.sound,
            care: line.care,
            words_unknown: line.words_unknown,
        };
        self.new.push(Happened {
            face: face_n.map(|n| HappenedFace { n, away_s: None }),
            heard: Some(heard),
            ..entry(
                WorldEventKind::Heard,
                at_us,
                line.start_us,
                Some(line.line.clone()),
            )
        });
    }

    /// Whether `line` was over before.
    pub(crate) fn was_heard(&self, line: &str) -> bool {
        (self.lines.iter()).any(|known| known.id == line && known.heard_us.is_some())
    }

    /// Who said `line` is known only now, or that nobody in view did: its own entry says so, when it named
    /// nobody.
    pub(crate) fn said_by(
        &mut self,
        line: &str,
        by: &SaidBy,
        face_n: Option<u64>,
        person: Option<String>,
    ) {
        let mut its = (self.entries.iter_mut().chain(&mut self.new))
            .filter(|told| told.r#ref.as_deref() == Some(line));
        let entry = its.find(|told| {
            told.heard
                .as_ref()
                .is_some_and(|heard| heard.face.is_none())
        });
        if let Some(entry) = entry
            && let Some(heard) = &mut entry.heard
        {
            heard.unseen = *by == SaidBy::Unseen;
            if let SaidBy::Face { face, who, .. } = by {
                (heard.face, heard.who, heard.person) = (Some(face.clone()), *who, person);
                entry.face = face_n.map(|n| HappenedFace { n, away_s: None });
            }
        }
    }

    /// `pai-call`'s last word on a line: in the line's own entry while that isn't told yet.
    pub(crate) fn judged(&mut self, verdict: &CallVerdict) {
        if !verdict.settled {
            return;
        }
        let known = self.line(&verdict.line);
        let told = known.called.replace(verdict.called).is_some();
        if told || known.heard_us.is_none() {
            return;
        }
        let its = self
            .new
            .iter_mut()
            .filter(|new| new.r#ref.as_deref() == Some(&verdict.line))
            .find_map(|new| new.heard.as_mut());
        if let Some(heard) = its {
            heard.called = Some(verdict.called);
            return;
        }
        self.new.push(Happened {
            judged: Some(verdict.called),
            ..entry(
                WorldEventKind::Judged,
                verdict.at_us,
                verdict.at_us,
                Some(verdict.line.clone()),
            )
        });
    }

    /// What `pai-mind` decided: an answer whose words no record may have is told so with them. It is
    /// told before they are heard, and read here in any order.
    pub(crate) fn decision(&mut self, decision: &MindDecision) {
        let Some(why) = decision.withheld else { return };
        for id in std::iter::once(&decision.cause_id).chain(&decision.says) {
            if self.withheld.len() == LINES_KEPT {
                self.withheld.pop_front();
            }
            self.withheld.push_back((id.clone(), why));
        }
        for told in self.entries.iter_mut().chain(&mut self.new) {
            let ask = told.r#ref.as_ref();
            if let Some(said) = &mut told.said {
                // A mark stays, though its name goes from the list in time.
                let why = why_withheld(&self.withheld, said.answers.as_ref(), ask);
                said.withheld = said.withheld.or(why);
            }
        }
    }

    /// The lamp's words, as `voice/line` says them.
    pub(crate) fn said(&mut self, line: &SaidLine, at_us: u64) {
        let own_care = line.own == Some(OwnLine::Care);
        let text = if own_care { "" } else { line.text.trim() };
        if text.is_empty() && !own_care {
            return;
        }
        let ended = line.ask.as_ref().filter(|_| line.cut).and_then(|ask| {
            let at = self.ends.iter().position(|(of, _, _)| of == ask)?;
            self.ends.remove(at)
        });
        let (ended, at_us) = match ended {
            Some((ask, cut_us, ended)) => {
                self.told_with_its_words(ask);
                (Some(ended), cut_us.min(at_us))
            }
            None => (None, at_us),
        };
        let said = HappenedSaid {
            text: text.to_owned(),
            answers: line.answers.clone(),
            cut: line.cut,
            ended,
            by: line.by,
            app: line.app.clone(),
            own: line.own,
            care: own_care,
            withheld: why_withheld(&self.withheld, line.answers.as_ref(), line.ask.as_ref()),
        };
        self.new.push(Happened {
            said: Some(said),
            ..entry(WorldEventKind::Said, at_us, at_us, line.ask.clone())
        });
    }

    fn told_with_its_words(&mut self, ask: String) {
        if self.cut.len() == LINES_KEPT {
            self.cut.pop_front();
        }
        self.cut.push_back(ask);
    }

    /// The lamp's words were cut: how, for the entry that tells them. Its words not here yet, the end
    /// waits for them; told already, it is an entry of its own, as nothing told is changed.
    fn words_cut(&mut self, outcome: &RobotOutcome) {
        let ended = HappenedCut::from(outcome);
        let its = self.new.iter_mut().find(|new| {
            new.r#ref.as_ref() == Some(&outcome.ask) && new.said.as_ref().is_some_and(|s| s.cut)
        });
        if let Some(new) = its {
            new.at_us = new.at_us.min(outcome.at_us);
            new.since_us = new.at_us;
            if let Some(said) = &mut new.said {
                said.ended = Some(ended);
            }
            self.told_with_its_words(outcome.ask.clone());
            return;
        }
        if self.ends.len() == LINES_KEPT {
            self.ends.pop_front();
        }
        let end = (outcome.ask.clone(), outcome.at_us, ended);
        self.ends.push_back(end);
    }

    /// What an act came to.
    pub(crate) fn outcome(&mut self, outcome: &RobotOutcome) {
        if is_say(&outcome.what) && outcome.outcome == Went::Cut {
            self.words_cut(outcome);
        }
        self.new.push(Happened {
            went: Some(HappenedAct::from(outcome)),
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

    /// Memory forgot something at `at_us`. It doesn't say what, so every line and every word of the
    /// lamp's from before goes, and an answer to such a line when it comes.
    pub(crate) fn forget(&mut self, at_us: u64) {
        self.forgot_us = self.forgot_us.max(at_us);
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
        // What was heard goes with a forget, words or not.
        if !told.sounded_like.is_empty() {
            return told.at_us <= self.forgot_us;
        }
        let line = match (&told.said, told.kind) {
            (Some(said), _) => said.answers.as_ref(),
            (None, WorldEventKind::Heard | WorldEventKind::Judged) => told.r#ref.as_ref(),
            _ => return false,
        };
        let line_us = self.known(line).and_then(|line| line.heard_us);
        told.at_us <= self.forgot_us || line_us.is_some_and(|at| at <= self.forgot_us)
    }

    /// The words of this say were told by its `said`: its end adds nothing. An act named after a
    /// line's source is `outcome.rs`' own, made from the `voice/line` that told the words.
    fn told_by_its_words(&self, told: &Happened) -> bool {
        let Some(went) = &told.went else { return false };
        let of_a_line = || {
            went.who == Actor::Voice
                && serde_json::from_value::<LineSource>(went.what.as_str().into()).is_ok()
        };
        if matches!(went.outcome, Went::Did | Went::Cut) && of_a_line() {
            return true;
        }
        let cut = || {
            told.r#ref
                .as_ref()
                .is_some_and(|ask| self.cut.contains(ask))
        };
        is_say(&went.what) && (went.outcome == Went::Did || (went.outcome == Went::Cut && cut()))
    }

    /// The list now: what is new is numbered in the order of its time.
    pub(crate) fn told(&mut self) -> WorldHappened {
        let mut entries = std::mem::take(&mut self.entries);
        // Of an answer told in pieces the end comes first, and its words later: it gives way to them.
        entries.retain(|told| !self.is_forgotten(told) && !self.told_by_its_words(told));
        self.entries = entries;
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
            }
        }
        let words =
            |entries: &VecDeque<Happened>| entries.iter().map(Happened::words).sum::<usize>();
        while self.entries.len() > WorldHappened::ENTRIES_MOST
            || (self.entries.len() > 1 && words(&self.entries) > WorldHappened::WORDS_MOST)
        {
            self.entries.pop_front();
        }
        WorldHappened {
            picture: self.picture,
            n: self.n,
            entries: self.entries.iter().cloned().collect(),
            forgot_us: self.knows_us,
        }
    }
}
