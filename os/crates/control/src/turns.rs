//! A paired computer's turn (`turn.start`, docs/control.md, "Turns and listening"): whoever speaks next speaks to the
//! lamp. `pai-hear` opens that line (`hearing/open`), the mind answers it as any line it was called by, and this door
//! follows it by its id to the end of its answer. Nothing here judges anything.
use crate::acts::{LOOK, SOURCE, new_id};
use pai_bus::{Bus, Subscriber, service::Calls};
use pai_msgs::{
    ActNow, ActProgress, ActSort, AnswerOver, HearingLine, HearingOpen, MindDecision, ReadAgain,
    Went,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

/// How long the lamp waits for somebody to speak: the reply window `turn.start` promises.
pub const FOR: Duration = Duration::from_secs(20);

/// How long `pai-hear` has to let go of an ask.
const TAKEN_BACK_WITHIN: Duration = Duration::from_secs(2);

/// Why a turn that waits ends as its computer opens another.
pub const NEWER: &str = "a newer turn of its computer's";

/// How a turn ended: `done`'s `how` and `why`.
pub type Over = (&'static str, Option<String>);

/// The way to `pai-hear`, which opens the next line for a computer.
#[derive(Clone)]
pub struct Door {
    bus: Bus,
    opens: Calls,
    /// How many asks are being taken back. `pai-hear` holds one ask and doesn't know which computer's it is: a new one
    /// waits until these are let go, or it would go in their place.
    taking: Arc<(Mutex<u32>, Condvar)>,
}

/// An ask that is being taken back, from the moment its turn is known to be over.
pub struct TakingBack(Door);

impl TakingBack {
    /// Takes it back: whoever speaks next speaks for themselves again. A line that began just before is told to who asked
    /// for it, all the same.
    pub fn now(self) {
        if let Err(error) = self.0.ask(0, TAKEN_BACK_WITHIN) {
            eprintln!("pai-control: a turn's ask is not taken back: {error}");
        }
    }
}

impl Drop for TakingBack {
    fn drop(&mut self) {
        *self.0.taking.0.lock().expect("asks taken back") -= 1;
        self.0.taking.1.notify_all();
    }
}

impl Door {
    pub fn new(bus: &Bus) -> Self {
        let (name, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
        let opens = Calls::new_private_from(bus, name, of, SOURCE, HearingOpen::SERVER);
        Self::with_calls(bus, opens)
    }

    /// Asked with these calls (a test's, their server named in the kernel's place).
    pub(crate) fn with_calls(bus: &Bus, opens: Calls) -> Self {
        Self {
            bus: bus.clone(),
            opens,
            taking: Arc::default(),
        }
    }

    fn ask(&self, for_ms: u32, limit: Duration) -> io::Result<Value> {
        let asked = json!(HearingOpen { for_ms });
        let answer = self
            .opens
            .call_attached(&new_id(), &asked, None, 0, limit)?;
        Ok(answer.0)
    }

    /// The ask that waits is to be taken back ([`TakingBack::now`]): no other is made before.
    pub fn taking_back(&self) -> TakingBack {
        *self.taking.0.lock().expect("asks taken back") += 1;
        TakingBack(self.clone())
    }

    /// Waits until no ask is being taken back.
    fn is_free(&self) {
        let taking = self.taking.0.lock().expect("asks taken back");
        drop(self.taking.1.wait_while(taking, |taking| *taking > 0));
    }

    /// A turn from here on: made before the ask, so that nothing quick is missed.
    pub fn turn(&self) -> io::Result<Turn> {
        let bus = &self.bus;
        Ok(Turn {
            lines: bus.subscribe_typed(HearingLine::TOPIC, SOURCE, HearingLine::TYPE)?,
            decisions: bus.subscribe_typed(MindDecision::TOPIC, SOURCE, MindDecision::TYPE)?,
            ends: pai_ipc::act_ends::subscribe(bus, SOURCE)?,
            went: HashMap::new(),
            door: self.clone(),
        })
    }
}

/// One turn, and the three topics that tell what became of it.
pub struct Turn {
    door: Door,
    lines: Subscriber,
    decisions: Subscriber,
    ends: Subscriber,
    /// How the words of each decision went, by its id.
    went: HashMap<String, (Went, Option<String>)>,
}

impl Turn {
    /// Opens the next line and waits for the end of its answer: `line` is told the id of the line that was opened. A
    /// sound with no words in it asked nothing: while the turn is `still` wanted the next one is opened, in what is left
    /// of `within`. A line that was `let_go` is over there and then, whatever the mind says of it.
    pub fn goes(
        mut self,
        within: Duration,
        still: &dyn Fn() -> bool,
        let_go: &dyn Fn() -> bool,
        line: impl Fn(Option<&str>),
    ) -> Over {
        self.door.is_free();
        let until = Instant::now() + within;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let for_ms = u32::try_from(left.as_millis()).unwrap_or(u32::MAX);
            if !still() {
                return dropped("withdrawn");
            }
            if for_ms == 0 {
                return dropped("nobody spoke");
            }
            // `pai-hear` tells that nobody spoke as the time is over: it is given a moment to say so.
            let opened = match self.door.ask(for_ms, left + ActNow::EVERY) {
                Ok(answer) => answer["line"].as_str().map(str::to_owned),
                Err(error) => return dropped(&unopened(&error)),
            };
            let Some(opened) = opened else {
                return dropped("the hearing did not take it");
            };
            line(Some(&opened));
            match self.worded(&opened, let_go) {
                Ok(true) => return self.answered(&opened, let_go),
                Ok(false) => line(None),
                Err(why) => return dropped(why),
            }
        }
    }

    /// Whether `line`, now that it is over, has any words. Words nobody could read are words.
    fn worded(&mut self, line: &str, let_go: &dyn Fn() -> bool) -> Result<bool, &'static str> {
        while !let_go() {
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
        Ok(true)
    }

    /// How the answer to `line` went. The mind tells its decision before the first words, and again as the last of them
    /// are over, however many parts it said them in (`over`), or when it came to something else. Why an answer was cut is
    /// the voice's to say: the end of its words has the decision's id for its cause.
    fn answered(&mut self, line: &str, let_go: &dyn Fn() -> bool) -> Over {
        // Its words had begun: with the mind gone after that, some of them were heard, or may have been.
        let mut begun = false;
        let gone = |begun: bool| match begun {
            true => ("cut_short", Some("the mind is gone".to_owned())),
            false => dropped("the mind is gone"),
        };
        while !let_go() {
            let decision = match self.decisions.recv(LOOK) {
                Ok(Some(message)) => message.parse::<MindDecision>().ok(),
                Ok(None) if self.gone(MindDecision::TOPIC) => return gone(begun),
                Ok(None) => None,
                Err(_) => return gone(begun),
            };
            while let Ok(Some(message)) = self.ends.recv(Duration::ZERO) {
                if let Ok(told) = message.parse::<ActProgress>()
                    && told.kind == ActSort::Speech
                    && let Some(end) = told.end()
                    && let Some(cause) = end.cause
                {
                    self.went.insert(cause, (end.outcome, end.why));
                }
            }
            let of_it = |decision: &MindDecision| {
                decision.cause_id == line || decision.also.iter().any(|also| also == line)
            };
            if let Some(decision) = decision.filter(of_it) {
                let went = self.went.remove(&decision.id);
                match (decision.over, went) {
                    (None, went) if decision.said => {
                        begun = true;
                        self.went.extend(went.map(|went| (decision.id, went)));
                    }
                    (Some(AnswerOver::Whole), _) => return ("finished", None),
                    (Some(AnswerOver::Cut), went) => {
                        return ("cut_short", went.and_then(|(_, why)| why));
                    }
                    (None, Some((Went::Dropped | Went::Failed, Some(why)))) => {
                        return dropped(&why);
                    }
                    _ if !decision.acts.is_empty() => return ("finished", None),
                    _ => return dropped(decision.quiet.as_deref().unwrap_or("not answered")),
                }
            }
        }
        ("cut_short", None)
    }

    /// Whether nobody publishes `topic` any more.
    fn gone(&self, topic: &str) -> bool {
        self.door
            .bus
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
        "newer" => NEWER.into(),
        "withdrawn" => "withdrawn".into(),
        _ => "the hearing did not take it".into(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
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

    /// This door's way to a test's `pai-hear`.
    pub(crate) fn door(bus: &Bus) -> Door {
        let namer = || -> pai_bus::Namer { Box::new(|_| Some(caller("pai-hear.service"))) };
        let (name, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
        let opens = Calls::new_private_from_naming(bus, name, of, SOURCE, HEAR, Arc::new(namer));
        Door::with_calls(bus, opens)
    }

    /// A lamp of a test: `pai-hear`'s door, and the topics by which a turn is followed.
    pub(crate) struct Lamp {
        pub(crate) bus: Bus,
        pub(crate) door: Server,
        tells: [pai_bus::Publisher; 3],
        _dir: Option<Folder>,
    }

    impl Lamp {
        fn new() -> Self {
            static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = MADE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let dir = Folder(format!("/tmp/trn-{}-{n}", std::process::id()).into());
            std::fs::create_dir_all(&dir.0).unwrap();
            let bus = Bus::new(&dir.0).unwrap();
            let mut lamp = Self::on(&bus);
            lamp._dir = Some(dir);
            lamp
        }

        /// On a bus somebody else made.
        pub(crate) fn on(bus: &Bus) -> Self {
            let bus = bus.clone();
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
                (ActProgress::TOPIC, ActProgress::declaration()),
            ]
            .map(|(topic, of)| bus.publisher_declared(topic, &of, "test").unwrap());
            let mut lamp = Self {
                bus,
                door,
                tells,
                _dir: None,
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
            still: impl Fn() -> bool + Send + 'static,
        ) -> (std::thread::JoinHandle<Over>, Arc<Mutex<Vec<String>>>) {
            let lines = Arc::<Mutex<Vec<String>>>::default();
            let (told, door) = (Arc::clone(&lines), door(&self.bus));
            let (ready, is_ready) = mpsc::channel();
            let turn = std::thread::spawn(move || {
                let turn = door.turn().unwrap();
                ready.send(()).unwrap();
                let line = |line: Option<&str>| {
                    let line = line.unwrap_or("no words").to_owned();
                    told.lock().unwrap().push(line);
                };
                turn.goes(within, &still, &|| false, line)
            });
            is_ready.recv().unwrap();
            (turn, lines)
        }

        pub(crate) fn asked(&mut self) -> Request {
            let asked = self.door.recv(Duration::from_secs(5)).unwrap();
            asked.expect("the next line is asked for")
        }

        pub(crate) fn opens(&mut self, line: &str) -> u64 {
            let asked = self.asked();
            let for_ms = asked.body["for_ms"].as_u64().unwrap();
            self.door.reply(asked, Ok(json!({ "line": line }))).unwrap();
            for_ms
        }

        fn tell(&mut self, which: usize, mut said: Value) {
            let whole = match which {
                0 => serde_json::from_value::<HearingLine>(said.clone()).map(drop),
                1 => serde_json::from_value::<MindDecision>(said.clone()).map(drop),
                _ => serde_json::from_value::<pai_msgs::RobotOutcome>(said.clone()).map(|end| {
                    said = serde_json::to_value(ActProgress::of(&end).unwrap()).unwrap();
                }),
            };
            whole.expect("as the contract has it");
            let at_us = pai_bus::monotonic_us();
            self.tells[which].publish_json(at_us, &said).unwrap();
        }

        pub(crate) fn line(&mut self, line: &str, words: Option<&str>) {
            let mut said = json!({"line": line, "final": true, "called": {"open": false}, "start_us": 5,
                "opened": "computer"});
            if let Some(words) = words {
                said["words"] = json!(words);
            }
            self.tell(0, said);
        }

        /// The mind leaves `line` unanswered, and says why.
        pub(crate) fn leaves(&mut self, id: &str, line: &str, quiet: &str) {
            self.tell(
                1,
                json!({"id": id, "cause": "line", "cause_id": line, "said": false, "quiet": quiet}),
            );
        }

        /// The mind's word that it answers `line`, told before the first words as the real one tells it.
        pub(crate) fn begins(&mut self, id: &str, line: &str) {
            let begun = json!({"id": id, "cause": "line", "cause_id": line, "said": true});
            self.tell(1, begun);
        }

        /// The answer to `line`, and how its words `went`: none, and it was left unanswered.
        pub(crate) fn answers(&mut self, id: &str, line: &str, went: Option<(&str, Option<&str>)>) {
            let Some((went, why)) = went else {
                return self.leaves(id, line, "not_heard");
            };
            self.begins(id, line);
            self.part(id, went, why);
            match went {
                "did" => self.over(id, line, "whole"),
                "cut" => self.over(id, line, "cut"),
                _ => self.leaves(id, line, "unsaid"),
            }
        }

        /// The end of one part of the answer `id`, as the voice tells it.
        fn part(&mut self, id: &str, went: &str, why: Option<&str>) {
            self.tell(
                2,
                json!({"ask": format!("{id}-s1"), "cause": id, "who": "voice", "what": "say",
                    "outcome": went, "why": why, "at_us": 9, "took_ms": 1, "heard": 4}),
            );
        }

        /// The mind's word that the last of the answer's words are over.
        fn over(&mut self, id: &str, line: &str, how: &str) {
            self.tell(
                1,
                json!({"id": id, "cause": "line", "cause_id": line, "said": true, "over": how}),
            );
        }
    }

    /// The mind tells its decision before the first words: the turn goes on until the last, also when a timer rings in the
    /// middle and the answer is said in two parts. One that came to nothing after all is told so, and that is its end.
    #[test]
    fn a_turn_is_not_over_as_the_answer_begins() {
        for unsaid in [false, true] {
            let mut lamp = Lamp::new();
            let (turn, _) = lamp.turn(LONG, || true);
            lamp.opens("h-1");
            lamp.line("h-1", Some("What's next?"));
            lamp.begins("d-1", "h-1");
            std::thread::sleep(Duration::from_millis(300));
            assert!(!turn.is_finished(), "over with the first words");
            let over = if unsaid {
                lamp.leaves("d-1", "h-1", "cut");
                ("dropped", Some("dropped: cut".to_owned()))
            } else {
                // The talk is ended at a sentence, the timer is told, and the rest follows.
                lamp.part("d-1", "cut", Some("cancelled"));
                std::thread::sleep(Duration::from_millis(300));
                assert!(!turn.is_finished(), "over with its first part");
                lamp.part("d-1", "did", None);
                std::thread::sleep(Duration::from_millis(300));
                assert!(
                    !turn.is_finished(),
                    "only the mind knows that no more follows"
                );
                lamp.over("d-1", "h-1", "whole");
                ("finished", None)
            };
            assert_eq!(turn.join().unwrap(), over);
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
        assert_eq!(*lines.lock().unwrap(), ["h-1", "no words", "h-2"]);
    }

    /// Nobody speaks, the lamp is muted, a newer turn, its computer takes it back: each is told at once.
    #[test]
    fn a_turn_with_no_line_says_why() {
        for (why, told) in [
            ("nobody_spoke", "dropped: nobody spoke"),
            ("muted", "dropped: the lamp is muted"),
            ("newer", "dropped: a newer turn of its computer's"),
            ("withdrawn", "dropped: withdrawn"),
        ] {
            let mut lamp = Lamp::new();
            let (turn, lines) = lamp.turn(LONG, || true);
            let asked = lamp.asked();
            lamp.door.reply(asked, Err(why.into())).unwrap();
            assert_eq!(turn.join().unwrap(), ("dropped", Some(told.into())));
            assert!(lines.lock().unwrap().is_empty());
        }
        let mut lamp = Lamp::new();
        let door = door(&lamp.bus);
        let back = std::thread::spawn(move || door.taking_back().now());
        let asked = lamp.asked();
        assert_eq!(asked.body, json!({"for_ms": 0}));
        lamp.door.reply(asked, Ok(json!({}))).unwrap();
        back.join().unwrap();
        let (turn, _) = lamp.turn(LONG, || false);
        let ended = Some("dropped: withdrawn".to_owned());
        assert_eq!(turn.join().unwrap(), ("dropped", ended), "nobody is asked");
    }

    /// The mind goes away with the line in hand: the turn doesn't wait for ever. Gone in the middle of its answer, that
    /// was cut short: they heard some of it, or may have.
    #[test]
    fn a_turn_ends_when_nobody_is_left_to_answer_it() {
        for (begun, over) in [
            (false, ("dropped", "dropped: the mind is gone")),
            (true, ("cut_short", "the mind is gone")),
        ] {
            let mut lamp = Lamp::new();
            let (turn, _) = lamp.turn(LONG, || true);
            lamp.opens("h-1");
            lamp.line("h-1", Some("Are you there?"));
            if begun {
                lamp.begins("d-1", "h-1");
            }
            let Lamp {
                bus, tells, _dir, ..
            } = lamp;
            drop(tells);
            assert_eq!(turn.join().unwrap(), (over.0, Some(over.1.to_owned())));
            drop(bus);
        }
    }
}
