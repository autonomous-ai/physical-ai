//! The pair: a small model that listens all the time, and a larger one that checks its hits.
//!
//! The small one gives a score for each word every 80 ms. A word it is a little sure of is open
//! for [`STAY`] steps more, and while it is, the larger one is asked about the newest
//! [`SEEN`] samples: [`START`] steps after the word opened and every [`AGAIN`] after that.
//! Both together give one score from 0 to 1, and the word's limit decides.
//!
//! Nothing here waits for the larger one: it works on a thread of its own ([`Judge`]), on one
//! question at a time, and its answer is taken at the first step after it came. An answer is dated
//! by the sound it is of ([`Judged::back`]), never by when it came.
//!
//! In `pai-name` it runs beside the ear of today, and only the journal tells what it heard.
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

/// What the small model is given at a time: 80 ms at 16 kHz.
pub const STEP: usize = 1_280;
/// What the larger model is given: the last 2 s.
pub const SEEN: usize = 32_000;
/// Steps a word stays open after the small model last heard it.
const STAY: usize = 12;
/// Steps from a word's opening until the larger model is asked, and from one question to the next.
const START: u64 = 2;
const AGAIN: u64 = 8;
/// Steps of rest for a word after a yes. None after a no.
const REST: u64 = 25;
/// Steps after a name in which an order is taken as said to that name.
const NAMED: u64 = 3 * 16_000 / STEP as u64;

/// The small model: a score a word for each step of sound, and what it keeps between them.
pub trait Small {
    type State;
    /// The words it scores, in the order of its scores, and whether each is an order.
    fn words(&self) -> &[(String, bool)];
    /// What it keeps after two seconds of silence.
    fn fresh(&self) -> Result<Self::State, String>;
    fn step(&mut self, state: &mut Self::State, sound: &[f32]) -> Result<Vec<f32>, String>;
}

/// The larger model: a score for each of its words, of two seconds of sound.
pub trait Large: Send + 'static {
    fn ask(&mut self, sound: Vec<f32>) -> Result<Vec<f32>, String>;
}

/// A word's numbers in the models' own file.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
struct Rule {
    /// How easily the small model opens the word.
    first: f32,
    /// What the score of both must reach.
    limit: f64,
    /// Where 0.5, 0.7 and 0.9 lie on the scale of both models' logits together.
    scale: [f64; 3],
}

/// The models' own file of limits.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Limits {
    words: std::collections::BTreeMap<String, Rule>,
    /// The larger model's words, in the order of its scores.
    second_words: Vec<String>,
}

impl Limits {
    pub fn read(file: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(file).map_err(|why| format!("the pair's limits: {why}"))
    }
}

/// A word as the two models know it.
#[derive(Clone, Debug)]
struct Word {
    name: String,
    order: bool,
    rule: Rule,
    /// Its place in the larger model's scores.
    place: usize,
}

fn logit(share: f64) -> f64 {
    let share = share.clamp(1e-4, 1.0 - 1e-4);
    (share / (1.0 - share)).ln()
}

/// Both models' scores as one, from 0 to 1.
fn both(first: f32, second: f32, scale: [f64; 3]) -> f64 {
    let at = logit(f64::from(second)) + logit(f64::from(first));
    let [half, more, most] = scale;
    let points = [
        (-9.0, 0.0),
        (half, 0.5),
        (more, 0.7),
        (most, 0.9),
        (9.0, 1.0),
    ];
    let Some(above) = points.iter().position(|(x, _)| at < *x) else {
        return 1.0;
    };
    if above == 0 {
        return 0.0;
    }
    let ((from, low), (to, high)) = (points[above - 1], points[above]);
    low + (high - low) * (at - from) / (to - from)
}

/// The larger model on its own thread, on one question at a time.
#[derive(Clone)]
pub struct Judge {
    ask: mpsc::Sender<(Vec<f32>, mpsc::Sender<Answer>)>,
    busy: Arc<AtomicBool>,
}

