//! A moment kept for good with its picture (the PM's 23:49 on #12464, point 5): the stream's model
//! writes `- note: to keep: <what happened>` when a moment has strong feeling, and only it decides
//! that. The picture of that step is described fully in a call of its own, then both go to
//! `pai-memory` through the private `memory/moment` (`pai_msgs::memory_moment`, contract 0.103).
//! The note's words go to memory as every note's do; every other picture is dropped.
use crate::describe::{self, PROMPT};
use crate::stream::{Call, Frame, with_pictures};
use pai_bus::service::Client;
use pai_mind::model::{Ask, Model};
use pai_msgs::FeltKind;
use pai_msgs::memory_moment::{Answer, MOST_BYTES, MOST_TEXT, Moment};
use serde_json::json;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

/// How far back a picture is held for the step that saw it: a whole step and its answer.
pub const HOLDS: Duration = Duration::from_secs(15);
/// The least time between two kept moments, so one long moment named at every step is one.
pub const EVERY: Duration = Duration::from_secs(60);
/// The most one ask of memory may take.
pub const WAIT: Duration = Duration::from_secs(2);

struct Held {
    frame: Frame,
    at_unix_ms: u64,
}

struct Writing {
    moment: Moment,
    jpeg: Vec<u8>,
    call: Call,
}

/// A moment ready for memory, and its picture.
pub struct Ready {
    pub moment: Moment,
    pub jpeg: Vec<u8>,
}

/// The pictures of the last steps, and the moment being described.
pub struct Moments {
    model: Arc<dyn Model>,
    held: VecDeque<Held>,
    writing: Option<Writing>,
    kept_us: Option<u64>,
}

impl Moments {
    pub fn new(model: Arc<dyn Model>) -> Self {
        Self {
            model,
            held: VecDeque::new(),
            writing: None,
            kept_us: None,
        }
    }

    /// A picture the stream is shown, taken at `at_unix_ms`.
    pub fn saw(&mut self, frame: Frame, at_unix_ms: u64) {
        let from = frame.at_us.saturating_sub(HOLDS.as_micros() as u64);
        self.held.retain(|held| held.frame.at_us >= from);
        self.held.push_back(Held { frame, at_unix_ms });
    }

    /// The step `id`, begun at `began_us`, chose to keep what it saw: whether a picture of it is
    /// kept. Not with no picture that recent, nor within [`EVERY`] of the last.
    pub fn keep(&mut self, id: &str, began_us: u64, what: &str, felt: Option<FeltKind>) -> bool {
        let soon = self
            .kept_us
            .is_some_and(|kept| began_us.saturating_sub(kept) < EVERY.as_micros() as u64);
        let from = began_us.saturating_sub(HOLDS.as_micros() as u64);
        let seen = self
            .held
            .iter()
            .rev()
            .find(|held| (from..=began_us).contains(&held.frame.at_us));
        let Some(seen) = seen.filter(|_| !soon && self.writing.is_none()) else {
            return false;
        };
        let ask = Ask {
            messages: vec![
                json!({"role": "system", "content": PROMPT.trim()}),
                json!({"role": "user", "content": with_pictures(
                    "You have no description yet. What you see now:",
                    &[&seen.frame.data_url()],
                )}),
            ],
            tools: Vec::new(),
        };
        self.writing = Some(Writing {
            moment: Moment {
                id: id.to_owned(),
                at_unix_ms: seen.at_unix_ms,
                felt,
                what: what.to_owned(),
                text: String::new(),
            },
            jpeg: seen.frame.jpeg.clone(),
            call: Call::start(&self.model, ask, describe::WITHIN),
        });
        self.kept_us = Some(began_us);
        true
    }

    /// The moment once its picture is described; with no description when the model gave none, so
    /// the picture isn't lost with it.
    pub fn ready(&mut self) -> Option<Ready> {
        let said = self.writing.as_mut()?.call.taken()?;
        let Writing {
            mut moment, jpeg, ..
        } = self.writing.take()?;
        let text = said.unwrap_or_default();
        let text = text.trim();
        let mut end = text.len().min(MOST_TEXT);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text[..end].trim_end().clone_into(&mut moment.text);
        Some(Ready { moment, jpeg })
    }

    /// The camera closed, or something was forgotten: every picture goes, and the moment not yet
    /// handed over with it.
    pub fn let_go(&mut self) {
        self.held.clear();
        self.writing = None;
    }
}

