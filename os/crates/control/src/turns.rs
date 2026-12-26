//! A paired computer's turn (`turn.start`, docs/control.md, "Turns and listening"): whoever speaks next speaks to the
//! lamp. `pai-hear` opens that line (`hearing/open`), the mind answers it as any line it was called by, and this door
//! follows it by its id to the end of its answer. Nothing here judges anything.
use crate::acts::{LOOK, SOURCE, new_id};
use pai_bus::{Bus, Subscriber, service::Client};
use pai_msgs::{
    ActNow, Actor, HearingLine, HearingOpen, MindDecision, ReadAgain, RobotOutcome, Went,
};
use serde_json::json;
use std::{
    collections::HashMap,
    io,
    time::{Duration, Instant},
};

/// How long the lamp waits for somebody to speak: the reply window `turn.start` promises.
pub const FOR: Duration = Duration::from_secs(20);

/// How a turn ended: `done`'s `how` and `why`.
pub type Over = (&'static str, Option<String>);

/// The way a turn goes: who opens the next line, and the three topics that tell what became of it.
pub struct Turn {
    bus: Bus,
    opens: Client,
    lines: Subscriber,
    decisions: Subscriber,
    ends: Subscriber,
    /// How the words of each decision went, newest last.
    went: HashMap<String, (Went, Option<String>)>,
}

impl Turn {
    /// Made before the ask, so that nothing quick is missed.
    pub fn new(bus: &Bus) -> io::Result<Self> {
        let (name, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
        let opens = Client::new_private_from(bus, name, of, SOURCE, HearingOpen::SERVER)?;
        Self::with(bus, opens)
    }

    fn with(bus: &Bus, opens: Client) -> io::Result<Self> {
        Ok(Self {
            bus: bus.clone(),
            opens,
            lines: bus.subscribe_typed(HearingLine::TOPIC, SOURCE, HearingLine::TYPE)?,
            decisions: bus.subscribe_typed(MindDecision::TOPIC, SOURCE, MindDecision::TYPE)?,
            ends: bus.subscribe_typed(RobotOutcome::TOPIC, SOURCE, RobotOutcome::TYPE)?,
            went: HashMap::new(),
        })
    }

    /// Opens the next line and waits for the end of its answer, for as long as `keep`: `line` is told the id of the
    /// line that was opened. A sound with no words in it asked nothing: the next one is waited for, in what is left of
    /// `within`.
    pub fn goes(mut self, within: Duration, keep: &dyn Fn() -> bool, line: impl Fn(&str)) -> Over {
        let until = Instant::now() + within;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let for_ms = u32::try_from(left.as_millis()).unwrap_or(u32::MAX);
            if for_ms == 0 {
                return dropped("nobody spoke");
            }
            // `pai-hear` tells that nobody spoke as the time is over: it is given a moment to say so.
            let limit = left + ActNow::EVERY;
            let asked = json!(HearingOpen { for_ms });
            let opened = match self.opens.call_while(&new_id(), &asked, limit, keep) {
                Ok(answer) => answer["line"].as_str().map(str::to_owned),
                Err(_) if !keep() => return dropped("ended by the computer"),
                Err(error) => return dropped(&unopened(&error)),
            };
            let Some(opened) = opened else {
                return dropped("the voice did not take it: unreadable");
            };
            line(&opened);
            match self.worded(&opened) {
                Ok(true) => return self.answered(&opened),
                Ok(false) => {}
                Err(why) => return dropped(why),
            }
        }
    }

    /// Whether `line`, now that it is over, has any words. Words nobody could read are words.
    fn worded(&mut self, line: &str) -> Result<bool, &'static str> {
        loop {
            match self.lines.recv(LOOK) {
                Ok(Some(message)) => {
                    let Ok(said) = message.parse::<HearingLine>() else {
                        continue;
                    };
                    // Read a second time, it may have words yet.
                    if said.line == line && said.r#final && said.again != Some(ReadAgain::Coming) {
                        return Ok(said.words.is_some() || said.words_unknown);
                    }
                }
                Ok(None) if self.gone(HearingLine::TOPIC) => return Err("the hearing is gone"),
                Ok(None) => {}
                Err(_) => return Err("the hearing is gone"),
            }
        }
    }

    /// How the answer to `line` went. The mind tells its decision once its words are over, and the end of those words
    /// was told before.
    fn answered(&mut self, line: &str) -> Over {
        loop {
            let decision = match self.decisions.recv(LOOK) {
                Ok(Some(message)) => message.parse::<MindDecision>().ok(),
                Ok(None) if self.gone(MindDecision::TOPIC) => return dropped("the mind is gone"),
                Ok(None) => None,
                Err(_) => return dropped("the mind is gone"),
            };
            while let Ok(Some(message)) = self.ends.recv(Duration::ZERO) {
                if let Ok(end) = message.parse::<RobotOutcome>()
                    && end.who == Actor::Voice
                    && let Some(cause) = end.cause
                {
                    self.went.insert(cause, (end.outcome, end.why));
                }
            }
            let of_it = |decision: &MindDecision| {
                decision.cause_id == line || decision.also.iter().any(|also| also == line)
            };
            let Some(decision) = decision.filter(of_it) else {
                continue;
            };
            return match self.went.remove(&decision.id) {
                Some((Went::Cut, why)) => ("cut_short", why),
                Some((Went::Dropped | Went::Failed, why)) if !decision.said => {
                    dropped(&why.unwrap_or_else(|| "failed".to_owned()))
                }
                _ if decision.said || !decision.acts.is_empty() => ("finished", None),
                _ => dropped(decision.quiet.as_deref().unwrap_or("not answered")),
            };
        }
    }

    /// Whether nobody publishes `topic` any more.
    fn gone(&self, topic: &str) -> bool {
        self.bus
            .publishers(topic)
            .is_ok_and(|there| there.is_empty())
    }
}