/// The larger model at work: free again however that ends. Should it break off, whoever asks next
/// finds the thread gone, and not one at work for good.
struct Works<'a>(&'a AtomicBool);

impl Drop for Works<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Its scores, and how long it reckoned.
type Answer = Result<(Vec<f32>, Duration), String>;

impl Judge {
    pub fn start(mut large: impl Large) -> Result<Self, String> {
        let (ask, asked) = mpsc::channel::<(Vec<f32>, mpsc::Sender<Answer>)>();
        let busy = Arc::new(AtomicBool::new(false));
        let done = busy.clone();
        std::thread::Builder::new()
            .name("name-second".into())
            .spawn(move || {
                while let Ok((sound, answer)) = asked.recv() {
                    let works = Works(&done);
                    let began = Instant::now();
                    let scores = large.ask(sound).map(|scores| (scores, began.elapsed()));
                    // Free before the answer is there: who takes it may ask the next at once.
                    drop(works);
                    // Nobody waits for it any more after a forget.
                    let _ = answer.send(scores);
                }
            })
            .map_err(|why| format!("the larger model's thread: {why}"))?;
        Ok(Self { ask, busy })
    }

    /// Its answer's place, or `None` while it works on another question.
    fn ask(&self, sound: Vec<f32>) -> Result<Option<mpsc::Receiver<Answer>>, String> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Ok(None);
        }
        let (give, answer) = mpsc::channel();
        self.ask
            .send((sound, give))
            .map_err(|_| "the larger model's thread is gone".to_owned())?;
        Ok(Some(answer))
    }
}

/// What came of a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Yes,
    No,
}

/// The larger model's answer about a word.
#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    pub word: String,
    pub order: bool,
    /// The name heard up to 3 s before an order.
    pub to: Option<String>,
    pub first: f32,
    pub second: f32,
    pub score: f64,
    /// What the score is held against.
    pub limit: f64,
    pub verdict: Verdict,
    /// Steps heard by the newest sound it is of, since the last forget.
    pub at: u64,
    /// Steps heard since that sound, when the answer was taken.
    pub back: u64,
    /// Steps from where the small model began to hear the word to the newest sound it is of.
    pub open: u64,
    /// How long the larger model reckoned.
    pub took: Duration,
}

/// Answers taken, how long the larger model reckoned on them, and the longest.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spent {
    pub answers: u64,
    pub took: Duration,
    pub longest: Duration,
}

struct Job {
    at: u64,
    put: Instant,
    /// The words asked about, each with the small model's best and the step it began to hear it at.
    asked: Vec<(usize, f32, u64)>,
    answer: mpsc::Receiver<Answer>,
}

/// One sound listened to.
pub struct Pair<S: Small> {
    words: Vec<Word>,
    judge: Judge,
    /// Wait for each answer before going on. For files, so that they give the same every time.
    waits: bool,
    /// Whether the lamp speaks or moves. Without it there is nothing to stop, and an order is
    /// not asked about.
    pub busy: bool,
    state: S::State,
    rest: Vec<f32>,
    sound: VecDeque<f32>,
    at: u64,
    recent: VecDeque<Vec<f32>>,
    /// When the larger model is to be asked about each open word next.
    open: Vec<Option<u64>>,
    free: Vec<u64>,
    named: Option<(u64, String)>,
    job: Option<Job>,
    /// What the larger model has worked on it, for who counts to take.
    pub spent: Spent,
    /// Questions put, and steps on which a question was due and the larger model at work.
    pub asked: u64,
    pub not_free: u64,
    /// Questions about one word passed over in its rest after a yes.
    pub passed_over: u64,
    /// Times the small model began to hear something like the name, and those that shut again
    /// without a yes.
    pub openings: u64,
    pub refused: u64,
    /// The name is open now, and whether a yes has come of it.
    name_open: Option<bool>,
}

