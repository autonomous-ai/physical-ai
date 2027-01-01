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
    /// What an answer of a recorded hour had new, read as [`Faces::notices`] reads it. Whether they still looked ten seconds on no recording of what was new says, so `waits` is never so here.
    pub fn given_back(words: &str, who: Turned, at_us: u64) -> Self {
        let now = noticed(words);
        let has = |kind: Noticed| now.iter().any(|(what, ..)| *what == kind);
        let (looks, glad) = (has(Noticed::LooksAtIt), has(Noticed::Glad));
        Self {
            words: words.to_owned(),
            begins: looks || glad,
            glance: looks && !glad,
            only_looks: !now.is_empty() && now.iter().all(|(what, ..)| *what == Noticed::LooksAtIt),
            who,
            waits: false,
            amid_talk: false,
            at_us,
        }
    }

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
            answered: None,
            noticed: Vec::new(),
            asked: None,
            cost: Cost::default(),
        }
    }

    /// Who is there at `now_us`, and whether somebody `turned` to it just now ([`crate::describe::Describer::turns`]).
    pub fn in_view(&mut self, view: &View, turned: bool, now_us: u64) {
        let people = || view.world["people"].as_array().into_iter().flatten();
        let mut near = people().filter(|one| one["near"] == true).peekable();
        self.near = near.peek().is_some();
        self.may_be_turned = near.any(|one| one["turned"] != "away");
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
        } else if std::mem::take(&mut self.was_empty) {
            // A question of its own as they come asks what the thought that begins then sees by itself: 37 of 38 who smiled it named, and 2 of 37 who only talked it called smiling
            // (print 4731, Light on #13392, 1 January). So the clock counts from there, as if it had just asked. Whoever turns to it is looked at all the same.
            self.began_us = Some(now_us);
        }
    }

    /// A new picture at `now_us`: asked of while somebody is near who isn't seen turned away, once in [`crate::describe::EVERY`] and only where it shows
    /// something else than the last one; at once where somebody has turned to it, and then of no picture from before that. Whether it is.
    pub fn show(&mut self, frame: &Frame, now_us: u64) -> bool {
        let every = crate::describe::EVERY.as_micros() as u64;
        let due = (self.began_us).is_none_or(|began| now_us.saturating_sub(began) >= every);
        let turn = self.turned_us.filter(|_| !self.turn_asked);
        let turned = turn.is_some_and(|since| frame.at_us >= since);
        let by_the_clock = due && self.may_be_turned && turn.is_none();
        if self.running.is_some() || !self.near || !(turned || by_the_clock) {
            return false;
        }
        let grey = Grey::of(&frame.jpeg);
        let same = (self.answered.as_ref().zip(grey.as_ref()))
            .is_some_and(|(last, newest)| newest.differs(last) == 0);
        if same && !turned {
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
        self.running = Some(Running {
            about: None,
            call: Call::start(&self.model, ask, crate::describe::WITHIN),
            at_us: frame.at_us,
            asked: Instant::now(),
            grey,
            turned: self.turned_us.is_some_and(|since| frame.at_us >= since),
        });
        self.cost.asked += 1;
        self.cost.turned += u32::from(turned);
        self.began_us = Some(now_us);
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
        let Some(line) = answer.as_deref().ok().and_then(read) else {
            self.cost.failed += 1;
            return None;
        };
        self.answered = running.grey;
        let new = self.notices(line, running.turned, running.at_us);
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
    fn notices(&mut self, line: &str, turned: bool, at_us: u64) -> Option<New> {
        let mut now = noticed(line);
        let looks = now.iter().any(|(what, ..)| *what == Noticed::LooksAtIt);
        if looks && !turned {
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
            world: json!({"people": [{"near": near, "turned": turned}], "here": {"someone": true}}),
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
        assert!(faces.notices("smiles at you", false, 1).is_some());
        assert!(faces.notices("smiles at you", false, 2).is_none());
        let nobody = View {
            nobody_here: true,
            ..View::default()
        };
        faces.in_view(&nobody, false, 3);
        assert!(
            faces
                .notices("smiles at you", false, 4)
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