fn dropped(why: &str) -> Over {
    ("dropped", Some(format!("dropped: {why}")))
}

/// Why no line was opened, in the words a computer was always told.
fn unopened(error: &io::Error) -> String {
    match error.to_string().as_str() {
        "nobody_spoke" => "nobody spoke".into(),
        "muted" => "the lamp is muted".into(),
        "newer" => "a newer turn of its computer's".into(),
        _ => "the hearing did not take it".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::{Caller, Request, Server};
    use serde_json::Value;
    use std::sync::{Arc, Mutex, mpsc};

    /// `pai-hear` and this door, as a user every computer has.
    const CONTROL: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-control.service", "root")];
    const HEAR: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-hear.service", "root")];

    fn caller(unit: &str) -> Caller {
        let unit = Some(unit.to_owned());
        Caller {
            pid: 1,
            uid: 0,
            unit,
        }
    }

    struct Folder(std::path::PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A lamp of a test: `pai-hear`'s door, and the topics by which a turn is followed.
    struct Lamp {
        bus: Bus,
        door: Server,
        tells: [pai_bus::Publisher; 3],
        _dir: Folder,
    }

    impl Lamp {
        fn new() -> Self {
            static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = MADE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let dir = Folder(format!("/tmp/trn-{}-{n}", std::process::id()).into());
            std::fs::create_dir_all(&dir.0).unwrap();
            let bus = Bus::new(&dir.0).unwrap();
            let door = Server::bind_private_for_test(
                &bus,
                HearingOpen::SERVICE,
                HearingOpen::TYPE,
                "hear",
                CONTROL,
                caller("pai-control.service"),
            )
            .unwrap();
            let tells = [
                (HearingLine::TOPIC, HearingLine::declaration()),
                (MindDecision::TOPIC, MindDecision::declaration()),
                (RobotOutcome::TOPIC, RobotOutcome::declaration()),
            ]
            .map(|(topic, of)| bus.publisher_declared(topic, &of, "test").unwrap());
            let mut lamp = Self {
                bus,
                door,
                tells,
                _dir: dir,
            };
            lamp.alive();
            lamp
        }

        fn alive(&mut self) {
            for tells in &mut self.tells {
                tells.alive().unwrap();
            }
        }

        /// A turn under way, how it goes, and the lines it was told of.
        fn turn(
            &self,
            within: Duration,
            keep: impl Fn() -> bool + Send + 'static,
        ) -> (std::thread::JoinHandle<Over>, Arc<Mutex<Vec<String>>>) {
            let (bus, lines) = (self.bus.clone(), Arc::<Mutex<Vec<String>>>::default());
            let told = Arc::clone(&lines);
            let (ready, is_ready) = mpsc::channel();
            let turn = std::thread::spawn(move || {
                let opens = Client::new_private_from_naming(
                    &bus,
                    HearingOpen::SERVICE,
                    HearingOpen::TYPE,
                    SOURCE,
                    HEAR,
                    Box::new(|_| Some(caller("pai-hear.service"))),
                );
                let turn = Turn::with(&bus, opens.unwrap()).unwrap();
                ready.send(()).unwrap();
                turn.goes(within, &keep, |line| told.lock().unwrap().push(line.into()))
            });
            is_ready.recv().unwrap();
            (turn, lines)
        }

        fn asked(&mut self) -> Request {
            let asked = self.door.recv(Duration::from_secs(5)).unwrap();
            asked.expect("the next line is asked for")
        }

        fn opens(&mut self, line: &str) -> u64 {
            let asked = self.asked();
            let for_ms = asked.body["for_ms"].as_u64().unwrap();
            self.door.reply(asked, Ok(json!({ "line": line }))).unwrap();
            for_ms
        }

        fn tell(&mut self, which: usize, said: Value) {
            let whole = match which {
                0 => serde_json::from_value::<HearingLine>(said.clone()).map(drop),
                1 => serde_json::from_value::<MindDecision>(said.clone()).map(drop),
                _ => serde_json::from_value::<RobotOutcome>(said.clone()).map(drop),
            };
            whole.expect("as the contract has it");
            let at_us = pai_bus::monotonic_us();
            self.tells[which].publish_json(at_us, &said).unwrap();
        }

        fn line(&mut self, line: &str, words: Option<&str>) {
            let mut said = json!({"line": line, "final": true, "called": {"open": false}, "start_us": 5,
                "opened": "computer"});
            if let Some(words) = words {
                said["words"] = json!(words);
            }
            self.tell(0, said);
        }

        /// The mind answered `line` in the decision `id`, and its words went so.
        fn answers(&mut self, id: &str, line: &str, went: Option<(&str, Option<&str>)>) {
            if let Some((went, why)) = went {
                self.tell(
                    2,
                    json!({"ask": format!("{id}-s1"), "cause": id, "who": "voice", "what": "say",
                    "outcome": went, "why": why, "at_us": 9, "took_ms": 1}),
                );
            }
            let said = went.is_some_and(|(went, _)| went != "dropped");
            let quiet = (!said).then_some("not_heard");
            self.tell(
                1,
                json!({"id": id, "cause": "line", "cause_id": line, "said": said, "quiet": quiet}),
            );
        }
    }

    const LONG: Duration = Duration::from_secs(20);

    /// The line that is opened is followed to the end of its answer, and no other line's end is taken for it.
    #[test]
    fn a_turn_is_over_as_the_answer_to_its_line_is() {
        for (went, over) in [
            (Some(("did", None)), ("finished", None)),
            (
                Some(("cut", Some("user_interrupted"))),
                ("cut_short", Some("user_interrupted")),
            ),
            (
                Some(("dropped", Some("late"))),
                ("dropped", Some("dropped: late")),
            ),
            (None, ("dropped", Some("dropped: not_heard"))),
        ] {
            let mut lamp = Lamp::new();
            let (turn, lines) = lamp.turn(LONG, || true);
            assert!(lamp.opens("h-2") > 19_000);
            lamp.line("h-1", Some("Pass me the salt."));
            lamp.answers("d-1", "h-1", Some(("failed", Some("other"))));
            lamp.line("h-2", Some("What's next?"));
            lamp.answers("d-2", "h-2", went);
            let (how, why) = turn.join().unwrap();
            assert_eq!((how, why.as_deref()), over);
            assert_eq!(*lines.lock().unwrap(), ["h-2"]);
        }
    }

    /// A cough takes no turn: the next line is opened, in the time that is left.
    #[test]
    fn a_line_with_no_words_leaves_the_turn_open() {
        let mut lamp = Lamp::new();
        let (turn, lines) = lamp.turn(LONG, || true);
        let first = lamp.opens("h-1");
        lamp.line("h-1", None);
        assert!(lamp.opens("h-2") <= first);
        lamp.line("h-2", Some("Yes."));
        lamp.answers("d-2", "h-2", Some(("did", None)));
        assert_eq!(turn.join().unwrap(), ("finished", None));
        assert_eq!(*lines.lock().unwrap(), ["h-1", "h-2"]);
    }

    /// Nobody speaks, the lamp is muted, a newer turn, its computer goes: each is told at once.
    #[test]
    fn a_turn_with_no_line_says_why() {
        for (why, told) in [
            ("nobody_spoke", "dropped: nobody spoke"),
            ("muted", "dropped: the lamp is muted"),
            ("newer", "dropped: a newer turn of its computer's"),
        ] {
            let mut lamp = Lamp::new();
            let (turn, lines) = lamp.turn(LONG, || true);
            let asked = lamp.asked();
            lamp.door.reply(asked, Err(why.into())).unwrap();
            assert_eq!(turn.join().unwrap(), ("dropped", Some(told.into())));
            assert!(lines.lock().unwrap().is_empty());
        }
        let mut lamp = Lamp::new();
        let here = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let still = Arc::clone(&here);
        let (turn, _) = lamp.turn(LONG, move || {
            still.load(std::sync::atomic::Ordering::SeqCst)
        });
        let _asked = lamp.asked();
        here.store(false, std::sync::atomic::Ordering::SeqCst);
        let ended = Some("dropped: ended by the computer".to_owned());
        assert_eq!(turn.join().unwrap(), ("dropped", ended));
    }

    /// The mind goes away with the line in hand: the turn doesn't wait for ever.
    #[test]
    fn a_turn_ends_when_nobody_is_left_to_answer_it() {
        let mut lamp = Lamp::new();
        let (turn, _) = lamp.turn(LONG, || true);
        lamp.opens("h-1");
        lamp.line("h-1", Some("Are you there?"));
        let Lamp {
            bus, tells, _dir, ..
        } = lamp;
        drop(tells);
        let gone = Some("dropped: the mind is gone".to_owned());
        assert_eq!(turn.join().unwrap(), ("dropped", gone));
        drop(bus);
    }
}
