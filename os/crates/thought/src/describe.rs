//! What a picture shows, written down fully beside the thought (the PM's 23:49 on #12464, point
//! 5): a call of its own to the stream's model, so no step waits for it. One runs at a time, and
//! the model says itself when a scene is still the one it last described. What it writes is kept
//! for the day by [`crate::seen::SeenDay`]; the picture goes with the call.
use crate::stream::{Call, Frame, with_pictures};
use pai_mind::model::{Ask, Model};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the model is asked (`deploy/robots/lamp/thought/describe.md`).
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/describe.md");
/// The least time between two descriptions' starts.
pub const EVERY: Duration = Duration::from_secs(10);
/// A description not whole in this long is let go.
pub const WITHIN: Duration = Duration::from_secs(20);
/// The model's answer for a scene it has already described.
const SAME: &str = "same";

/// How a description ended.
#[derive(Clone, PartialEq, Eq)]
pub enum Ended {
    /// Written, for the picture taken at `at_ms` on the wall clock.
    Written {
        at_ms: u64,
        text: String,
    },
    /// The scene is the one last described.
    Same,
    Failed(String),
}

/// Never its words.
impl std::fmt::Debug for Ended {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Written { at_ms, text } => write!(f, "Written({} bytes at {at_ms})", text.len()),
            Self::Same => write!(f, "Same"),
            Self::Failed(why) => write!(f, "Failed({why})"),
        }
    }
}

/// What the descriptions cost since last asked: for the journal, never their words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    /// Asked of the model, one picture each.
    pub asked: u32,
    pub written: u32,
    pub same: u32,
    pub failed: u32,
    /// The longest one that ended, from its ask to its end.
    pub longest_ms: u64,
}

/// Describes the newest picture, one at a time.
pub struct Describer {
    model: Arc<dyn Model>,
    running: Option<(Call, u64, Instant)>,
    cost: Cost,
    began_us: Option<u64>,
    last: Option<String>,
    /// [`WITHIN`], shorter in a test.
    within: Duration,
}

impl Describer {
    pub fn new(model: Arc<dyn Model>) -> Self {
        Self {
            model,
            running: None,
            cost: Cost::default(),
            began_us: None,
            last: None,
            within: WITHIN,
        }
    }

    /// A new picture, taken at `now_us` and `at_ms` on the wall clock: described if none is being
    /// described and [`EVERY`] has passed. Whether it is.
    pub fn show(&mut self, frame: &Frame, now_us: u64, at_ms: u64) -> bool {
        let due = self
            .began_us
            .is_none_or(|began| now_us.saturating_sub(began) >= EVERY.as_micros() as u64);
        if self.running.is_some() || !due {
            return false;
        }
        let before = match &self.last {
            Some(last) => format!("Your last description:\n{last}\n\nWhat you see now:"),
            None => "You have no description yet. What you see now:".to_owned(),
        };
        let ask = Ask {
            messages: vec![
                json!({"role": "system", "content": PROMPT.trim()}),
                json!({"role": "user", "content": with_pictures(&before, &[&frame.data_url()])}),
            ],
            tools: Vec::new(),
        };
        self.running = Some((
            Call::start(&self.model, ask, self.within),
            at_ms,
            Instant::now(),
        ));
        self.cost.asked += 1;
        self.began_us = Some(now_us);
        true
    }

    /// The description under way, once it has ended.
    pub fn taken(&mut self) -> Option<Ended> {
        let (call, at_ms, asked) = self.running.as_mut()?;
        let (said, at_ms, took) = (call.taken()?, *at_ms, asked.elapsed());
        self.running = None;
        let ended = match said {
            Err(why) => Ended::Failed(why),
            Ok(said) => {
                let text = said.trim();
                let bare = text.trim_matches(|c: char| !c.is_alphanumeric());
                if text.is_empty() {
                    Ended::Failed("empty".to_owned())
                } else if self.last.is_some() && bare.eq_ignore_ascii_case(SAME) {
                    Ended::Same
                } else {
                    self.last = Some(text.to_owned());
                    Ended::Written {
                        at_ms,
                        text: text.to_owned(),
                    }
                }
            }
        };
        match ended {
            Ended::Written { .. } => self.cost.written += 1,
            Ended::Same => self.cost.same += 1,
            Ended::Failed(_) => self.cost.failed += 1,
        }
        self.cost.longest_ms = self.cost.longest_ms.max(took.as_millis() as u64);
        Some(ended)
    }

    /// What they cost since this was last asked.
    pub fn take_cost(&mut self) -> Cost {
        std::mem::take(&mut self.cost)
    }

