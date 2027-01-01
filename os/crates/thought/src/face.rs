//! Whether somebody near smiles or laughs, or looks at the lamp as they turn to it. A question of its own, of the newest picture alone (`them.md`; the product owner on
//! #13196, 30 December: "less, but don't lose anything").
//!
//! The small look ([`crate::describe`]) sees a smile as well and writes it into its prose, where no program reads it. As a line more of that question it got lost: beside an
//! older picture it is asked what is *new*, and of a face that goes on it says "no" (print 4543). By one picture a smile or a laugh was found 40 times in 40, the same both
//! times 66 times in 66, and wrongly in 5 of 86 pictures of somebody who only talks (prints 4548 and 4551).
//!
//! The question offers "tired" and "sad" as well, and nothing is made of them here: it said so of 27 of those 86, every third ordinary face. They stay in the question as it was counted
//! with them: with fewer words to choose from it may say "smiles" of whom it calls tired now.
use crate::another::Grey;
use crate::record::labelled;
use crate::stream::{Call, Frame, Turned, View, quoted, turned_to_it, with_pictures};
use pai_mind::model::{A_WORD, Ask, Model};
use serde_json::json;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

/// What the model is asked (`deploy/robots/lamp/thought/them.md`).
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/them.md");

/// What it makes something of. A smile and a laugh are one thing to have noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Noticed {
    LooksAtIt,
    Glad,
}

impl Noticed {
    /// By the words that the question offers, and which it is; anything else is none, also "looks at the screen".
    fn of(part: &str) -> Option<(Self, String)> {
        let mut words = part
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_ascii_lowercase);
        let word = words.next()?;
        let what = match word.as_str() {
            "smiles" | "laughs" => Self::Glad,
            "looks" if words.next()? == "at" && words.next()? == "you" => Self::LooksAtIt,
            _ => return None,
        };
        Some((what, word))
    }
}

/// The parts of the line, each with its word and all that it says: a comma in brackets parts nothing.
fn noticed(line: &str) -> Vec<(Noticed, String, &str)> {
    let mut deep = 0_usize;
    line.split(|c: char| {
        match c {
            '(' => deep += 1,
            ')' => deep = deep.saturating_sub(1),
            _ => {}
        }
        c == ',' && deep == 0
    })
    .filter_map(|part| {
        let (what, word) = Noticed::of(part)?;
        Some((what, word, part.trim_matches([' ', '"'])))
    })
    .collect()
}

/// What it says: behind its `them:`, or its last line whole, as it left the label out in 194 of 218 answers. None where it says nothing, and then nothing is known.
fn read(answer: &str) -> Option<&str> {
    let mut lines = answer.lines().map(str::trim);
    let line = lines.rfind(|line| !line.is_empty() && !line.starts_with("```"))?;
    Some(match labelled(line) {
        Some((label, rest)) if label == "them" => rest,
        _ => line,
    })
}

/// By how much wider than usual a mouth is a reason to look at a face: counted over four films, 33 of 36 smiles at 91 questions an hour with somebody near
/// (`mouth_width_asks.py`, #13392). What it is that shows there the picture tells, never this.
const WIDER: f32 = 0.16;
/// The looks before a face has a usual, and the most that are kept: some twenty minutes.
const LEAST_WIDTHS: usize = 20;
const MOST_WIDTHS: usize = 4800;

/// The mouth of the one face the eyes measure: its width over the distance between the eyes, so that near and far are alike.
struct Mouth {
    /// Whose it is, as `people[].track` has it. Another one is another face, whose usual nobody knows yet.
    track: String,
    widths: VecDeque<f32>,
    at_us: u64,
    /// Since when it is wider than usual, and whether a picture of that has been asked of.
    wide_us: Option<u64>,
    asked: bool,
}

impl Mouth {
    fn new(track: &str) -> Self {
        Self {
            track: track.to_owned(),
            widths: VecDeque::new(),
            at_us: 0,
            wide_us: None,
            asked: false,
        }
    }

    /// One look's width. The middle one of the last three counts, so that no single misread look does.
    fn is(&mut self, width: f32, at_us: u64) {
        if self.widths.len() == MOST_WIDTHS {
            self.widths.pop_front();
        }
        self.widths.push_back(width);
        self.at_us = at_us;
        if self.widths.len() < LEAST_WIDTHS {
            return;
        }
        let now = middle(self.widths.iter().rev().take(3));
        let usual = middle(self.widths.iter());
        if self.wide_us.is_none() && now >= usual * (1.0 + WIDER) {
            (self.wide_us, self.asked) = (Some(at_us), false);
        } else if self.wide_us.is_some() && now < usual * (1.0 + WIDER / 2.0) {
            self.wide_us = None;
        }
    }

    /// Whether it tells at `now_us` when to look: it has a usual, and the eyes still measure it.
    fn tells(&self, now_us: u64) -> bool {
        let every = crate::describe::EVERY.as_micros() as u64;
        self.widths.len() >= LEAST_WIDTHS && now_us.saturating_sub(self.at_us) < every
    }
}

/// The middle one of `widths`, which are never none.
fn middle<'a>(widths: impl Iterator<Item = &'a f32>) -> f32 {
    let mut widths: Vec<f32> = widths.copied().collect();
    let half = widths.len() / 2;
    *widths.select_nth_unstable_by(half, f32::total_cmp).1
}

