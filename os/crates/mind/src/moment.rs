//! `mind/moment` (`docs/brain-v3-contract.md`): the choice (`pai-policy`) lets the impulses with
//! words through at an opening, and asks the mind to say them. The mind words them in one model
//! call, says them through the voice (`voice/say`), and answers `{taken, said}` as soon as the
//! voice has taken the first words, inside the choice's deadline. It publishes `mind/decision`
//! (`cause: moment`).
//!
//! First version:
//! - It takes the `moment` and `own` impulses with words (the hello, the lamp's own line for
//!   company). An `owed` impulse is never taken: its words (a reminder's) stay with its skill and
//!   never travel on the bus, so the mind has nothing true to say, and the choice runs the skill
//!   plain instead.
//! - What a person is doing (`world/doing`) is not read: the choice already holds an impulse while
//!   the person is busy, and contract 0.5 keeps it out of the model.
//! - Nothing is said once the deadline has passed: the choice then runs the skill itself, and the
//!   lamp never says one thing twice. A person's line coming in the meantime stops the rest.
use crate::clauses::Clauses;
use crate::model::{Ask, Piece};
use crate::{Decision, Mind, new_id, prompt};
use pai_bus::Bus;
use pai_bus::service::{Request, Server, Writer};
use pai_msgs::{Impulse, ImpulseKind, MindMomentRequest};
use serde_json::{Value, json};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The choice, the one caller of `mind/moment` on a lamp.
pub const POLICY: Writer = Writer::new("pai-policy.service", "pai");
/// Who may ask: the choice; off Linux (the simulator) also the developer's own processes.
#[cfg(target_os = "linux")]
pub const CALLERS: &[Writer] = &[POLICY];
#[cfg(not(target_os = "linux"))]
pub const CALLERS: &[Writer] = &[POLICY, Writer::same_user()];
/// Kept back from the choice's deadline for the answer's way back.
pub const MARGIN: Duration = Duration::from_millis(150);

/// Short codes for a moment that said nothing.
pub mod quiet {
    /// None of the impulses asked is one the mind words.
    pub const NOTHING_TAKEN: &str = "nothing_taken";
    /// The first words were not ready, or not taken by the voice, before the deadline.
    pub const LATE: &str = "late";
    /// The voice refused the words or isn't there.
    pub const VOICE: &str = "voice";
    /// The model failed or said nothing.
    pub const MODEL: &str = "model_failed";
}

/// How the lamp words what it has to say at a moment.
pub const ASK: &str = "Say now, in one short spoken turn, what you have to say at this moment. \
It is your own: nobody asked. Keep it to one or two short sentences, warm and natural, and don't \
ask more than one question. What you have to say:";

/// The model's ask for these impulses: what each is, by its skill, kind and facts. No words come
/// with an impulse: only numbers and states.
pub fn ask_of(impulses: &[Impulse]) -> String {
    let mut text = String::from(ASK);
    for impulse in impulses {
        let kind = match impulse.kind {
            ImpulseKind::Moment => "a moment that fits",
            ImpulseKind::Own => "something you want yourself",
            ImpulseKind::Owed => "something owed",
        };
        let facts = serde_json::to_string(&impulse.facts).unwrap_or_default();
        text.push_str(&format!("\n- {} ({kind}); facts: {facts}", impulse.skill));
    }
    text
}

/// Which of the asked impulses the mind words: those asked, standing, with words, and not owed.
pub fn wordable(asked: &[String], standing: &[Impulse]) -> Vec<Impulse> {
    standing
        .iter()
        .filter(|impulse| asked.contains(&impulse.id))
        .filter(|impulse| impulse.words && impulse.kind != ImpulseKind::Owed)
        .cloned()
        .collect()
}

/// What a moment came to: the impulses taken, and whether anything was said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    pub taken: Vec<String>,
    pub said: bool,
}

