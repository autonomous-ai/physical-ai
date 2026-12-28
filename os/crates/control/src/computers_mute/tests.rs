use super::*;
use pai_bus::service::{Server, Writer};
use std::time::{Duration, Instant};

const OPEN: VoiceMute = VoiceMute {
    muted: false,
    reason: None,
    muted_by: None,
    control: false,
    hears_name: false,
};

/// A gate that keeps the computers' mute, says it as the real one does, and can be told to refuse.
struct Gate {
    server: Server,
    said: pai_bus::Publisher,
    held: bool,
    refuses: bool,
    asked: Vec<bool>,
}

impl Gate {
    fn on(bus: &Bus) -> Self {
        Self {
            server: Server::bind_private(
                bus,
                GateMuteRequest::SERVICE,
                GateMuteRequest::STEM,
                "gate",
                &[Writer::same_user()],
            )
            .unwrap(),
            said: bus
                .publisher_declared(VoiceMute::GATE_TOPIC, &VoiceMute::declaration(), "gate")
                .unwrap(),
            held: false,
            refuses: false,
            asked: Vec::new(),
        }
    }

    fn say(&mut self) {
        let said = VoiceMute {
            muted: self.held,
            control: self.held,
            ..OPEN
        };
        self.said.publish_json(1, &said).unwrap();
    }

    /// Serves and says its mute until `done`.
    fn until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(request) = self.server.recv(Duration::from_millis(20)).unwrap() {
                let ask: GateMuteRequest = serde_json::from_value(request.body.clone()).unwrap();
                assert_eq!((ask.by, ask.check()), (GateMuteBy::Computer, Ok(())));
                self.asked.push(ask.muted);
                let answer = if self.refuses {
                    Err("the disk is full".to_owned())
                } else {
                    self.held = ask.muted;
                    self.say();
                    Ok(json!({"muted": self.held, "kept": true}))
                };
                self.server.reply(request, answer).unwrap();
            }
            self.say();
            if done(self) {
                return;
            }
            assert!(Instant::now() < end, "{what}: {:?}", self.asked);
        }
    }

    /// `reply`'s work done while the gate serves.
    fn answer(&mut self, reply: Reply) -> Result<serde_json::Value, Error> {
        let work = match reply {
            Reply::Now(said) => return Ok(said),
            Reply::Later(work) | Reply::Given(work, _) => thread::spawn(work),
        };
        self.until("an answer", |_| work.is_finished());
        work.join().unwrap()
    }
}

/// Two computers hold one mute, which goes with the last of them; one gone lets its own go, asked again
/// until the gate takes it; a hand at the lamp is told; and what an earlier run left can be lifted.
#[test]
fn a_computers_mute_is_the_gates_and_goes_with_the_last_that_holds_it() {
    let root = std::path::PathBuf::from(format!("/tmp/cm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut gate = Gate::on(&bus);
    let told: Arc<Mutex<Vec<(String, serde_json::Value)>>> = Arc::default();
    let kept = told.clone();
    let events: Events =
        Arc::new(move |client, event| kept.lock().unwrap().push((client.to_owned(), event)));
    let said = (bus.subscribe_typed(VoiceMute::GATE_TOPIC, "control", VoiceMute::TYPE)).unwrap();
    let mute = ComputersMute::start(&bus, said, events.clone()).unwrap();
    let same = |got: Result<serde_json::Value, Error>, word: &str| {
        assert_eq!(got.unwrap(), json!({"mute": word}))
    };

    same(
        gate.answer(mute.listen("c_1", 1, true).unwrap()),
        "nothing_held",
    );
    let taking = mute.listen("c_1", 2, false).unwrap();
    let busy = mute.listen("c_1", 3, true).err().unwrap();
    assert_eq!(
        (busy.code, busy.why.as_str()),
        (ErrorCode::Busy, MUTE_BEING_TAKEN)
    );
    same(gate.answer(taking), "held");
    same(gate.answer(mute.listen("c_1", 4, false).unwrap()), "held");
    same(gate.answer(mute.listen("c_2", 5, false).unwrap()), "held");
    same(gate.answer(mute.listen("c_1", 6, true).unwrap()), "lifted");
    assert!(gate.held, "the other holds it still");

    // The last one goes, and the gate can't keep the lift at first.
    gate.refuses = true;
    mute.gone("c_2");
    gate.until("a lift refused twice", |gate| {
        gate.asked.iter().filter(|muted| !**muted).count() >= 2
    });
    gate.refuses = false;
    gate.until("the lift", |gate| !gate.held);

    // Gone while the gate takes it: let go as soon as it is taken.
    let taking = mute.listen("c_1", 7, false).unwrap();
    mute.gone("c_1");
    assert_eq!(gate.answer(taking).unwrap_err().code, ErrorCode::Refused);
    gate.until("let go", |gate| !gate.held);

    // A refusal holds nothing.
    gate.refuses = true;
    let refused = gate.answer(mute.listen("c_1", 8, false).unwrap());
    assert!(refused.unwrap_err().why.starts_with(NO_MUTE));
    gate.refuses = false;
    same(
        gate.answer(mute.listen("c_1", 9, true).unwrap()),
        "nothing_held",
    );

    // A hand lifts it: told once, and nothing is held.
    same(gate.answer(mute.listen("c_1", 10, false).unwrap()), "held");
    gate.until("said", |_| mute.state.lock().unwrap().said);
    assert!(told.lock().unwrap().is_empty());
    gate.held = false;
    gate.until("told", |_| !told.lock().unwrap().is_empty());
    let event = json!({"ev": "done", "re": 10, "how": "cut_short", "why": LIFTED});
    assert_eq!(*told.lock().unwrap(), [("c_1".to_owned(), event)]);
    same(
        gate.answer(mute.listen("c_1", 11, true).unwrap()),
        "nothing_held",
    );

    // Held by an earlier run of this program: left as it is until a computer lifts it.
    gate.held = true;
    let before = gate.asked.len();
    gate.until("said", |_| mute.state.lock().unwrap().said);
    assert_eq!(gate.asked.len(), before, "no lift on its own");
    same(gate.answer(mute.listen("c_1", 12, true).unwrap()), "lifted");
    assert!(!gate.held);

    // This program begun again, the gate still there: its first mute reaches the gate.
    let said = (bus.subscribe_typed(VoiceMute::GATE_TOPIC, "control", VoiceMute::TYPE)).unwrap();
    let again = ComputersMute::start(&bus, said, events).unwrap();
    same(gate.answer(again.listen("c_3", 1, false).unwrap()), "held");
    assert!(gate.held);
    let _ = std::fs::remove_dir_all(&root);
}