/// What it noticed that it hadn't before.
#[derive(Clone, PartialEq, Eq)]
pub struct New {
    /// In the model's own words, with whom it says it of.
    pub words: String,
    /// Whether that is a reason to think: another word for what it had noticed is told alone.
    pub begins: bool,
    /// Whether that reason is only that they look at it: nobody smiles or laughs who didn't before. The next of them begins none until something else has ([`crate::stream`]).
    pub glance: bool,
    /// Whether `words` say nothing but that.
    pub only_looks: bool,
    /// Who had turned to it as it asked: their visit, and memory's id where it knows them.
    pub who: Turned,
    /// They look at it still, in the same turn, as it looks at them once more: whoever does waits for something ([`Faces::looks_on`]).
    pub waits: bool,
    /// Somebody has talked since that turn: whoever rests their eyes on it while another talks listens, and waits for nothing (the PM on #13392, 1 January).
    pub amid_talk: bool,
    /// When the picture was taken.
    pub at_us: u64,
}

impl New {
    /// As the stream is told it. A guess by one picture: said to somebody's face as a fact it would hurt.
    pub fn told(&self) -> String {
        if self.waits {
            return "somebody still looks at you, as you look at them once more: by two pictures, so you may be wrong".to_owned();
        }
        format!(
            "you looked at who is there, and by that one picture it seems to you, and you may be wrong: \"{}\"",
            quoted(&self.words)
        )
    }
}

/// Never its words.
impl std::fmt::Debug for New {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (bytes, begins, at_us) = (self.words.len(), self.begins, self.at_us);
        write!(f, "New({bytes} bytes, begins {begins}, at {at_us})")
    }
}

/// What the questions cost since last asked: for the journal, never their words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    pub asked: u32,
    /// Of those, as somebody had turned to it.
    pub turned: u32,
    /// And as a mouth had become wider than usual.
    pub wider: u32,
    /// Answers with something it hadn't noticed before, and of those the ones that begin a thought.
    pub new: u32,
    pub begun: u32,
    pub failed: u32,
    pub longest_ms: u64,
}

struct Running {
    about: Option<pai_ipc::day_record::About>,
    call: Call,
    at_us: u64,
    asked: Instant,
    grey: Option<Grey>,
    /// Somebody had turned to it, and nothing had said yet whether at the lamp.
    turned: bool,
    /// The clock would have asked as well: as long behind the last one as a glance is over by.
    due: bool,
}

/// Looks at whoever is near, one picture at a time.
pub struct Faces {
    model: Arc<dyn Model>,
    /// Whether the model has answered since [`Self::model_answered`] was last asked.
    model_answered: bool,
    running: Option<Running>,
    began_us: Option<u64>,
    /// Whether anybody is near by the world's word: whoever is further off has no face to read.
    near: bool,
    /// Since when somebody is turned to it whom no answer has said yet to look at it; and whether a picture of that has been asked of.
    turned_us: Option<u64>,
    turn_asked: bool,
    /// Who that was.
    who_turned: Turned,
    /// Who looked at it by the last answer to their turn, until they have turned away or were told of as waiting; and what is to be told of that.
    looking: Turned,
    waits: Option<New>,
    /// Whether somebody has talked since the first of them turned to it.
    talked: bool,
    /// Whether somebody near may be turned to it: not where all who are near are seen turned away. Whom the eyes can't tell of may.
    may_be_turned: bool,
    /// Nobody was here as it last looked: whoever comes now begins a thought, and that one sees how they look.
    was_empty: bool,
    /// Whether they are more than one: the eyes measure the mouth of the largest face alone.
    several: bool,
    /// The passing ids that the eyes gave each face, with its track: they give a face lost for a moment another id, and the world knows whose it is.
    tracks: Vec<(String, String)>,
    mouth: Option<Mouth>,
    /// The last question had no answer: the clock asks again, whatever had begun it.
    failed: bool,
    /// The last picture it had an answer to, small and grey: nothing else in it, nothing else in a face.
    answered: Option<Grey>,
    /// What the last answer noticed, until one says that it is over or nobody is here.
    noticed: Vec<(Noticed, String)>,
    asked: Option<(Ask, u64, bool)>,
    cost: Cost,
}

impl Faces {
    pub fn new(model: Arc<dyn Model>) -> Self {
        Self {
            model,
            model_answered: false,
            running: None,
            began_us: None,
            near: false,
            turned_us: None,
            turn_asked: false,
            who_turned: Turned::new(),
            looking: Turned::new(),
            waits: None,
            talked: false,
            may_be_turned: false,
            was_empty: false,
            several: false,
            tracks: Vec::new(),
            mouth: None,
            failed: false,
            answered: None,
            noticed: Vec::new(),
            asked: None,
            cost: Cost::default(),
        }
    }

    /// Who is there at `now_us`, and whether somebody `turned` to it just now ([`crate::describe::Describer::turns`]).
    pub fn in_view(&mut self, view: &View, turned: bool, now_us: u64) {
        let people = || view.world["people"].as_array().into_iter().flatten();
        let near = || people().filter(|one| one["near"] == true);
        self.near = near().next().is_some();
        self.may_be_turned = near().any(|one| one["turned"] != "away");
        self.several = near().nth(1).is_some();
        self.tracks = people()
            .filter_map(|one| Some((one["ids"].as_array()?, one["track"].as_str()?)))
            .flat_map(|(ids, track)| ids.iter().filter_map(move |id| Some((id.as_str()?, track))))
            .map(|(id, track)| (id.to_owned(), track.to_owned()))
            .collect();
        // A smile is over once they have turned away: nobody asks for its end then. With no face at all for a moment it isn't.
        if self.near && !self.may_be_turned {
            self.noticed.clear();
        }
        if turned {
            (self.turned_us, self.turn_asked) = (Some(now_us), false);
            self.talked &= !self.looking.is_empty();
            // Only who has just turned: whoever looks at it already is faced too, and a newcomer's look is none of theirs (Reviewer 4 on #13392, 1 January).
            self.who_turned = turned_to_it(&view.world);
            let looking = &self.looking;
            (self.who_turned).retain(|(visit, _)| !looking.iter().any(|(of, _)| of == visit));
        }
        self.talked |= view.world["someone_talking"] == true;
        // Whom the eyes can't tell of for a moment hasn't turned away.
        if people().all(|one| one["turned"] == "away") {
            self.turned_us = None;
        }
        // Whom the eyes have lost isn't looking any more, as far as anybody knows.
        self.looking.retain(|(visit, _)| {
            people().any(|one| one["turned"] != "away" && one["visit"]["id"] == **visit)
        });
        if view.nobody_here && !view.sees_somebody() {
            (self.noticed, self.turned_us, self.answered) = (Vec::new(), None, None);
            self.was_empty = true;
            self.mouth = None;
        } else if std::mem::take(&mut self.was_empty) {
            // A question of its own as they come asks what the thought that begins then sees by itself: 37 of 38 who smiled it named, and 2 of 37 who only talked it called smiling
            // (print 4731, Light on #13392, 1 January). So the clock counts from there, as if it had just asked. Whoever turns to it is looked at all the same.
            self.began_us = Some(now_us);
        }
    }