impl Mind {
    /// One moment. `answer` is called once, as soon as it is known: the impulses taken once the
    /// voice has taken the first words, or none. The rest of the words are then said, and the
    /// decision published.
    pub async fn moment(
        &self,
        asked: MindMomentRequest,
        answer: impl FnOnce(Taken) + Send,
    ) -> Decision {
        let started = Instant::now();
        let deadline = Duration::from_millis(u64::from(asked.deadline_ms)).saturating_sub(MARGIN);
        let line_turn = self.newest.load(Ordering::SeqCst);
        let id = new_id("d");
        let standing = self.standing().await;
        let taken = wordable(&asked.impulses, &standing);
        let cause_id = taken
            .first()
            .map(|impulse| impulse.id.clone())
            .or_else(|| asked.impulses.first().cloned())
            .unwrap_or_else(|| id.clone());
        let decide = |said: bool, quiet: Option<&str>| Decision {
            id: id.clone(),
            cause: "moment".to_owned(),
            cause_id: cause_id.clone(),
            acts: Vec::new(),
            said,
            quiet: quiet.map(str::to_owned),
        };
        let mut answer = Some(answer);
        let mut reply = |taken: Taken| {
            if let Some(answer) = answer.take() {
                answer(taken);
            }
        };
        let nothing = Taken {
            taken: Vec::new(),
            said: false,
        };
        if taken.is_empty() {
            reply(nothing);
            let decision = decide(false, Some(quiet::NOTHING_TAKEN));
            self.decisions.publish(&decision);
            return decision;
        }
        let world = self.world().await;
        let system = prompt(world.as_ref(), &[]);
        let mut pieces = self
            .model
            .ask(Ask::line(&system, &ask_of(&taken), Vec::new()));
        let mut clauses = Clauses::default();
        // The first words: one clause, before the deadline.
        let first = tokio::time::timeout(deadline.saturating_sub(started.elapsed()), async {
            loop {
                match pieces.recv().await {
                    Some(Piece::Text(text)) => {
                        if let Some(first) = clauses.push(&text).into_iter().next() {
                            return Ok(first);
                        }
                    }
                    Some(Piece::Calls(_)) => {}
                    Some(Piece::Done) => return clauses.finish().ok_or(quiet::MODEL),
                    Some(Piece::Failed(_)) | None => return Err(quiet::MODEL),
                }
            }
        })
        .await;
        let first = match first {
            Ok(Ok(first)) => first,
            Ok(Err(why)) => return self.quiet(&mut reply, nothing, decide(false, Some(why))),
            Err(_) => {
                return self.quiet(&mut reply, nothing, decide(false, Some(quiet::LATE)));
            }
        };
        // Said through the voice; taken once the voice has taken it, inside the deadline.
        let left = deadline.saturating_sub(started.elapsed());
        let said = self.say(&id, 1, first, left).await;
        if !said.is_ok_and(|taken| taken) || started.elapsed() > deadline {
            let why = if started.elapsed() > deadline {
                quiet::LATE
            } else {
                quiet::VOICE
            };
            return self.quiet(&mut reply, nothing, decide(false, Some(why)));
        }
        reply(Taken {
            taken: taken.iter().map(|impulse| impulse.id.clone()).collect(),
            said: true,
        });
        // The rest, said once the model has written it, unless a person has begun a line.
        let mut rest = Vec::new();
        loop {
            match pieces.recv().await {
                Some(Piece::Text(text)) => rest.extend(clauses.push(&text)),
                Some(Piece::Done) => {
                    rest.extend(clauses.finish());
                    break;
                }
                Some(Piece::Calls(_)) => {}
                Some(Piece::Failed(_)) | None => break,
            }
        }
        if !rest.is_empty() && self.newest.load(Ordering::SeqCst) == line_turn {
            let _ = self
                .say(&id, 2, rest.join(" "), Duration::from_secs(3))
                .await;
        }
        let decision = decide(true, None);
        self.decisions.publish(&decision);
        decision
    }

    fn quiet(&self, reply: &mut impl FnMut(Taken), nothing: Taken, decision: Decision) -> Decision {
        reply(nothing);
        self.decisions.publish(&decision);
        decision
    }

    /// The words said through the voice: whether the voice took them within `within`.
    async fn say(&self, id: &str, n: u32, text: String, within: Duration) -> Result<bool, String> {
        let actors = self.actors.clone();
        let call_id = format!("{id}-s{n}");
        let asked = tokio::task::spawn_blocking(move || actors.say(&call_id, &text));
        match tokio::time::timeout(within, asked).await {
            Ok(Ok(Ok(()))) => Ok(true),
            Ok(Ok(Err(why))) => Err(why),
            _ => Ok(false),
        }
    }

    async fn standing(&self) -> Vec<Impulse> {
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || senses.impulses())
            .await
            .unwrap_or_default()
    }
}

/// Serves `mind/moment` until `stop` is set: each ask is answered by [`Mind::moment`], on
/// `runtime`, as soon as it knows what it took. A caller gone before its answer is logged, and the
/// door goes on. Blocking: run it on a thread of its own.
pub fn serve(
    bus: &Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    let server = Server::bind(
        bus,
        MindMomentRequest::SERVICE,
        MindMomentRequest::STEM,
        crate::bus_door::SOURCE,
        CALLERS,
    )?;
    serve_on(server, mind, runtime, stop)
}

/// [`serve`] on a server already bound: the tests' seam, as a test names its caller through the
/// bus's `bind_for_test` (off Linux no kernel names one).
pub fn serve_on(
    mut server: Server,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    let (done_tx, done_rx) = std::sync::mpsc::channel::<(Request, Result<Value, String>)>();
    while !stop.load(Ordering::SeqCst) {
        while let Ok((request, outcome)) = done_rx.try_recv() {
            if let Err(error) = server.reply(request, outcome) {
                eprintln!(
                    "pai-mind: mind/moment: an answer not delivered: {}",
                    error.kind()
                );
            }
        }
        let request = match server.recv(Duration::from_millis(20)) {
            Ok(Some(request)) => request,
            Ok(None) => continue,
            Err(error) => {
                eprintln!(
                    "pai-mind: mind/moment: a request not read: {}",
                    error.kind()
                );
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        let asked = serde_json::from_value::<MindMomentRequest>(request.body.clone());
        let asked = match asked {
            Ok(asked) if asked.check().is_ok() => asked,
            _ => {
                if let Err(error) = server.reply(request, Err("bad_request".into())) {
                    eprintln!(
                        "pai-mind: mind/moment: a refusal not delivered: {}",
                        error.kind()
                    );
                }
                continue;
            }
        };
        let (mind, done) = (mind.clone(), done_tx.clone());
        runtime.spawn(async move {
            let mut request = Some(request);
            mind.moment(asked, move |taken| {
                if let Some(request) = request.take() {
                    let body = json!({"taken": taken.taken, "said": taken.said});
                    let _ = done.send((request, Ok(body)));
                }
            })
            .await;
        });
    }
    Ok(())
}