/// Hands `ready` to memory: `Err` with why it wasn't kept, in a few words that hold none of its.
pub fn hand(client: &mut Client, ready: &Ready) -> Result<(), String> {
    if ready.jpeg.is_empty() || ready.jpeg.len() > MOST_BYTES {
        return Err("a picture memory can't take".to_owned());
    }
    ready.moment.check().map_err(|error| error.to_string())?;
    let body = serde_json::to_value(&ready.moment).map_err(|_| "not JSON".to_owned())?;
    let id = format!("moment-{}", ready.moment.id);
    let (answer, _) = client
        .call_attached(&id, &body, Some(&ready.jpeg), 0, WAIT)
        .map_err(|error| format!("no answer from memory: {}", error.kind()))?;
    match serde_json::from_value::<Answer>(answer) {
        Ok(Answer { taken: true, .. }) => Ok(()),
        Ok(Answer { why, .. }) => Err(why.unwrap_or_else(|| "refused".to_owned())),
        Err(_) => Err("an answer memory doesn't give".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Bus;
    use pai_bus::service::{Caller, Server};
    use pai_mind::model::{End, Scripted, Turn};
    use pai_msgs::memory_moment::{CALLERS, SERVER, SERVICE, TYPE};

    const S: u64 = 1_000_000;

    fn moments(turns: Vec<Turn>) -> Moments {
        Moments::new(Scripted::new(turns))
    }

    fn frame(at_us: u64, mark: u8) -> Frame {
        Frame {
            at_us,
            jpeg: vec![0xff, 0xd8, mark],
        }
    }

    async fn ready(moments: &mut Moments) -> Ready {
        for _ in 0..200 {
            if let Some(ready) = moments.ready() {
                return ready;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("never ready");
    }

    /// The picture kept is the one the step saw, not a later one, with its own time; the same
    /// long moment named again soon is not a second one.
    #[tokio::test]
    async fn the_picture_of_the_step_is_kept_once() {
        let mut moments = moments(vec![
            Turn::says(&["Mai laughs behind a cake."]),
            Turn::says(&["A letter."]),
        ]);
        assert!(!moments.keep("s-0", S, "x", None), "no picture");
        for (at, mark) in [(10, 1), (12, 2), (14, 3)] {
            moments.saw(frame(at * S, mark), at * 1000);
        }
        assert!(moments.keep("s-1", 13 * S, "her birthday", Some(FeltKind::Glad)));
        assert!(!moments.keep("s-2", 14 * S, "her birthday", None));
        let kept = ready(&mut moments).await;
        assert_eq!(kept.jpeg[2], 2);
        assert_eq!(
            (kept.moment.at_unix_ms, kept.moment.felt),
            (12_000, Some(FeltKind::Glad))
        );
        assert_eq!(kept.moment.text, "Mai laughs behind a cake.");
        assert!(!moments.keep("s-3", 40 * S, "still", None), "too soon");
        assert!(!moments.keep("s-4", 80 * S, "x", None), "an old picture");
        moments.saw(frame(90 * S, 4), 90_000);
        assert!(moments.keep("s-5", 90 * S, "a letter came", None));
    }

    /// With no description the picture is still kept; a forget or a closed camera takes it all.
    #[tokio::test]
    async fn a_failed_description_keeps_the_picture_and_a_forget_nothing() {
        let mut moments = moments(vec![
            Turn::says(&["x"]).ending(End::Failed),
            Turn::says(&["y"]),
        ]);
        moments.saw(frame(S, 1), 1000);
        assert!(moments.keep("s-1", S, "news", None));
        assert_eq!(ready(&mut moments).await.moment.text, "");
        moments.saw(frame(70 * S, 2), 70_000);
        assert!(moments.keep("s-2", 70 * S, "news", None));
        moments.let_go();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(moments.ready().is_none());
        assert!(!moments.keep("s-3", 200 * S, "news", None));
    }

    /// Memory gets the moment and the very bytes of its picture; a refusal comes back as its code.
    #[test]
    fn memory_is_handed_the_moment_and_its_picture() {
        let root = tempfile::Builder::new()
            .prefix("thm")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let caller = |unit: &str| Caller {
            pid: std::process::id(),
            uid: 0,
            unit: Some(unit.to_owned()),
        };
        let mut server = Server::bind_private_for_test(
            &bus,
            SERVICE,
            TYPE,
            "memory",
            CALLERS,
            caller(CALLERS[0].unit),
        )
        .unwrap();
        let memory = std::thread::spawn(move || {
            let mut got = Vec::new();
            for answer in [
                json!({"taken": true}),
                json!({"taken": false, "why": "full"}),
            ] {
                let mut request = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                let jpeg = request.attachment(MOST_BYTES).unwrap();
                got.push((
                    serde_json::from_value::<Moment>(request.body.clone()).unwrap(),
                    jpeg,
                ));
                server.reply(request, Ok(answer)).unwrap();
            }
            got
        });
        const NAMED: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-memory.service", "root")];
        assert_eq!(SERVER[0].unit, NAMED[0].unit);
        let mut client = Client::new_private_from_naming(
            &bus,
            SERVICE,
            TYPE,
            "thought",
            NAMED,
            Box::new(move |_| Some(caller("pai-memory.service"))),
        )
        .unwrap();
        let ready = |id: &str| Ready {
            moment: Moment {
                id: id.into(),
                at_unix_ms: 5,
                felt: Some(FeltKind::Glad),
                what: "her birthday".into(),
                text: "A cake.".into(),
            },
            jpeg: vec![0xff, 0xd8, 7],
        };
        assert_eq!(hand(&mut client, &ready("s-1")), Ok(()));
        assert_eq!(hand(&mut client, &ready("s-2")), Err("full".to_owned()));
        let got = memory.join().unwrap();
        assert_eq!(got[0], (ready("s-1").moment, Some(vec![0xff, 0xd8, 7])));
    }
}