    /// One look of the eyes, as `humans/faces/mouth` has it: of a face it couldn't measure it says nothing.
    pub fn mouths(&mut self, look: &pai_bus::Message) {
        let look = look.parse::<pai_msgs::FacesMouth>().ok();
        if let Some(look) = look.filter(|look| look.check().is_ok()) {
            for face in &look.faces {
                self.mouth(&face.id, face.width, look.at_us);
            }
        }
    }

    /// How wide the mouth of the face `id` was in a look at `at_us`, over the distance between its eyes. A reason to look, and never told as anything.
    /// One of a face that the world doesn't list yet is passed over: whose usual it belongs to isn't known.
    fn mouth(&mut self, id: &str, width: f32, at_us: u64) {
        if !width.is_finite()
            || self
                .mouth
                .as_ref()
                .is_some_and(|mouth| at_us <= mouth.at_us)
        {
            return;
        }
        let Some((_, track)) = self.tracks.iter().find(|(its, _)| its == id) else {
            return;
        };
        if self
            .mouth
            .as_ref()
            .is_none_or(|mouth| mouth.track != *track)
        {
            self.mouth = Some(Mouth::new(track));
        }
        if let Some(mouth) = &mut self.mouth {
            mouth.is(width, at_us);
        }
    }

    /// Whether the clock may ask: not where the mouth tells when to look. It asks on for more than one of them, for a face without a usual, behind a
    /// question that failed, whether a smile is over once the mouth is as usual, as whoever smiles and talks goes wide and narrow in one smile, and whether
    /// whoever looks at it looks on: who waits keeps their mouth as it is (Moves on #13392, 1 January).
    fn goes_by_the_clock(&self, now_us: u64) -> bool {
        let Some(mouth) = self.mouth.as_ref().filter(|mouth| mouth.tells(now_us)) else {
            return true;
        };
        let smiles_on = !self.noticed.is_empty() && mouth.wide_us.is_none();
        self.several || self.failed || smiles_on || !self.looking.is_empty()
    }

    /// A new picture at `now_us`: asked of while somebody is near who isn't seen turned away, once in [`crate::describe::EVERY`] and only where it shows
    /// something else than the last one, unless their mouth tells when ([`Self::mouth`]); at once where somebody has turned to it or their mouth has become
    /// wider, and then of no picture from before that. Whether it is.
    pub fn show(&mut self, frame: &Frame, now_us: u64) -> bool {
        let every = crate::describe::EVERY.as_micros() as u64;
        let due = (self.began_us).is_none_or(|began| now_us.saturating_sub(began) >= every);
        let turn = self.turned_us.filter(|_| !self.turn_asked);
        let turned = turn.is_some_and(|since| frame.at_us >= since);
        let wide = self.mouth.as_ref().filter(|mouth| !mouth.asked);
        let wider = self.may_be_turned
            && (wide.and_then(|mouth| mouth.wide_us)).is_some_and(|since| frame.at_us >= since);
        let by_the_clock =
            due && self.may_be_turned && turn.is_none() && self.goes_by_the_clock(now_us);
        if self.running.is_some() || !self.near || !(turned || wider || by_the_clock) {
            return false;
        }
        let grey = Grey::of(&frame.jpeg);
        let same = (self.answered.as_ref().zip(grey.as_ref()))
            .is_some_and(|(last, newest)| newest.differs(last) == 0);
        if same && !turned && !wider {
            // Nothing else is in the picture: what the last answer said holds, and nobody is asked.
            self.looks_on(frame.at_us);
            return false;
        }
        let ask = Ask {
            messages: vec![
                json!({"role": "system", "content": PROMPT.trim()}),
                json!({"role": "user", "content": with_pictures("What you see now:", &[&frame.data_url()])}),
            ],
            ..Ask::default()
        }
        .of("how somebody seems", A_WORD);
        self.asked = Some((ask.clone(), frame.at_us, turned));
        self.turn_asked |= turned;
        if let Some(mouth) = &mut self.mouth {
            mouth.asked |= mouth.wide_us.is_some_and(|since| frame.at_us >= since);
        }
        self.running = Some(Running {
            about: None,
            call: Call::start(&self.model, ask, crate::describe::WITHIN),
            at_us: frame.at_us,
            asked: Instant::now(),
            grey,
            turned: self.turned_us.is_some_and(|since| frame.at_us >= since),
            due,
        });
        self.cost.asked += 1;
        self.cost.turned += u32::from(turned);
        self.cost.wider += u32::from(wider && !turned);
        // A smile right behind a glance doesn't put off when it looks whether the glance goes on.
        if due || turned || self.looking.is_empty() {
            self.began_us = Some(now_us);
        }
        true
    }