impl<S: Small> Pair<S> {
    pub fn new(small: &S, limits: &Limits, judge: Judge, waits: bool) -> Result<Self, String> {
        let word = |(name, order): &(String, bool)| {
            let rule = limits.words.get(name);
            let place = limits.second_words.iter().position(|word| word == name);
            let (Some(rule), Some(place)) = (rule, place) else {
                return Err(format!(
                    "{name:?} has no limits, or the larger model lacks it"
                ));
            };
            if !rule.scale.is_sorted() || rule.scale[0] <= -9.0 || rule.scale[2] >= 9.0 {
                return Err(format!("{name:?}: its scale doesn't rise"));
            }
            Ok(Word {
                name: name.clone(),
                order: *order,
                rule: rule.clone(),
                place,
            })
        };
        let words = small
            .words()
            .iter()
            .map(word)
            .collect::<Result<Vec<_>, _>>()?;
        let n = words.len();
        Ok(Self {
            words,
            judge,
            waits,
            busy: true,
            state: small.fresh()?,
            rest: Vec::new(),
            sound: vec![0.0; SEEN].into(),
            at: 0,
            recent: vec![vec![0.0; n]; STAY].into(),
            open: vec![None; n],
            free: vec![0; n],
            named: None,
            job: None,
            spent: Spent::default(),
            asked: 0,
            not_free: 0,
            passed_over: 0,
            openings: 0,
            refused: 0,
            name_open: None,
        })
    }

    /// Whether an answer is still to come: it is taken only while more sound is heard.
    pub fn waits_for_an_answer(&self) -> bool {
        self.job.is_some()
    }

    /// How long the answer still to come has been waited for.
    pub fn waited(&self) -> Option<Duration> {
        self.job.as_ref().map(|job| job.put.elapsed())
    }

    /// Something like the name is being heard, and a yes about it would count: how many steps ago
    /// the small model began to hear it, and its best score.
    pub fn called(&self) -> Option<(u64, f32)> {
        let k = self.words.iter().position(|word| !word.order)?;
        if self.open[k].is_none() || self.at < self.free[k] {
            return None;
        }
        let best = self
            .recent
            .iter()
            .fold(0f32, |best, scores| best.max(scores[k]));
        Some((self.began(k, self.words[k].rule.first), best))
    }

    /// Start again, as if nothing had been heard. An answer still to come is let go.
    pub fn forget(&mut self, small: &S) -> Result<(), String> {
        let n = self.words.len();
        self.state = small.fresh()?;
        self.rest.clear();
        self.sound = vec![0.0; SEEN].into();
        self.at = 0;
        self.recent = vec![vec![0.0; n]; STAY].into();
        self.open = vec![None; n];
        self.free = vec![0; n];
        self.named = None;
        self.job = None;
        self.shut();
        Ok(())
    }

    /// More sound, of any length: the answers that came.
    pub fn hear(&mut self, small: &mut S, samples: &[i16]) -> Result<Vec<Judged>, String> {
        self.rest
            .extend(samples.iter().map(|sample| f32::from(*sample) / 32_768.0));
        let mut judged = Vec::new();
        let mut from = 0;
        while self.rest.len() - from >= STEP {
            let step = self.rest[from..from + STEP].to_vec();
            from += STEP;
            self.step(small, &step, &mut judged)?;
        }
        self.rest.drain(..from);
        Ok(judged)
    }