    /// The camera closed: the description under way goes with its picture.
    pub fn stop(&mut self) {
        self.running = None;
    }

    /// Something was forgotten: the last description goes too, and the one under way, which
    /// began before the forget.
    pub fn forget(&mut self) {
        self.stop();
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_mind::model::Piece;
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use tokio::sync::mpsc;

    /// A model that says each answer in turn, 40 ms after it is asked, and keeps what it was
    /// asked; with none left it never answers.
    #[derive(Default)]
    struct Says {
        answers: Mutex<VecDeque<&'static str>>,
        asked: Mutex<Vec<String>>,
    }

    impl Model for Says {
        fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
            self.asked
                .lock()
                .unwrap()
                .push(serde_json::to_string(&ask.messages).unwrap());
            let answer = self.answers.lock().unwrap().pop_front();
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(40)).await;
                match answer {
                    Some(answer) => {
                        let _ = tx.send(Piece::Text(answer.to_owned())).await;
                        let _ = tx.send(Piece::Done).await;
                    }
                    None => tx.closed().await,
                }
            });
            rx
        }
    }

    const S: u64 = 1_000_000;

    fn describer(answers: &[&'static str]) -> (Arc<Says>, Describer) {
        let model = Arc::new(Says {
            answers: Mutex::new(answers.iter().copied().collect()),
            ..Says::default()
        });
        (Arc::clone(&model), Describer::new(model))
    }

    fn frame() -> Frame {
        Frame {
            at_us: 0,
            jpeg: vec![0xff, 0xd8, 0xff],
            changed_pct: None,
        }
    }

    async fn ended(describer: &mut Describer) -> Ended {
        for _ in 0..200 {
            if let Some(ended) = describer.taken() {
                return ended;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("never ended");
    }

    fn written(at_ms: u64, text: &str) -> Ended {
        Ended::Written {
            at_ms,
            text: text.to_owned(),
        }
    }

    /// One at a time and no oftener than [`EVERY`]; the next is told the last, and "same" writes
    /// nothing and leaves the last as it was.
    #[tokio::test]
    async fn a_scene_is_written_once_and_the_same_one_not_again() {
        let (model, mut describer) = describer(&[
            "A man types. A red mug on the left.",
            " Same.\n",
            "He left.",
        ]);
        assert!(describer.show(&frame(), 0, 7));
        assert!(!describer.show(&frame(), 60 * S, 8), "one is under way");
        assert_eq!(
            ended(&mut describer).await,
            written(7, "A man types. A red mug on the left.")
        );
        assert!(!describer.show(&frame(), 9 * S, 9), "too soon");
        assert!(describer.show(&frame(), 10 * S, 10));
        assert_eq!(ended(&mut describer).await, Ended::Same);
        assert!(describer.show(&frame(), 20 * S, 20));
        assert_eq!(ended(&mut describer).await, written(20, "He left."));
        let asked = model.asked.lock().unwrap();
        assert!(asked[0].contains("no description yet") && asked[0].contains("image_url"));
        assert!(asked[2].contains("A red mug"), "told the last one written");
        let cost = describer.take_cost();
        assert_eq!(
            (cost.asked, cost.written, cost.same, cost.failed),
            (3, 2, 1, 0)
        );
        assert!(cost.longest_ms >= 40, "{cost:?}");
        assert_eq!(describer.take_cost(), Cost::default(), "counted once");
    }

    /// A forget lets go of the one under way and of the last: the next is told neither. With no
    /// last, "same" is a description like any other, never nothing.
    #[tokio::test]
    async fn a_forget_leaves_nothing_of_what_was_seen() {
        let (model, mut describer) = describer(&["A letter.", "The letter again.", "A desk."]);
        describer.show(&frame(), 0, 1);
        ended(&mut describer).await;
        describer.show(&frame(), 10 * S, 2);
        // Asked, and not answered yet.
        tokio::time::sleep(Duration::from_millis(10)).await;
        describer.forget();
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(describer.taken(), None);
        assert!(describer.show(&frame(), 20 * S, 3));
        assert_eq!(ended(&mut describer).await, written(3, "A desk."));
        assert!(!model.asked.lock().unwrap()[2].contains("etter"));
    }

    /// A model that never answers is let go after [`WITHIN`], and the next picture is described.
    #[tokio::test]
    async fn a_model_that_hangs_is_let_go() {
        let (_model, mut describer) = describer(&[]);
        describer.within = Duration::from_millis(50);
        assert!(describer.show(&frame(), 0, 1));
        assert!(matches!(ended(&mut describer).await, Ended::Failed(_)));
        assert!(describer.show(&frame(), 30 * S, 2));
    }
}