    /// What it has just asked, once, for the day's record: the question, when its picture was taken, and whether for somebody who turned.
    pub fn newly_asked(&mut self) -> Option<(Ask, u64, bool)> {
        self.asked.take()
    }

    /// Where the answer to that is written down too.
    pub fn is_recorded(&mut self, about: Option<pai_ipc::day_record::About>) {
        if let Some(running) = &mut self.running {
            running.about = about;
        }
    }

    /// Whether the model has answered such a question since this was last asked, as [`crate::describe::Describer::model_answered`].
    pub fn model_answered(&mut self) -> bool {
        std::mem::take(&mut self.model_answered)
    }

    /// What the answer noticed that it hadn't before, once it has come.
    pub fn taken(&mut self) -> Option<New> {
        if let Some(waits) = self.waits.take() {
            (self.cost.new, self.cost.begun) = (self.cost.new + 1, self.cost.begun + 1);
            return Some(waits);
        }
        let answer = self.running.as_mut()?.call.taken()?;
        self.model_answered |= answer.is_ok();
        let running = self.running.take()?;
        let took_ms = running.asked.elapsed().as_millis() as u64;
        self.cost.longest_ms = self.cost.longest_ms.max(took_ms);
        if let Some(about) = &running.about {
            let (how, text, why) = match &answer {
                Ok(text) => ("whole", Some(text.as_str()), None),
                Err(why) => ("failed", None, Some(why.as_str())),
            };
            let took = (took_ms, running.call.came());
            crate::day_rows::came_back(about, pai_mind::clock::now_us(), took, how, text, why);
        }
        let line = answer.as_deref().ok().and_then(read);
        self.failed = line.is_none();
        let Some(line) = line else {
            self.cost.failed += 1;
            return None;
        };
        self.answered = running.grey;
        let new = self.notices(line, (running.turned, running.due), running.at_us);
        let new = new.or_else(|| self.waits.take())?;
        self.cost.new += 1;
        self.cost.begun += u32::from(new.begins);
        Some(new)
    }

    /// Once more it has looked at somebody whose look at it goes on since the last time. A glance is over by then; whoever still looks waits for something, and is too polite to cut in (the PM, Echo and
    /// Touch on #13392, 1 January). Once for each time they turn.
    fn looks_on(&mut self, at_us: u64) {
        if self.looking.is_empty() {
            return;
        }
        self.waits = Some(New {
            words: "looks at you".to_owned(),
            begins: true,
            glance: true,
            only_looks: true,
            who: std::mem::take(&mut self.looking),
            waits: true,
            amid_talk: self.talked,
            at_us,
        });
    }

    /// What `line` has that the answer before it hadn't. That somebody looks at the lamp counts only where the eyes say so as well, `turned`, and once for each time they
    /// turn: by a picture alone it said so of 3 of 8 who did, and the eyes can't tell the lamp from the screen behind it.
    fn notices(&mut self, line: &str, (turned, due): (bool, bool), at_us: u64) -> Option<New> {
        let mut now = noticed(line);
        let looks = now.iter().any(|(what, ..)| *what == Noticed::LooksAtIt);
        if looks && !turned && due {
            self.looks_on(at_us);
        }
        now.retain(|(what, ..)| *what != Noticed::LooksAtIt || turned && self.turned_us.is_some());
        if now.iter().any(|(what, ..)| *what == Noticed::LooksAtIt) {
            self.turned_us = None;
            // Beside whoever looks at it already: somebody else's look doesn't end theirs (Reviewer 4 on #13392, 1 January).
            for one in &self.who_turned {
                if !self.looking.iter().any(|(visit, _)| *visit == one.0) {
                    self.looking.push(one.clone());
                }
            }
        }
        let has = |kind: Noticed| {
            let had = self.noticed.iter().any(|(had, _)| *had == kind);
            !had && now.iter().any(|(what, ..)| *what == kind)
        };
        let (looks, glad) = (has(Noticed::LooksAtIt), has(Noticed::Glad));
        let new: Vec<_> = (now.iter())
            .filter(|(_, word, _)| !self.noticed.iter().any(|(_, had)| had == word))
            .collect();
        let only_looks = (new.iter()).all(|(what, ..)| *what == Noticed::LooksAtIt);
        let words: Vec<_> = new.iter().map(|(.., words)| *words).collect();
        let words = words.join(", ");
        // A look at it is over with its turn, and never waits for a "no".
        self.noticed = (now.into_iter())
            .filter(|(what, ..)| *what != Noticed::LooksAtIt)
            .map(|(what, word, _)| (what, word))
            .collect();
        (!words.is_empty()).then_some(New {
            words,
            begins: looks || glad,
            glance: looks && !glad,
            only_looks,
            who: self.who_turned.clone(),
            waits: false,
            amid_talk: false,
            at_us,
        })
    }

    /// What they cost since this was last asked.
    pub fn take_cost(&mut self) -> Cost {
        std::mem::take(&mut self.cost)
    }

