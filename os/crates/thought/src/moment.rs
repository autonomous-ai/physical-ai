//! A moment kept for good with its picture (the PM's 23:49 on #12464, point 5): the stream's model
//! writes `- note: to keep: <what happened>` when a moment has strong feeling, and only it decides
//! that. The picture of that step is described fully in a call of its own, then both go to
//! `pai-memory` as a private `memory/remember` ask (`pai_msgs::memory_moment`, contract 0.103).
//! The note's words go to memory as every note's do; every other picture is dropped.
use crate::describe::{self, PROMPT};
use crate::stream::{Call, Frame, SAID_CHARS, SAID_ROOM, ago, with_pictures};
use pai_bus::service::Client;
use pai_mind::model::{Ask, Model};
use pai_msgs::FeltKind;
use pai_msgs::memory_moment::{MOST_BYTES, MOST_TEXT, Moment, OP};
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
    id: String,
    moment: Moment,
    jpeg: Vec<u8>,
    call: Call,
}

/// A moment ready for memory, and its picture.
pub struct Ready {
    /// The step's id.
    pub id: String,
    pub moment: Moment,
    pub jpeg: Vec<u8>,
}

/// What came of the picture of a moment the stream chose to keep.
enum Came {
    /// Being described or on its way to memory.
    Pending,
    Kept,
    /// In a few words, for the stream.
    Lost(String),
}

/// A moment the stream chose to keep, told to it afterwards with what came of it (contract 0.116).
struct Chosen {
    id: String,
    at_us: u64,
    what: String,
    /// How old its picture was, when it has one.
    picture_age_us: Option<u64>,
    came: Came,
}

/// The pictures of the last steps, and the moment being described.
pub struct Moments {
    model: Arc<dyn Model>,
    held: VecDeque<Held>,
    writing: Option<Writing>,
    kept_us: Option<u64>,
    /// Oldest first, as many as fit [`SAID_ROOM`], whatever their age.
    chosen: VecDeque<Chosen>,
}