    fn step(
        &mut self,
        small: &mut S,
        step: &[f32],
        judged: &mut Vec<Judged>,
    ) -> Result<(), String> {
        self.at += 1;
        self.sound.drain(..STEP);
        self.sound.extend(step);
        let scores = small.step(&mut self.state, step)?;
        if scores.len() != self.words.len() {
            return Err(format!("the small model gave {} scores", scores.len()));
        }
        self.recent.pop_front();
        self.recent.push_back(scores);
        let best = |k: usize| {
            self.recent
                .iter()
                .fold(0f32, |best, scores| best.max(scores[k]))
        };
        let best: Vec<f32> = (0..self.words.len()).map(best).collect();
        self.take_answer(false, judged)?;
        for (k, word) in self.words.iter().enumerate() {
            if best[k] < word.rule.first || (word.order && !self.busy) {
                self.open[k] = None;
            } else if self.open[k].is_none() {
                self.open[k] = Some(self.at + START);
            }
        }
        let name = self.words.iter().position(|word| !word.order);
        match name.and_then(|k| Some((k, self.open[k]?))) {
            // Behind a yes the same call is still heard for a while.
            Some((k, _)) if self.name_open.is_none() && self.at >= self.free[k] => {
                self.name_open = Some(false);
                self.openings += 1;
            }
            // Its last answer may still come.
            None if self.job.is_none() => self.shut(),
            _ => {}
        }
        let now = self.at;
        let due = |open: &Option<u64>| open.is_some_and(|next| now >= next);
        if self.job.is_some() || !self.open.iter().any(due) {
            self.not_free += u64::from(self.open.iter().any(due));
            return Ok(());
        }
        // Within the rest after a yes no answer could count: its question is passed over, and the
        // next is due as if it had been put.
        for (open, free) in self.open.iter_mut().zip(&self.free) {
            if due(open) && self.at < *free {
                *open = Some(self.at + AGAIN);
                self.passed_over += 1;
            }
        }
        if !self.open.iter().any(due) {
            return Ok(());
        }
        let Some(answer) = self.judge.ask(self.sound.iter().copied().collect())? else {
            self.not_free += 1;
            return Ok(());
        };
        let mut asked = Vec::new();
        for (k, word) in self.words.iter().enumerate() {
            if self.open[k].is_some_and(|next| self.at >= next) {
                self.open[k] = Some(self.at + AGAIN);
                asked.push((k, best[k], self.at - self.began(k, word.rule.first)));
            }
        }
        self.asked += 1;
        self.job = Some(Job {
            at: self.at,
            put: Instant::now(),
            asked,
            answer,
        });
        if self.waits {
            self.take_answer(true, judged)?;
        }
        Ok(())
    }

    /// The name is open no more: refused, unless a yes came of it.
    fn shut(&mut self) {
        self.refused += u64::from(self.name_open.take() == Some(false));
    }

    /// How many steps ago the small model began to hear word `k`, as it heard it best: a word can
    /// stay open from one call into the next, and each is dated by its own sound.
    fn began(&self, k: usize, least: f32) -> u64 {
        let ago = self.surest(k);
        let before = self.recent.iter().rev().skip(ago + 1);
        (ago + before.take_while(|scores| scores[k] >= least).count()) as u64
    }

    /// How many steps ago the small model heard word `k` best.
    fn surest(&self, k: usize) -> usize {
        let (mut ago, mut best) = (self.recent.len() - 1, 0.0);
        for (steps, scores) in self.recent.iter().rev().enumerate().rev() {
            if scores[k] >= best {
                (ago, best) = (steps, scores[k]);
            }
        }
        ago
    }

    /// How many steps ago the name was heard best, of the little that is remembered.
    pub fn name_surest(&self) -> Option<u64> {
        let k = self.words.iter().position(|word| !word.order)?;
        Some(self.surest(k) as u64)
    }