    /// The camera closed, or something was forgotten: the picture under way goes, and all that was noticed.
    pub fn let_go(&mut self) {
        let model = Arc::clone(&self.model);
        *self = Self {
            began_us: self.began_us,
            cost: self.cost,
            ..Self::new(model)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_mind::model::{Scripted, Turn};
    use std::time::Duration;

    const S: u64 = 1_000_000;

    fn faces(answers: &[&str]) -> (Arc<Scripted>, Faces) {
        let model = Scripted::new(
            answers
                .iter()
                .map(|answer| Turn::says(&[*answer]))
                .collect(),
        );
        (Arc::clone(&model), Faces::new(model))
    }

    fn frame(at_us: u64) -> Frame {
        Frame {
            at_us,
            jpeg: vec![0xff, 0xd8, 1],
            changed_pct: None,
            large: None,
            pose: None,
        }
    }

    fn view(near: bool, turned: Option<&str>) -> View {
        View {
            world: json!({"people": [{"track": "t1", "ids": ["f1", "f3"], "near": near, "turned": turned}], "here": {"someone": true}}),
            people: 1,
            ..View::default()
        }
    }

    async fn ended(faces: &mut Faces) -> Option<New> {
        for _ in 0..400 {
            let new = faces.taken();
            if faces.running.is_none() {
                return new;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("never ended");
    }

    /// That the model answered is told once, whatever it said; one that failed is no answer.
    #[tokio::test]
    async fn an_answer_says_that_the_model_is_there() {
        let model = Scripted::new(vec![
            Turn::says(&["no"]),
            Turn::says(&["x"]).ending(pai_mind::model::End::Failed),
        ]);
        let mut faces = Faces::new(model);
        for (at_us, answers) in [(10 * S, true), (30 * S, false)] {
            faces.in_view(&view(true, None), false, at_us);
            assert!(faces.show(&frame(at_us), at_us) && !faces.model_answered());
            ended(&mut faces).await;
            assert_eq!(faces.model_answered(), answers);
            assert!(!faces.model_answered());
        }
    }

    /// A smile is noticed once, until a look says that it is over, with the label or without; a laugh behind it is told alone. Of whoever seems tired nothing is made.
    #[tokio::test]
    async fn a_smile_is_noticed_once() {
        let looks = [
            (
                "them: smiles at you (at the left, in red)",
                Some(("smiles at you (at the left, in red)", true)),
            ),
            (
                "laughs (the one: at the left)",
                Some(("laughs (the one: at the left)", false)),
            ),
            ("them: \"laughs (at the left)\"", None),
            ("no", None),
            (
                "**them:** tired (at the desk), laughs, looks at you",
                Some(("laughs", true)),
            ),
            ("them: sad", None),
            ("looks at the screen", None),
            ("", None),
            (
                "them: \"smiles at you\", \"looks tired\"",
                Some(("smiles at you", true)),
            ),
            ("them: hurt", None),
        ];
        let (model, mut faces) = faces(&looks.map(|(answer, _)| answer));
        for (n, (answer, want)) in looks.into_iter().enumerate() {
            let at_us = (n as u64 + 1) * 10 * S;
            faces.in_view(&view(true, None), false, at_us);
            assert!(faces.show(&frame(at_us), at_us), "{answer}");
            assert!(
                !faces.show(&frame(at_us), at_us + 60 * S),
                "one is under way"
            );
            let new = ended(&mut faces).await;
            let seen = new.as_ref().map(|new| (new.words.as_str(), new.begins));
            assert_eq!(seen, want, "{answer}");
            let mut fresh = crate::stream::Fresh::default();
            if let Some(new) = &new {
                assert!(new.told().contains("you may be wrong"));
                assert!(!format!("{new:?}").contains(&new.words));
                fresh.noticed(new);
            }
            let begins = want.is_some_and(|(_, begins)| begins);
            assert_eq!((fresh.new, fresh.finds), (begins, begins), "{answer}");
            assert_eq!(fresh.looked.len(), usize::from(want.is_some()));
        }
        let cost = faces.take_cost();
        assert_eq!(
            (cost.asked, cost.new, cost.begun, cost.failed),
            (10, 4, 3, 1)
        );
        assert!(
            model.asked()[0]
                .system
                .contains("What would a friend at this desk notice")
        );
        // Nobody is here, and whoever comes smiles: that is new again.
        assert!(faces.notices("smiles at you", (false, true), 1).is_some());
        assert!(faces.notices("smiles at you", (false, true), 2).is_none());
        let nobody = View {
            nobody_here: true,
            ..View::default()
        };
        faces.in_view(&nobody, false, 3);
        assert!(
            faces
                .notices("smiles at you", (false, true), 4)
                .is_some_and(|new| new.begins)
        );
    }

    /// Nobody near, nothing is asked; and no more than once in ten seconds, but at once when somebody turns to it. That they look at it needs both: the eyes, and the
    /// picture. It is a reason once for each time they turn, and none of somebody the eyes don't see turn.
    #[tokio::test]
    async fn who_turns_to_it_is_looked_at_once() {
        let at_you = "them: looks at you";
        let (model, mut faces) = faces(&[at_you, "them: no", at_you, at_you, at_you]);
        faces.in_view(&view(false, Some("away")), false, S);
        assert!(!faces.show(&frame(S), S), "nobody is near");
        faces.in_view(&view(true, None), false, S);
        assert!(faces.show(&frame(S), S));
        assert_eq!(ended(&mut faces).await, None, "the eyes didn't see it");
        faces.in_view(&view(true, Some("away")), false, 3 * S);
        assert!(!faces.show(&frame(3 * S), 3 * S), "too soon");
        // They turn: at once, and a picture from before that isn't of it.
        faces.in_view(&view(true, Some("to")), true, 4 * S);
        assert!(!faces.show(&frame(3 * S), 4 * S));
        assert!(faces.show(&frame(4 * S), 4 * S));
        assert_eq!(ended(&mut faces).await, None, "at the screen behind it");
        assert!(
            !faces.show(&frame(5 * S), 5 * S),
            "asked once for that turn"
        );
        // Still turned, by the clock again; for a moment the eyes can't tell.
        faces.in_view(&view(true, None), false, 14 * S);
        assert!(faces.show(&frame(14 * S), 14 * S));
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
        faces.in_view(&view(true, None), false, 24 * S);
        assert!(faces.show(&frame(24 * S), 24 * S));
        assert_eq!(ended(&mut faces).await, None, "once for that turn");
        faces.in_view(&view(true, Some("away")), false, 25 * S);
        faces.in_view(&view(true, Some("to")), true, 26 * S);
        assert!(faces.show(&frame(26 * S), 26 * S));
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
        assert_eq!(model.asked().len(), 5);
        // They turn away before a picture came: nothing is asked for it.
        faces.in_view(&view(true, Some("to")), true, 27 * S);
        faces.in_view(&view(true, Some("away")), false, 28 * S);
        assert!(!faces.show(&frame(28 * S), 28 * S));
        assert_eq!(faces.take_cost().turned, 2);
    }

    /// A look that goes by is over by the time it looks at them again. One that goes on since is somebody who waits, also where nothing else is in the picture and nobody is asked: once in each turn.
    #[tokio::test]
    async fn who_still_looks_as_it_looks_again_waits() {
        let at_you = "them: looks at you";
        for (until_s, other, second, waits_at) in [
            (5, true, "them: no", None),
            (30, true, at_you, Some(12)),
            (30, false, "", Some(12)),
            (30, true, "them: no", None),
        ] {
            let (model, mut faces) = faces(&[at_you, second, "them: no", "them: no"]);
            let mut waits = Vec::new();
            for at_s in 1..30 {
                let to = if (2..until_s).contains(&at_s) {
                    "to"
                } else {
                    "away"
                };
                let mut there = view(true, Some(to));
                there.world["people"][0]["visit"] = json!({"id": "v-1"});
                there.world["people"][0]["facing"] = json!(to == "to");
                faces.in_view(&there, at_s == 2, at_s * S);
                let mut picture = frame(at_s * S);
                if !other {
                    picture.jpeg = crate::both::tests::office((0, 0), false, None);
                }
                if faces.show(&picture, at_s * S) {
                    assert!(ended(&mut faces).await.is_none_or(|new| !new.waits || {
                        waits.push(at_s);
                        true
                    }));
                } else if faces.taken().is_some_and(|new| new.waits && new.begins) {
                    waits.push(at_s);
                }
            }
            assert_eq!(
                waits,
                Vec::from_iter(waits_at),
                "{until_s} {other} {second}"
            );
            assert!(
                other || model.asked().len() == 1,
                "nobody is asked of the same picture"
            );
        }
    }

    /// Somebody else's short look in between takes nothing from whoever looks on: they are who waits, and not the other, who has turned away by then.
    #[tokio::test]
    async fn anothers_look_ends_nobodys() {
        let at_you = "them: looks at you";
        let (_model, mut faces) = faces(&[at_you; 3]);
        let to = |is: bool| if is { "to" } else { "away" };
        let mut waits = Vec::new();
        for at_s in 2..25 {
            let mut there = view(true, None);
            there.world["people"] = json!([
                {"near": true, "visit": {"id": "v-1"}, "facing": true, "turned": "to"},
                {"near": true, "visit": {"id": "v-2"}, "facing": (8..11).contains(&at_s), "turned": to((8..11).contains(&at_s))},
            ]);
            faces.in_view(&there, [2, 8].contains(&at_s), at_s * S);
            if faces.show(&frame(at_s * S), at_s * S)
                && let Some(new) = ended(&mut faces).await
                && new.waits
            {
                waits.push((at_s, new.who));
            }
        }
        assert_eq!(waits, [(18, vec![("v-1".to_owned(), None)])]);
    }

    /// Somebody comes into the empty room: the thought that begins then sees how they look, and nobody asks it beside that. Ten seconds on the clock asks as ever, and at once where they turn
    /// to it. Where somebody was there already as the program began, no thought has seen them come.
    #[tokio::test]
    async fn who_comes_is_seen_by_the_thought_that_begins_then() {
        let empty = View {
            nobody_here: true,
            world: json!({"people": [], "here": {"someone": false}}),
            ..View::default()
        };
        for (was_empty, turns_at, asked_at) in [
            (true, None, 110),
            (true, Some(103), 103),
            (false, None, 100),
        ] {
            let (_model, mut faces) = faces(&["no"]);
            if was_empty {
                faces.in_view(&empty, false, 99 * S);
            }
            let asks = (100..130).find(|at_s| {
                let now = at_s * S;
                faces.in_view(&view(true, None), turns_at == Some(*at_s), now);
                faces.show(&frame(now), now)
            });
            assert_eq!(asks, Some(asked_at), "{was_empty} {turns_at:?}");
        }
    }

    /// Whoever sits there seen turned away is asked of not at all, whoever else is far back; where the eyes can't tell, as ever. And a smile is over once
    /// they have turned away, not with a face lost for one look.
    #[tokio::test]
    async fn who_is_seen_turned_away_is_not_asked_about() {
        let (model, mut faces) = faces(&["no", "smiles", "smiles", "smiles"]);
        let mut works = view(true, Some("away"));
        let people = works.world["people"].as_array_mut().unwrap();
        people.push(json!({"near": false}));
        for at_s in [1, 11, 600] {
            faces.in_view(&works, false, at_s * S);
            assert!(!faces.show(&frame(at_s * S), at_s * S), "they work");
        }
        // The first question of all goes to no picture in which they still look away.
        faces.in_view(&view(true, Some("to")), true, 604 * S);
        assert!(!faces.show(&frame(603 * S), 604 * S));
        assert!(faces.show(&frame(604 * S), 604 * S));
        assert_eq!(ended(&mut faces).await, None);
        // A smile in the middle of a long look, and it goes on.
        for (at_s, begins) in [(614, true), (624, false)] {
            faces.in_view(&view(true, None), false, at_s * S);
            assert!(faces.show(&frame(at_s * S), at_s * S));
            let new = ended(&mut faces).await;
            assert_eq!(new.is_some_and(|new| new.begins), begins);
            faces.in_view(&View::default(), false, (at_s + 1) * S);
        }
        faces.in_view(&works, false, 634 * S);
        assert!(!faces.show(&frame(634 * S), 634 * S));
        faces.in_view(&view(true, None), false, 640 * S);
        assert!(faces.show(&frame(640 * S), 640 * S));
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
        assert_eq!(model.asked().len(), 4);
    }

    /// With a mouth that the eyes measure nothing is asked by the clock: at once as it becomes wider, once for each time, and a second smile is new again.
    #[tokio::test]
    async fn a_mouth_tells_when_to_look() {
        let (model, mut faces) = faces(&["no", "smiles", "smiles", "no", "smiles", "no", "no"]);
        let look = S / 4;
        let mut now = 0;
        let mut hold = |faces: &mut Faces, width: f32, seconds: u64| {
            let mut asked = 0;
            for _ in 0..seconds * 4 {
                now += look;
                faces.in_view(&view(true, None), false, now);
                // The eyes lose the face now and then and give it another id.
                faces.mouth(if now % (8 * S) < S { "f3" } else { "f1" }, width, now);
                asked += u32::from(faces.running.is_none() && faces.show(&frame(now), now));
            }
            asked
        };
        // Its first question: nobody knows yet how they usually look.
        assert_eq!(hold(&mut faces, 0.80, 8), 1);
        assert_eq!(ended(&mut faces).await, None);
        assert_eq!(hold(&mut faces, 0.80, 120), 0, "they talk");
        assert_eq!(hold(&mut faces, 0.90, 20), 0, "hardly wider");
        assert_eq!(hold(&mut faces, 1.00, 5), 1);
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
        assert_eq!(hold(&mut faces, 1.00, 15), 0, "it goes on");
        assert_eq!(hold(&mut faces, 0.80, 2), 1, "is it over?");
        assert_eq!(ended(&mut faces).await, None, "no, they smile and talk");
        assert_eq!(hold(&mut faces, 0.80, 12), 1);
        assert_eq!(ended(&mut faces).await, None, "over");
        assert_eq!(hold(&mut faces, 0.80, 30), 0);
        assert_eq!(hold(&mut faces, 1.00, 2), 1);
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
        assert_eq!(faces.take_cost().wider, 2);
        // The eyes don't measure it any more, and then somebody is there whose usual nobody knows: by the clock as ever.
        let after = 1000 * S;
        faces.in_view(&view(true, None), false, after);
        assert!(faces.show(&frame(after), after));
        assert_eq!(ended(&mut faces).await, None);
        faces.mouth("f9", 0.8, after + 10 * S);
        assert!(
            faces
                .mouth
                .as_ref()
                .is_some_and(|mouth| mouth.track == "t1")
        );
        let mut other = view(true, None);
        (
            other.world["people"][0]["track"],
            other.world["people"][0]["ids"],
        ) = (json!("t2"), json!(["f2"]));
        faces.in_view(&other, false, after + 11 * S);
        faces.mouth("f2", 0.8, after + 11 * S);
        assert!(faces.show(&frame(after + 11 * S), after + 11 * S));
        assert_eq!(ended(&mut faces).await, None);
        assert_eq!(model.asked().len(), 7);
    }

    /// The same by the eyes' own words on the bus: a look without a mouth and one that can't be read change nothing.
    #[tokio::test]
    async fn the_eyes_word_on_the_bus_says_when_to_look() {
        use pai_msgs::{FaceMouth, FacesMouth};
        let root = tempfile::Builder::new()
            .prefix("thm")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let mut eyes = bus
            .publisher_declared(FacesMouth::TOPIC, &FacesMouth::declaration(), "pai_eyes")
            .unwrap();
        let mut hears = bus
            .subscribe_typed(FacesMouth::TOPIC, "test", FacesMouth::TYPE)
            .unwrap();
        let (_model, mut faces) = faces(&["no", "smiles"]);
        faces.in_view(&view(true, None), false, S);
        assert!(faces.show(&frame(S), S));
        assert_eq!(ended(&mut faces).await, None);
        let mut look = |faces: &mut Faces, at_us: u64, width: Option<f32>| {
            let faces_seen = width.map(|width| FaceMouth {
                id: "f1".into(),
                width,
            });
            let said = FacesMouth {
                at_us,
                faces: faces_seen.into_iter().collect(),
            };
            eyes.publish_json(pai_bus::monotonic_us(), &said).unwrap();
            faces.mouths(
                &hears
                    .recv(std::time::Duration::from_secs(1))
                    .unwrap()
                    .unwrap(),
            );
            faces.show(&frame(at_us), at_us)
        };
        let mut now = S;
        for n in 0..60 {
            now += S / 4;
            assert!(
                !look(&mut faces, now, (n % 7 > 0).then_some(0.8)),
                "{n}: they talk"
            );
        }
        let asked: Vec<bool> = (0..4)
            .map(|n| look(&mut faces, now + (n + 1) * S / 4, Some(1.0)))
            .collect();
        assert_eq!(
            asked,
            [false, true, false, false],
            "two of three looks are wide"
        );
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
    }

    /// Whoever waits keeps their mouth as it is: the clock looks whether their look goes on, and then is silent again. A smile two seconds behind the glance is a smile,
    /// and nobody who waits yet.
    #[tokio::test]
    async fn who_looks_and_waits_is_found_beside_a_mouth() {
        let at_you = "them: looks at you";
        for (smiles_at, answers, smiled, asked_at) in [
            (None, vec![at_you, at_you], None, vec![10, 20]),
            (
                Some(12),
                vec![at_you, "them: smiles at you, looks at you", at_you],
                Some(12),
                vec![10, 12, 20],
            ),
        ] {
            let (_model, mut faces) = faces(&[&["no"], &answers[..], &["no"; 6]].concat());
            faces.in_view(&view(true, Some("to")), false, 0);
            assert!(faces.show(&frame(0), 0));
            ended(&mut faces).await;
            let (mut asked, mut waits, mut glad) = (vec![], vec![], None);
            for look in 1..240 {
                let now = look * S / 4;
                let mut there = view(true, Some("to"));
                there.world["people"][0]["visit"] = json!({"id": "v-1"});
                there.world["people"][0]["facing"] = json!(look >= 40);
                faces.in_view(&there, look == 40, now);
                let wide = smiles_at.is_some_and(|at| now >= at * S && now < at * S + 3 * S);
                faces.mouth("f1", if wide { 1.0 } else { 0.8 }, now);
                if faces.show(&frame(now), now) {
                    asked.push(now / S);
                    let mut new = ended(&mut faces).await;
                    while let Some(one) = new {
                        if one.waits {
                            waits.push(now / S);
                        } else if one.words.contains("smiles") {
                            glad = Some(now / S);
                        }
                        new = faces.taken();
                    }
                }
            }
            assert_eq!((&waits, glad), (&vec![20], smiled));
            assert!(asked.starts_with(&asked_at), "{asked:?}");
            assert!(
                asked.len() <= asked_at.len() + 1,
                "silent again, but for the smile's end: {asked:?}"
            );
        }
    }

    /// Whatever had begun it: a line that is cut, a server that is busy.
    #[tokio::test]
    async fn a_question_that_failed_is_asked_again_while_the_mouth_is_wide() {
        let (_model, mut faces) = faces(&["", "smiles"]);
        faces.in_view(&view(true, None), false, S);
        for look in 0..24 {
            faces.mouth("f1", 0.8, S + look * S / 4);
        }
        faces.in_view(&view(true, None), false, 7 * S);
        for look in 0..4 {
            faces.mouth("f1", 1.0, 7 * S + look * S / 4);
        }
        assert!(faces.show(&frame(8 * S), 8 * S));
        assert_eq!(ended(&mut faces).await, None, "no answer");
        assert_eq!(faces.cost.failed, 1);
        let mut again = 0;
        for look in 0..80 {
            let now = 9 * S + look * S / 4;
            faces.mouth("f1", 1.0, now);
            again += u32::from(faces.running.is_none() && faces.show(&frame(now), now));
        }
        assert_eq!(again, 1);
    }

    #[tokio::test]
    async fn one_mouth_going_back_is_not_the_end_of_anothers_smile() {
        let (_model, mut faces) = faces(&[
            "smiles (the one at the left)",
            "smiles (the one at the left)",
        ]);
        faces.in_view(&view(true, None), false, S);
        for look in 0..24 {
            faces.mouth("f1", 0.8, S + look * S / 4);
        }
        let mut two = view(true, None);
        two.world["people"]
            .as_array_mut()
            .unwrap()
            .push(json!({"near": true, "turned": "to"}));
        faces.in_view(&two, false, 7 * S);
        for look in 0..4 {
            faces.mouth("f1", 1.0, 7 * S + look * S / 4);
        }
        assert!(faces.show(&frame(8 * S), 8 * S));
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
        for look in 0..8 {
            faces.mouth("f1", 0.8, 9 * S + look * S / 4);
        }
        assert!(faces.show(&frame(19 * S), 19 * S));
        assert_eq!(ended(&mut faces).await, None, "the same smile still");
    }

    /// Of two who are near only the largest face is measured, so the clock asks on; a smile that no mouth showed is asked after until it's over; and a wide
    /// mouth of whoever has turned away is no reason.
    #[tokio::test]
    async fn where_the_mouth_says_nothing_the_clock_asks() {
        let (_model, mut faces) = faces(&["smiles", "no", "no"]);
        faces.in_view(&view(true, None), false, S);
        let measured = |faces: &mut Faces, from_s: u64, width: f32| {
            for look in 0..24 {
                faces.mouth("f1", width, from_s * S + look * S / 4);
            }
        };
        measured(&mut faces, 1, 0.8);
        assert!(!faces.goes_by_the_clock(7 * S));
        let mut two = view(true, None);
        let people = two.world["people"].as_array_mut().unwrap();
        people.push(json!({"near": true, "turned": "to"}));
        faces.in_view(&two, false, 7 * S);
        assert!(faces.show(&frame(7 * S), 7 * S));
        assert!(ended(&mut faces).await.is_some_and(|new| new.begins));
        faces.in_view(&view(true, None), false, 8 * S);
        measured(&mut faces, 12, 0.8);
        assert!(faces.show(&frame(18 * S), 18 * S), "is it over?");
        assert_eq!(ended(&mut faces).await, None);
        measured(&mut faces, 24, 0.8);
        assert!(!faces.show(&frame(30 * S), 30 * S));
        faces.in_view(&view(true, Some("away")), false, 30 * S);
        measured(&mut faces, 31, 1.0);
        assert!(!faces.show(&frame(37 * S), 37 * S));
        faces.in_view(&view(true, None), false, 37 * S);
        assert!(faces.show(&frame(37 * S), 37 * S));
        assert_eq!(ended(&mut faces).await, None);
    }

    /// A forget or a closed camera: the picture under way and what was noticed go.
    #[tokio::test]
    async fn a_forget_leaves_nothing() {
        let (_model, mut faces) = faces(&["laughs", "laughs"]);
        faces.in_view(&view(true, None), false, S);
        assert!(faces.show(&frame(S), S));
        assert!(ended(&mut faces).await.is_some());
        assert!(faces.show(&frame(11 * S), 11 * S));
        faces.let_go();
        assert!(faces.running.is_none() && faces.noticed.is_empty() && faces.asked.is_none());
        assert_eq!(faces.taken(), None);
    }
}