impl Moments {
    pub fn new(model: Arc<dyn Model>) -> Self {
        Self {
            model,
            held: VecDeque::new(),
            writing: None,
            kept_us: None,
            chosen: VecDeque::new(),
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
        let lost = if soon {
            Some("you had kept another just before it")
        } else if self.writing.is_some() {
            Some("the one before it was still being written down")
        } else if seen.is_none() {
            Some("you had no picture of it")
        } else {
            None
        };
        self.chosen.push_back(Chosen {
            id: id.to_owned(),
            at_us: began_us,
            what: what.trim().to_owned(),
            picture_age_us: seen
                .filter(|_| lost.is_none())
                .map(|seen| began_us.saturating_sub(seen.frame.at_us)),
            came: lost.map_or(Came::Pending, |why| Came::Lost(why.to_owned())),
        });
        keep_to_room(&mut self.chosen);
        let Some(seen) = seen.filter(|_| lost.is_none()) else {
            return false;
        };
        let ask = Ask {
            messages: vec![
                json!({"role": "system", "content": PROMPT.trim()}),
                json!({"role": "user", "content": with_pictures(
                    "What you see now:",
                    &[&seen.frame.data_url()],
                )}),
            ],
            what: "a moment kept",
            ..Ask::default()
        };
        self.writing = Some(Writing {
            id: id.to_owned(),
            moment: Moment {
                op: OP.to_owned(),
                at_unix_ms: seen.at_unix_ms,
                feeling: felt,
                text: what.trim().to_owned(),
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
            id,
            mut moment,
            jpeg,
            ..
        } = self.writing.take()?;
        let seen = said.ok().and_then(|said| describe::read(&said).seen);
        let seen = seen.unwrap_or_default();
        // What happened, then what the picture shows.
        let mut text = format!("{}\n{}", moment.text, seen);
        let mut end = text.len().min(MOST_TEXT);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.trim_end().clone_into(&mut moment.text);
        Some(Ready { id, moment, jpeg })
    }

    /// The camera closed: every picture goes, and the moment not yet handed over with it.
    pub fn let_go(&mut self) {
        self.held.clear();
        if let Some(writing) = self.writing.take() {
            self.came(&writing.id, Err("your eyes closed first".to_owned()));
        }
    }

    /// A picture without a final description cannot be checked. Completed
    /// independent notes still have their own identity.
    pub fn forget_about(&mut self, change: &pai_msgs::thought_forget::ForgetChange) {
        self.held.clear();
        self.writing = None;
        self.chosen
            .retain(|c| !matches!(c.came, Came::Pending) && !change.matches(&c.what));
    }

    /// Something was forgotten: every picture goes, and every moment chosen, which may hold it.
    pub fn forget(&mut self) {
        self.let_go();
        self.chosen.clear();
    }

    /// What memory did with the moment of the step `id`: `Err` with why it wasn't kept.
    pub fn came(&mut self, id: &str, came: Result<(), String>) {
        if let Some(chosen) = self.chosen.iter_mut().find(|chosen| chosen.id == id) {
            chosen.came = came.map_or_else(Came::Lost, |()| Came::Kept);
        }
    }

    /// When the oldest moment told was chosen.
    pub fn since_us(&self) -> Option<u64> {
        self.chosen.iter().map(|chosen| chosen.at_us).min()
    }

    /// The moments the stream chose to keep, oldest first, each with how long ago and what came of
    /// its picture, for the stream to read. Whether memory took the note's
    /// words isn't said: nothing tells the stream.
    pub fn told(&self, now_us: u64) -> Vec<String> {
        self.chosen
            .iter()
            .map(|chosen| {
                let what: String = chosen.what.chars().take(SAID_CHARS).collect();
                let came = match (&chosen.came, chosen.picture_age_us) {
                    (Came::Pending, _) => "its picture is being put away".to_owned(),
                    (Came::Kept, Some(age_us)) => format!(
                        "kept with its picture, taken {} s before",
                        age_us / 1_000_000
                    ),
                    (Came::Kept, None) => "kept with its picture".to_owned(),
                    (Came::Lost(why), _) => format!("its picture was lost: {why}"),
                };
                format!(
                    "{}: \"{}\" ({came})",
                    ago(now_us.saturating_sub(chosen.at_us)),
                    what.replace('"', "'").replace(['\n', '\r'], " ")
                )
            })
            .collect()
    }
}

/// Lets the oldest moments chosen go until the rest fits [`SAID_ROOM`], their only limit.
fn keep_to_room(chosen: &mut VecDeque<Chosen>) {
    let size = |one: &Chosen| one.what.chars().count().min(SAID_CHARS);
    let mut used: usize = chosen.iter().map(size).sum();
    while used > SAID_ROOM {
        let Some(gone) = chosen.pop_front() else {
            return;
        };
        used -= size(&gone);
    }
}

/// Hands `ready` to memory: `Err` with why it wasn't kept, in a few words that hold none of its.
pub fn hand(client: &mut Client, ready: &Ready) -> Result<(), String> {
    if ready.jpeg.is_empty() || ready.jpeg.len() > MOST_BYTES {
        return Err("a picture memory can't take".to_owned());
    }
    ready.moment.check().map_err(|error| error.to_string())?;
    let body = serde_json::to_value(&ready.moment).map_err(|_| "not JSON".to_owned())?;
    let id = format!("moment-{}", ready.id);
    // Memory refuses with a code alone, never the ask's words.
    client
        .call_attached(&id, &body, Some(&ready.jpeg), 0, WAIT)
        .map(drop)
        .map_err(|error| error.to_string().chars().take(80).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Bus;
    use pai_bus::service::{Caller, Server};
    use pai_mind::model::{End, Scripted, Turn};
    use pai_msgs::memory_moment::{SERVER, SERVICE, TYPE};

    const S: u64 = 1_000_000;

    fn moments(turns: Vec<Turn>) -> Moments {
        Moments::new(Scripted::new(turns))
    }

    fn frame(at_us: u64, mark: u8) -> Frame {
        Frame {
            at_us,
            jpeg: vec![0xff, 0xd8, mark],
            changed_pct: None,
            large: None,
            pose: None,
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
            Turn::says(&["seen: Mai laughs behind a cake."]),
            Turn::says(&["seen: A letter."]),
        ]);
        assert!(!moments.keep("s-0", S, "x", None), "no picture");
        assert_eq!(
            moments.told(4 * S),
            ["3 s ago: \"x\" (its picture was lost: you had no picture of it)"]
        );
        for (at, mark) in [(10, 1), (12, 2), (14, 3)] {
            moments.saw(frame(at * S, mark), at * 1000);
        }
        assert!(moments.keep("s-1", 13 * S, "her birthday", Some(FeltKind::Happy)));
        assert!(!moments.keep("s-2", 14 * S, "her birthday", None));
        let kept = ready(&mut moments).await;
        assert_eq!(kept.jpeg[2], 2);
        assert_eq!(
            (kept.moment.at_unix_ms, kept.moment.feeling),
            (12_000, Some(FeltKind::Happy))
        );
        assert_eq!(kept.id, "s-1");
        assert_eq!(kept.moment.text, "her birthday\nMai laughs behind a cake.");
        let told = moments.told(15 * S);
        assert_eq!(
            told[1],
            "2 s ago: \"her birthday\" (its picture is being put away)"
        );
        assert_eq!(
            told[2],
            "1 s ago: \"her birthday\" (its picture was lost: you had kept another \
             just before it)"
        );
        // However long ago, it's still told.
        moments.came("s-1", Ok(()));
        assert!(
            moments.told(3613 * S)[1]
                .ends_with("\"her birthday\" (kept with its picture, taken 1 s before)")
        );
        moments.came("s-1", Err("full".to_owned()));
        assert!(moments.told(15 * S)[1].ends_with("(its picture was lost: full)"));
        assert!(!moments.keep("s-3", 40 * S, "still", None), "too soon");
        assert!(!moments.keep("s-4", 80 * S, "x", None), "an old picture");
        moments.saw(frame(90 * S, 4), 90_000);
        assert!(moments.keep("s-5", 90 * S, "a letter came", None));
    }

    /// Only room lets a moment chosen go, the oldest first: never how many there are.
    #[test]
    fn only_room_limits_the_moments_told() {
        let mut moments = moments(Vec::new());
        for n in 0..40 {
            moments.keep(&format!("s-{n}"), S, "short", None);
        }
        assert_eq!(moments.told(S).len(), 40);
        for n in 0..SAID_ROOM / SAID_CHARS {
            moments.keep(&format!("l-{n}"), S, &"x".repeat(2 * SAID_CHARS), None);
        }
        let told = moments.told(S);
        assert_eq!(told.len(), SAID_ROOM / SAID_CHARS);
        assert!(told.iter().all(|told| !told.contains("short")));
    }

    #[test]
    fn forgetting_one_moment_keeps_the_others_and_ignores_late_results() {
        let mut moments = moments(vec![]);
        moments.keep("s-1", S, "red bicycle", None);
        moments.keep("s-2", 2 * S, "a rose", None);
        moments.forget_about(&pai_msgs::thought_forget::ForgetChange {
            before: "a".into(),
            after: "b".into(),
            about: vec![vec!["bicycle".into()]],
        });
        moments.came("s-1", Ok(()));
        let told = moments.told(3 * S);
        assert_eq!(told.len(), 1);
        assert!(told[0].contains("rose"));
    }

    /// With no description the picture is still kept; a forget or a closed camera takes it all.
    #[tokio::test]
    async fn a_failed_description_keeps_the_picture_and_a_forget_nothing() {
        let mut moments = moments(vec![
            Turn::says(&["seen: x"]).ending(End::Failed),
            Turn::says(&["y"]),
        ]);
        moments.saw(frame(S, 1), 1000);
        assert!(moments.keep("s-1", S, "news", None));
        assert_eq!(ready(&mut moments).await.moment.text, "news");
        moments.saw(frame(70 * S, 2), 70_000);
        assert!(moments.keep("s-2", 70 * S, "news", None));
        moments.let_go();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(moments.ready().is_none());
        assert!(!moments.keep("s-3", 200 * S, "news", None));
        assert!(moments.told(200 * S)[1].ends_with("was lost: your eyes closed first)"));
        // A forget takes what was chosen too, and an answer that comes after it tells nothing.
        moments.forget();
        moments.came("s-1", Ok(()));
        assert!(moments.told(200 * S).is_empty());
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
            &[pai_bus::Writer::new("pai-thought.service", "root")],
            caller("pai-thought.service"),
        )
        .unwrap();
        let memory = std::thread::spawn(move || {
            let mut got = Vec::new();
            for answer in [Ok(json!({"ok": true})), Err("full".to_owned())] {
                let mut request = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                let jpeg = request.attachment(MOST_BYTES).unwrap();
                got.push((
                    serde_json::from_value::<Moment>(request.body.clone()).unwrap(),
                    jpeg,
                ));
                server.reply(request, answer).unwrap();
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
            id: id.into(),
            moment: Moment {
                op: OP.into(),
                at_unix_ms: 5,
                feeling: Some(FeltKind::Happy),
                text: "her birthday\nA cake.".into(),
            },
            jpeg: vec![0xff, 0xd8, 7],
        };
        assert_eq!(hand(&mut client, &ready("s-1")), Ok(()));
        let refused = hand(&mut client, &ready("s-2")).unwrap_err();
        assert!(refused.contains("full"), "{refused}");
        let got = memory.join().unwrap();
        assert_eq!(got[0], (ready("s-1").moment, Some(vec![0xff, 0xd8, 7])));
    }
}