    /// The larger model's answer, once it is there.
    fn take_answer(&mut self, wait: bool, judged: &mut Vec<Judged>) -> Result<(), String> {
        let gone = || "the larger model's thread is gone".to_owned();
        let Some(job) = &self.job else {
            return Ok(());
        };
        let (scores, took) = match wait {
            true => job.answer.recv().map_err(|_| gone())??,
            false => match job.answer.try_recv() {
                Ok(answer) => answer?,
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(mpsc::TryRecvError::Disconnected) => return Err(gone()),
            },
        };
        let Some(Job { at, mut asked, .. }) = self.job.take() else {
            return Ok(());
        };
        self.spent.answers += 1;
        self.spent.took += took;
        self.spent.longest = self.spent.longest.max(took);
        // A name first: an order of the same answer may be said to it.
        asked.sort_by_key(|(k, ..)| self.words[*k].order);
        for (k, first, opened) in asked {
            let word = &self.words[k];
            let Some(second) = scores.get(word.place).copied() else {
                return Err(format!("the larger model gave {} scores", scores.len()));
            };
            let score = both(first, second, word.rule.scale);
            let verdict = match score < word.rule.limit {
                true => Verdict::No,
                false => Verdict::Yes,
            };
            let mut to = None;
            if verdict == Verdict::Yes {
                self.free[k] = at + REST;
                if word.order {
                    let near = self.named.as_ref().filter(|(named, _)| at - named <= NAMED);
                    to = near.map(|(_, name)| name.clone());
                } else {
                    self.named = Some((at, word.name.clone()));
                    self.name_open = self.name_open.map(|_| true);
                }
            }
            // What was asked while the lamp was busy, and it no longer is: nothing to stop.
            if word.order && !self.busy {
                continue;
            }
            judged.push(Judged {
                word: word.name.clone(),
                order: word.order,
                to,
                first,
                second,
                score,
                limit: word.rule.limit,
                verdict,
                at,
                back: self.at - at,
                open: at - opened,
                took,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small model that takes its scores for "lamp" and "stop" from the first two samples.
    struct Said(Vec<(String, bool)>);

    impl Small for Said {
        type State = usize;
        fn words(&self) -> &[(String, bool)] {
            &self.0
        }
        fn fresh(&self) -> Result<usize, String> {
            Ok(0)
        }
        fn step(&mut self, steps: &mut usize, sound: &[f32]) -> Result<Vec<f32>, String> {
            *steps += 1;
            Ok(sound[..2].to_vec())
        }
    }

    /// A larger one that says the same of whatever it is asked, when it is let.
    struct Sure(Vec<f32>, Option<mpsc::Receiver<()>>);

    impl Large for Sure {
        fn ask(&mut self, sound: Vec<f32>) -> Result<Vec<f32>, String> {
            assert_eq!(sound.len(), SEEN);
            if let Some(may) = &self.1 {
                may.recv().map_err(|why| why.to_string())?;
            }
            Ok(self.0.clone())
        }
    }

    fn limits() -> Limits {
        serde_json::from_str(
            r#"{"about": "", "words": {"lamp": {"first": 0.2, "limit": 0.5, "scale": [-2, 0, 2]},
                "stop": {"first": 0.2, "limit": 0.7, "scale": [-2, 0, 2]}}, "second_words": ["stop", "other", "lamp"]}"#,
        )
        .unwrap()
    }

    fn pair(large: Sure, waits: bool) -> (Said, Pair<Said>) {
        let small = Said(vec![("lamp".into(), false), ("stop".into(), true)]);
        let judge = Judge::start(large).unwrap();
        let pair = Pair::new(&small, &limits(), judge, waits).unwrap();
        (small, pair)
    }

    /// Steps of sound for which the small model is so sure of "lamp" and of "stop".
    fn steps(lamp: f32, stop: f32, count: usize) -> Vec<i16> {
        let mut step = vec![0i16; STEP];
        step[0] = (lamp * 32_768.0) as i16;
        step[1] = (stop * 32_768.0) as i16;
        step.repeat(count)
    }

    #[test]
    fn a_word_is_asked_about_two_steps_after_it_opens_and_rests_after_a_yes() {
        let (mut small, mut pair) = pair(Sure(vec![0.0, 0.0, 0.9], None), true);
        let mut heard = pair.hear(&mut small, &steps(0.0, 0.0, 5)).unwrap();
        assert!(heard.is_empty());
        // Open from 6 on. Asked at 8; at 16, 24 and 32 no yes could count, and at 40 one does.
        heard = pair.hear(&mut small, &steps(0.5, 0.0, 36)).unwrap();
        let told: Vec<_> = heard
            .iter()
            .map(|heard| (heard.at, heard.open, heard.verdict))
            .collect();
        assert_eq!(told, [(8, 2, Verdict::Yes), (40, 11, Verdict::Yes)]);
        assert_eq!((pair.asked, pair.passed_over), (2, 3));
        assert_eq!((pair.openings, pair.refused), (1, 0));
    }

    #[test]
    fn a_second_call_is_dated_by_its_own_sound_though_the_word_stayed_open() {
        let (mut small, mut pair) = pair(Sure(vec![0.0, 0.0, 0.01], None), true);
        let mut heard = pair.hear(&mut small, &steps(0.5, 0.0, 3)).unwrap();
        heard.extend(pair.hear(&mut small, &steps(0.0, 0.0, 6)).unwrap());
        // The next call is surer, and begins at step 10.
        heard.extend(pair.hear(&mut small, &steps(0.7, 0.0, 3)).unwrap());
        let told: Vec<_> = heard
            .iter()
            .map(|heard| (heard.at, heard.at - heard.open))
            .collect();
        assert_eq!(told, [(3, 1), (11, 10)]);
    }

    #[test]
    fn the_name_is_heard_best_where_its_score_is_highest() {
        let (mut small, mut pair) = pair(Sure(vec![0.0, 0.0, 0.9], None), true);
        for (score, count) in [(0.3, 2), (0.8, 1), (0.5, 3)] {
            pair.hear(&mut small, &steps(score, 0.9, count)).unwrap();
        }
        assert_eq!(pair.name_surest(), Some(3));
    }

    #[test]
    fn a_word_the_larger_one_does_not_hear_is_a_no() {
        let (mut small, mut pair) = pair(Sure(vec![0.9, 0.9, 0.01], None), true);
        let heard = pair.hear(&mut small, &steps(0.3, 0.0, 3)).unwrap();
        assert_eq!(heard.len(), 1);
        assert_eq!(
            (heard[0].verdict, heard[0].word.as_str()),
            (Verdict::No, "lamp")
        );
        // Refused once it is heard no more, and the next one is another.
        assert_eq!((pair.openings, pair.refused), (1, 0));
        pair.hear(&mut small, &steps(0.0, 0.0, 13)).unwrap();
        assert_eq!((pair.openings, pair.refused), (1, 1));
        pair.hear(&mut small, &steps(0.3, 0.0, 1)).unwrap();
        pair.forget(&small).unwrap();
        assert_eq!((pair.openings, pair.refused), (2, 2));
    }

    #[test]
    fn an_order_is_asked_about_only_while_there_is_something_to_stop_and_goes_to_the_name_before() {
        let (mut small, mut pair) = pair(Sure(vec![0.9, 0.0, 0.9], None), true);
        pair.busy = false;
        assert!(
            pair.hear(&mut small, &steps(0.0, 0.9, 20))
                .unwrap()
                .is_empty()
        );
        assert_eq!(pair.asked, 0);
        pair.forget(&small).unwrap();
        pair.busy = true;
        let mut heard = pair.hear(&mut small, &steps(0.9, 0.0, 3)).unwrap();
        heard.extend(pair.hear(&mut small, &steps(0.0, 0.9, 3)).unwrap());
        let told: Vec<_> = heard
            .iter()
            .map(|heard| (heard.word.as_str(), heard.to.as_deref()))
            .collect();
        assert_eq!(told, [("lamp", None), ("stop", Some("lamp"))]);
    }

    #[test]
    fn a_name_and_an_order_of_one_answer_belong_together_whichever_word_comes_first() {
        let mut small = Said(vec![("stop".into(), true), ("lamp".into(), false)]);
        let judge = Judge::start(Sure(vec![0.9, 0.0, 0.9], None)).unwrap();
        let mut pair = Pair::new(&small, &limits(), judge, true).unwrap();
        let heard = pair.hear(&mut small, &steps(0.9, 0.9, 3)).unwrap();
        assert_eq!(heard[1].to.as_deref(), Some("lamp"));
        assert_eq!(pair.spent.answers, 1);
    }

    #[test]
    fn the_loop_goes_on_while_the_larger_one_works_and_the_answer_is_dated_by_its_sound() {
        let (may, wait) = mpsc::channel();
        let (mut small, mut pair) = pair(Sure(vec![0.0, 0.0, 0.9], Some(wait)), false);
        assert!(
            pair.hear(&mut small, &steps(0.5, 0.0, 10))
                .unwrap()
                .is_empty()
        );
        assert_eq!((pair.asked, pair.at), (1, 10));
        may.send(()).unwrap();
        let mut heard = Vec::new();
        let until = Instant::now() + Duration::from_secs(5);
        while heard.is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
            heard = pair.hear(&mut small, &steps(0.0, 0.0, 1)).unwrap();
        }
        assert_eq!((heard[0].at, heard[0].verdict), (3, Verdict::Yes));
        assert_eq!(heard[0].at + heard[0].back, pair.at);
    }

    #[test]
    fn an_answer_of_before_a_forget_is_let_go() {
        let (may, wait) = mpsc::channel();
        let (mut small, mut pair) = pair(Sure(vec![0.0, 0.0, 0.9], Some(wait)), false);
        pair.hear(&mut small, &steps(0.5, 0.0, 4)).unwrap();
        assert_eq!(pair.asked, 1);
        pair.forget(&small).unwrap();
        may.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert!(
            pair.hear(&mut small, &steps(0.0, 0.0, 5))
                .unwrap()
                .is_empty()
        );
    }

    /// One that breaks off once it is let.
    struct Breaks(mpsc::Receiver<()>);

    impl Large for Breaks {
        fn ask(&mut self, _: Vec<f32>) -> Result<Vec<f32>, String> {
            let _ = self.0.recv();
            panic!("the larger model broke off, as this test has it");
        }
    }

    #[test]
    fn a_larger_one_that_broke_off_on_a_forgotten_question_is_told_at_the_next() {
        let (may, wait) = mpsc::channel();
        let mut small = Said(vec![("lamp".into(), false), ("stop".into(), true)]);
        let judge = Judge::start(Breaks(wait)).unwrap();
        let mut pair = Pair::new(&small, &limits(), judge, false).unwrap();
        pair.hear(&mut small, &steps(0.5, 0.0, 3)).unwrap();
        pair.forget(&small).unwrap();
        may.send(()).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        let mut told = Ok(Vec::new());
        while told.is_ok() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
            told = pair.hear(&mut small, &steps(0.5, 0.0, 1));
        }
        assert_eq!(told, Err("the larger model's thread is gone".into()));
    }

    #[test]
    fn two_sounds_share_the_larger_one_and_the_second_asks_as_soon_as_it_is_free() {
        let (may, wait) = mpsc::channel();
        let (mut small, mut one) = pair(Sure(vec![0.0, 0.0, 0.9], Some(wait)), false);
        let mut other = Pair::new(&small, &limits(), one.judge.clone(), false).unwrap();
        one.hear(&mut small, &steps(0.5, 0.0, 3)).unwrap();
        other.hear(&mut small, &steps(0.5, 0.0, 4)).unwrap();
        assert_eq!((one.asked, other.asked, other.not_free), (1, 0, 2));
        may.send(()).unwrap();
        while one.judge.busy.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        other.hear(&mut small, &steps(0.5, 0.0, 1)).unwrap();
        assert_eq!(other.asked, 1);
        may.send(()).unwrap();
    }

    #[test]
    fn both_scores_are_one_from_0_to_1() {
        let scale = [-2.0, 0.0, 2.0];
        assert!((both(0.5, 0.5, scale) - 0.7).abs() < 1e-6);
        assert!(both(0.0, 0.0, scale) < 1e-9 && both(1.0, 1.0, scale) > 1.0 - 1e-9);
    }
}
