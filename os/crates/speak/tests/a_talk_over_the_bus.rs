//! The whole program over a real bus: a goal on `speak/say`, a stand-in service over HTTP, and a
//! stand-in `pai-sound` that plays 20 ms every 20 ms.
use pai_bus::{
    Bus, Message, Subscriber,
    action::{Client, Server},
    monotonic_us,
    service::Caller,
};
use pai_ipc::act_ends::{self, Where};
use pai_msgs::{
    ActNow, ActRequest, CallPause, CallVerdict, Diagnostic, GateHold, GateMaySay, GateStop,
    HearingTurn, LineSource, MaySay, MindDecision, RobotOutcome, SaidLine, SpeakerPlay,
    SpeakerPlayed, StopBy, TurnState, Voice, VoiceNow, VoicePhrase, VoiceSaying, VoiceState,
    WorldState,
};
use pai_speak::{
    keep::Keep,
    serve::{Doors, NAME, SAY, Serve},
    service::{Provider, Setting},
};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// One request, whole.
fn request(stream: &mut TcpStream) -> Vec<u8> {
    let mut got = Vec::new();
    while !(got.ends_with(b"}}") || got.starts_with(b"GET ") && got.ends_with(b"\r\n\r\n")) {
        let mut some = [0; 1_024];
        let n = stream.read(&mut some).unwrap();
        assert!(n > 0, "it went in the middle of its request");
        got.extend(&some[..n]);
    }
    got
}

/// Each request is answered with half a second of sound, all of one value: how many came before, and
/// 50 in Rachel's voice.
fn service() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        let mut asked = 0;
        for mut stream in listener.incoming().flatten() {
            let got = request(&mut stream);
            // Its connection is opened as somebody begins to speak.
            if got.starts_with(b"GET ") {
                let head = "HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
                stream.write_all(head.as_bytes()).unwrap();
                continue;
            }
            asked += 1;
            let rachel = String::from_utf8_lossy(&got).contains("21m00Tcm4TlvDq8ikWAM");
            let value = if rachel { 50 } else { asked };
            let sound = [value, 0].repeat(12_000);
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                sound.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&sound).unwrap();
        }
    });
    at
}

/// It refuses every key.
fn refuses() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut got = [0; 4_096];
            let _ = stream.read(&mut got).unwrap();
            let head = "HTTP/1.1 401 no\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            stream.write_all(head.as_bytes()).unwrap();
        }
    });
    at
}

/// It says in words what is wrong, with status 200, as the relay has done.
fn answers_in_words() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut got = [0; 4_096];
            let _ = stream.read(&mut got).unwrap();
            let words = r#"{"error": {"message": "over the limit"}}"#;
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                words.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(words.as_bytes());
        }
    });
    at
}

/// It answers with 100 ms of sound of the value 7, until it is told to answer with another status than
/// 200, or with none at all (0).
fn service_of(status: Arc<AtomicU16>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        let mut unanswered = Vec::new();
        for mut stream in listener.incoming().flatten() {
            let mut got = [0; 4_096];
            let _ = stream.read(&mut got).unwrap();
            let status = status.load(Ordering::Relaxed);
            if status == 0 {
                unanswered.push(stream);
                continue;
            }
            let sound = [7, 0].repeat(if status == 200 { 2_400 } else { 0 });
            let head = format!(
                "HTTP/1.1 {status} x\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                sound.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&sound);
        }
    });
    at
}

/// What the speaker gave out: each value once, in its order.
type Heard = Arc<Mutex<Vec<i16>>>;

/// `deaf`: while it is true, what the speaker tells is lost on the way.
fn speaker(
    bus: &Bus,
    over: Arc<AtomicBool>,
    deaf: Arc<AtomicBool>,
) -> (Heard, Arc<AtomicU64>, thread::JoinHandle<()>) {
    let mut play = bus
        .subscribe_typed(SpeakerPlay::TOPIC, "sound", SpeakerPlay::TYPE)
        .unwrap();
    let declared = SpeakerPlayed::declaration();
    let mut played = bus
        .publisher_declared(SpeakerPlayed::TOPIC, &declared, "sound")
        .unwrap();
    let heard = Heard::default();
    let out = heard.clone();
    let stood_still = Arc::new(AtomicU64::new(0));
    let stood = stood_still.clone();
    // pai-sound's own player, with a card that takes 20 ms at a time.
    let on = thread::spawn(move || {
        let (mut player, mut block) = (pai_sound::player::Player::default(), [0; 480]);
        let mut next = Instant::now();
        let mut looked = Instant::now();
        while !over.load(Ordering::Relaxed) {
            looks(&mut looked, &stood);
            while let Some(message) = play.recv(Duration::ZERO).unwrap() {
                let (header, sound) = SpeakerPlay::split(&message.payload).unwrap();
                let samples = sound.chunks_exact(2);
                let samples = samples.map(|two| i16::from_le_bytes([two[0], two[1]]));
                player.take(header, samples.collect());
            }
            player.fill(&mut block);
            {
                let mut heard = out.lock().unwrap();
                heard.extend(block.iter().filter(|sample| **sample != 0));
                heard.dedup();
            }
            let now = monotonic_us();
            player.given(block.len(), now);
            for told in player.sounded(0, now) {
                told.check().unwrap();
                if !deaf.load(Ordering::Relaxed) {
                    played.publish_json(now, &told).unwrap();
                }
            }
            next += Duration::from_millis(20);
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    });
    (heard, stood_still, on)
}

/// Another look of a loop, and how long it was since the one before.
fn looks(looked: &mut Instant, stood: &AtomicU64) {
    let since = std::mem::replace(looked, Instant::now()).elapsed();
    stood.fetch_max(since.as_millis() as u64, Ordering::Relaxed);
}

struct Lamp {
    /// Who asks it, as the kernel names them.
    unit: &'static str,
    bus: Bus,
    heard: Heard,
    /// The longest that the program or its speaker stood still, in ms. The speaker looks every 20.
    stood_still: Arc<AtomicU64>,
    client: Client,
    outcomes: pai_ipc::act_ends::Ends,
    lines: Subscriber,
    states: Subscriber,
    phrases: Subscriber,
    sayings: Subscriber,
    over: Arc<AtomicBool>,
    deaf: Arc<AtomicBool>,
    /// What the program says of itself.
    is: Arc<Mutex<Diagnostic>>,
    services: Vec<String>,
    /// Where it keeps the sound of its own lines, if it does.
    folder: Option<std::path::PathBuf>,
    killed: Arc<AtomicBool>,
    /// The program itself, and the speaker.
    speak: Option<thread::JoinHandle<()>>,
    sound: Option<thread::JoinHandle<()>>,
    _place: Place,
    _dir: tempfile::TempDir,
}

impl Lamp {
    fn new() -> Self {
        Self::speaking_at(vec![service()])
    }

    /// Its voices' services, the first to speak first.
    fn speaking_at(services: Vec<String>) -> Self {
        Self::keeping(services, None)
    }

    /// As [`Lamp::speaking_at`], with the sound of its own lines kept in a folder.
    fn keeping(services: Vec<String>, folder: Option<std::path::PathBuf>) -> Self {
        Self::asked_by("pai-act.service", services, folder)
    }

    /// As [`Lamp::keeping`], asked by `unit`.
    fn asked_by(
        unit: &'static str,
        services: Vec<String>,
        folder: Option<std::path::PathBuf>,
    ) -> Self {
        let place = Place::free();
        // A socket's path is short, and a Mac's own folder for such files is not.
        let short = Some(std::env::temp_dir()).filter(|at| at.as_os_str().len() < 32);
        let dir = tempfile::tempdir_in(short.unwrap_or("/tmp".into())).unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let over = Arc::<AtomicBool>::default();
        let deaf = Arc::<AtomicBool>::default();
        let (heard, stood_still, sound) = speaker(&bus, over.clone(), deaf.clone());
        let is = Arc::new(Mutex::new(Diagnostic::ok(NAME)));
        let mut lamp = Self {
            client: Client::asking_private(&bus, SAY, "pai_msgs/Say", "act").unwrap(),
            outcomes: pai_ipc::act_ends::ends(&bus, "test").unwrap(),
            lines: bus.subscribe(SaidLine::TOPIC, "test").unwrap(),
            states: bus.subscribe(VoiceState::TOPIC, "test").unwrap(),
            phrases: bus.subscribe(VoicePhrase::TOPIC, "test").unwrap(),
            sayings: bus.subscribe(VoiceSaying::TOPIC, "test").unwrap(),
            bus,
            heard,
            over,
            deaf,
            is,
            unit,
            services,
            folder,
            stood_still,
            killed: Arc::default(),
            speak: None,
            sound: Some(sound),
            _place: place,
            _dir: dir,
        };
        lamp.starts();
        lamp
    }

    fn starts(&mut self) {
        let (root, services) = (self.bus.root().to_owned(), self.services.clone());
        let (killed, told) = (Arc::<AtomicBool>::default(), self.is.clone());
        self.killed = killed.clone();
        let (unit, folder) = (self.unit, self.folder.clone());
        let stood = self.stood_still.clone();
        let (ready, is_ready) = std::sync::mpsc::channel();
        self.speak = Some(thread::spawn(move || {
            let mut serve = serve(&root, unit, services);
            if let Some(folder) = folder {
                serve = serve.keeping(Keep::at(folder), own_lines);
            }
            ready.send(()).unwrap();
            let mut looked = Instant::now();
            while !killed.load(Ordering::Relaxed) {
                looks(&mut looked, &stood);
                serve.step().unwrap();
                *told.lock().unwrap() = serve.is();
            }
        }));
        is_ready.recv().unwrap();
    }

    /// It is gone in the middle of whatever it does, and says no word of it.
    fn dies(&mut self) {
        self.killed.store(true, Ordering::Relaxed);
        let _ = self.speak.take().map(thread::JoinHandle::join);
    }

    fn goal(&mut self, id: &str, body: Value) -> Result<String, String> {
        let within = Duration::from_secs(3);
        self.client.goal(id, &body, within).unwrap()
    }

    /// What `voice/line` tells next, if anything.
    fn line(&mut self) -> Option<SaidLine> {
        let message = self.lines.recv(Duration::ZERO).unwrap()?;
        Some(message.parse().unwrap())
    }

    /// Whether what it said since the last look was a remark, by `voice/state` while it spoke.
    fn remarks(&mut self) -> Vec<bool> {
        let mut said = Vec::new();
        while let Some(message) = self.states.recv(Duration::ZERO).unwrap() {
            let state: VoiceState = message.parse().unwrap();
            if state.state == Voice::Speaking {
                said.push(state.remark);
            }
        }
        said.dedup();
        said
    }

    fn outcome(&mut self) -> RobotOutcome {
        let message = self.outcomes.recv(Duration::from_secs(20)).unwrap();
        message.expect("an outcome").parse().unwrap()
    }

    fn soon(&self, is: impl Fn(&[i16]) -> bool) {
        let began = Instant::now();
        while !is(&self.heard.lock().unwrap()) {
            assert!(began.elapsed() < Duration::from_secs(20), "never heard");
            thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Lamp {
    fn drop(&mut self) {
        self.dies();
        self.over.store(true, Ordering::Relaxed);
        let _ = self.sound.take().map(thread::JoinHandle::join);
        if thread::panicking() {
            let ms = self.stood_still.load(Ordering::Relaxed);
            eprintln!("the program or its speaker had stood still for {ms} ms");
        }
    }
}

/// How many tests may still have a lamp now. Each lamp is some threads that look every few milliseconds, and what it says of its sound
/// goes by the clock: sixteen at once held each other up for a second and more, and tests went red that had nothing wrong (30 Dec).
static AT_ONCE: (Mutex<usize>, Condvar) = (Mutex::new(4), Condvar::new());

thread_local! {
    /// The lamps of this test. Its second waits for nobody: it would wait for one that waits for it.
    static HELD: Cell<usize> = const { Cell::new(0) };
}

/// A lamp's place among them, given back as it goes: also where the lamp couldn't be made, or the rest would wait for ever.
struct Place;

impl Place {
    /// A lamp more for this test, once there is room for it.
    fn free() -> Self {
        if HELD.get() == 0 {
            let (room, left) = &AT_ONCE;
            let room = left.wait_while(room.lock().unwrap(), |room| *room == 0);
            *room.unwrap() -= 1;
        }
        HELD.set(HELD.get() + 1);
        Self
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        HELD.set(HELD.get() - 1);
        if HELD.get() == 0 {
            *AT_ONCE.0.lock().unwrap() += 1;
            AT_ONCE.1.notify_one();
        }
    }
}

fn serve(root: &Path, unit: &'static str, services: Vec<String>) -> Serve {
    let bus = Bus::new(root).unwrap();
    let act = Caller {
        pid: std::process::id(),
        uid: 0,
        unit: Some(unit.to_owned()),
    };
    let allowed = [pai_bus::Writer::new(unit, "root")];
    let goals =
        Server::bind_private_for_test(&bus, SAY, "pai_msgs/Say", NAME, &allowed, act).unwrap();
    let doors = Doors::for_a_test(&bus, goals).unwrap();
    let of = |base_url: &String| Setting {
        provider: Provider::ElevenLabs,
        base_url: base_url.clone(),
        key: "k".to_owned(),
        voice: "Piper".to_owned(),
        model: "m".to_owned(),
        speed: 1.0,
    };
    let voices: Vec<Setting> = services.iter().map(of).collect();
    Serve::on(&bus, doors, move || voices.clone())
        .unwrap()
        .playing(vec![root.to_owned()])
        .with_notices(vec![root.join("notices")])
}

/// Waits until the sound of each part of them is in `folder`.
fn all_kept(folder: &Path) {
    let lines = own_lines();
    let parts = lines.iter().flat_map(|line| pai_speak::keep::parts(line));
    let parts = parts.collect::<std::collections::HashSet<_>>().len();
    let began = Instant::now();
    loop {
        let files = std::fs::read_dir(folder).unwrap().flatten();
        let sounds = files.filter(|file| file.path().extension().is_some_and(|of| of == "s16"));
        if sounds.count() == parts {
            return;
        }
        assert!(began.elapsed() < Duration::from_secs(60), "never kept");
        thread::sleep(Duration::from_millis(20));
    }
}

/// A kept line sounds before a service that says nothing is given up (4 s): it was never waited for.
const BEFORE_A_SERVICE: Duration = Duration::from_secs(4);

/// The lamp's own lines, for one in English.
fn own_lines() -> Vec<String> {
    let lines = pai_msgs::trouble::all("en").map(str::to_owned);
    let lines = lines.chain(pai_msgs::word_for_word::all("en").map(str::to_owned));
    lines.chain([pai_care::line_here("en")]).collect()
}

fn talk(n: u32, text: &str, more: Value) -> Value {
    let mut body = json!({"talk": "t-1", "n": n, "text": text});
    if n == 1 {
        body["start_before_us"] = json!(monotonic_us() + 9_000_000);
        body["cause"] = json!("l-1");
    }
    for (field, value) in more.as_object().unwrap() {
        body[field] = value.clone();
    }
    body
}

/// A talk's words come in pieces, are heard once each and in order, and end with one outcome; a
/// phrase of it is told under the line it answers, in whichever piece its mark came, and the phrases' end.
#[test]
fn a_talk_is_heard_and_ends_once() {
    let mut lamp = Lamp::new();
    let mut handed = lamp.bus.subscribe(SpeakerPlay::TOPIC, "test").unwrap();
    let line = json!({"answers_line": "l-2"});
    lamp.goal("c-1", talk(1, "Hello. I", line)).unwrap();
    // Asked twice: it is one talk.
    let mark = json!({"ended": "whole", "marks": [{"id": "m-1", "at": 9}]});
    lamp.goal("c-2", talk(2, " am here.", mark)).unwrap();
    assert_eq!(
        lamp.goal("c-3", talk(3, "x", json!({}))),
        Err("cut".to_owned())
    );
    let other = json!({"skill": "x", "text": "No.", "exact": true,
        "start_before_us": monotonic_us() + 9_000_000});
    assert_eq!(lamp.goal("c-4", other), Err("busy".to_owned()));
    // A no is that ask's end; one to a later piece of a talk ends nothing.
    let no = lamp.outcome();
    assert_eq!(
        (no.ask.as_str(), no.outcome),
        ("c-4", pai_msgs::Went::Dropped)
    );
    assert_eq!(no.why.as_deref(), Some("busy"));
    let end = lamp.outcome();
    assert_eq!((end.ask.as_str(), end.heard), ("c-1", Some(14)));
    assert_eq!(end.outcome, pai_msgs::Went::Did);
    assert_eq!(end.cause.as_deref(), Some("l-1"));
    // Twice as loud as the service made it.
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
    let mut phrases = Vec::new();
    while let Some(message) = lamp.phrases.recv(Duration::from_millis(200)).unwrap() {
        let phrase: VoicePhrase = message.parse().unwrap();
        assert_eq!(phrase.of, "l-2");
        phrases.push(phrase.mark);
    }
    assert_eq!(phrases, [Some("m-1".to_owned()), None]);
    // What it says and where, each piece whole by its end.
    let mut words = String::new();
    while let Some(message) = lamp.sayings.recv(Duration::ZERO).unwrap() {
        let saying: VoiceSaying = message.parse().unwrap();
        saying.check().unwrap();
        assert_eq!(saying.of, "c-1");
        if saying.to.is_some() {
            assert_eq!(saying.at as usize, words.chars().count());
            words.push_str(&saying.words);
        }
    }
    assert_eq!(words, "Hello. I am here.");
    // Its words, as they ended, and that it spoke.
    let line = lamp.line().unwrap();
    assert_eq!((line.text.as_str(), line.cut), ("Hello. I am here.", false));
    assert_eq!(
        (line.source, line.ask.as_deref()),
        (LineSource::Reply, Some("c-1"))
    );
    assert!(lamp.line().is_none());
    let mut states = Vec::new();
    while let Some(message) = lamp.states.recv(Duration::ZERO).unwrap() {
        states.push(message.parse::<VoiceState>().unwrap().state);
    }
    states.dedup();
    assert_eq!(states.last(), Some(&Voice::Resting));
    // Each piece of its sound was handed over once.
    let mut from = Vec::new();
    while let Some(message) = handed.recv(Duration::ZERO).unwrap() {
        let (header, _) = SpeakerPlay::split(&message.payload).unwrap();
        from.extend(header.of.map(|_| header.from));
    }
    let pieces = from.len();
    from.dedup();
    assert!(
        pieces > 20 && from.len() == pieces,
        "{} of {pieces}",
        from.len()
    );
    assert!(lamp.outcomes.recv(Duration::ZERO).unwrap().is_none());
}

/// On the phone a timer rings and says nothing: heard whole, it is done with no word heard, and nothing was said. A hand
/// ends it as it ends words.
#[test]
fn a_timer_rings_alone() {
    for stopped in [false, true] {
        let mut lamp = Lamp::asked_by("pai-mind.service", vec![service()], None);
        let body = json!({"cause": "due-1", "answers": false, "rings": true, "ring": "timer", "expires_in_ms": 5_000,
            "claim": {"source": "pai-mind", "priority": "person", "until_us": monotonic_us() + 9_000_000,
                "clock_id": pai_bus::kernel_boot_id().unwrap_or("host")}});
        let goal = lamp.goal("c-1", body).unwrap();
        lamp.soon(|heard| heard.len() > 2_400);
        if stopped {
            let taken = lamp
                .client
                .cancel("c-1-back", &goal, Duration::from_secs(3));
            taken.unwrap();
        }
        let end = lamp.outcome();
        let how = if stopped {
            pai_msgs::Went::Cut
        } else {
            pai_msgs::Went::Did
        };
        assert_eq!(
            (end.outcome, end.heard, end.ask.as_str()),
            (how, Some(0), "c-1")
        );
        let heard = lamp.heard.lock().unwrap().len();
        // The speaker here keeps neither silence nor a sample like the one before.
        let mut ring = pai_speak::own_sound::ring(pai_msgs::Ring::Timer).samples;
        ring.retain(|sample| *sample != 0);
        ring.dedup();
        assert_eq!(heard == ring.len(), !stopped, "{heard} of {}", ring.len());
        assert!(lamp.line().is_none());
    }
}

/// For a moment nothing that the speaker tells comes through, as when the lamp has too much to do: all that
/// was in hand has sounded by then. The talk goes on where it stood, each part once, and is heard whole.
#[test]
fn a_talk_goes_on_when_what_the_speaker_told_was_lost() {
    let mut lamp = Lamp::new();
    let whole = json!({"ended": "whole"});
    let words = "One. Two. Six. Ten. One. Two.";
    lamp.goal("c-1", talk(1, words, whole)).unwrap();
    lamp.soon(|heard| heard.len() >= 2);
    lamp.deaf.store(true, Ordering::Relaxed);
    thread::sleep(Duration::from_millis(400));
    lamp.deaf.store(false, Ordering::Relaxed);
    let end = lamp.outcome();
    assert_eq!((end.outcome, end.heard), (pai_msgs::Went::Did, Some(24)));
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4, 6, 8, 10, 12]);
}

/// `pai-act` is there from now on, until what this gives is dropped: `act/now` once a second.
fn act_runs(lamp: &Lamp) -> Runs {
    let over = Arc::<AtomicBool>::default();
    let (bus, seen) = (lamp.bus.clone(), over.clone());
    let mut says = bus
        .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
        .unwrap();
    let mut say = move || says.publish_json(monotonic_us(), &json!({})).unwrap();
    say();
    let runs = thread::spawn(move || {
        while !seen.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(200));
            say();
        }
    });
    // It was seen before it goes.
    thread::sleep(Duration::from_millis(400));
    Runs(over, Some(runs))
}

struct Runs(Arc<AtomicBool>, Option<thread::JoinHandle<()>>);

impl Drop for Runs {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
        let _ = self.1.take().map(thread::JoinHandle::join);
    }
}

/// The rest of a talk comes by `pai-act`. Once that is gone nobody can bring it: what has come is said
/// to its end, also its last sentence that nothing came after, and then the talk is over, with how much
/// of it was heard. Half a sentence isn't said.
#[test]
fn with_act_gone_a_talk_ends_once_what_came_of_it_was_said() {
    for (came, heard) in [
        // Said before it is known that no more comes.
        ("Hello. I am here.", 14),
        ("Hello. I am here. And then the", 14),
        // Still being said as it goes: half a second each.
        (
            "One. Two. Six. Ten. One. Two. Six. Ten. One. Two. Six. Ten.",
            48,
        ),
    ] {
        let mut lamp = Lamp::new();
        let runs = act_runs(&lamp);
        lamp.goal("c-1", talk(1, came, json!({}))).unwrap();
        drop(runs);
        let end = lamp.outcome();
        assert_eq!(end.outcome, pai_msgs::Went::Cut, "{came}");
        assert_eq!(end.why.as_deref(), Some("act_gone"), "{came}");
        assert_eq!((end.by, end.heard), (None, Some(heard)), "{came}");
        // It comes back, and the rest is no longer taken.
        assert_eq!(
            lamp.goal("c-2", talk(2, " Yes.", json!({}))),
            Err("cut".to_owned())
        );
        thread::sleep(Duration::from_millis(200));
        let mut states = Vec::new();
        while let Some(message) = lamp.states.recv(Duration::ZERO).unwrap() {
            states.push(message.parse::<VoiceState>().unwrap().state);
        }
        assert_eq!(states.last(), Some(&Voice::Resting), "{came}");
    }
}

/// A talk whose last words have come needs nobody any more, and one whose `pai-act` runs waits for the rest.
#[test]
fn a_talk_that_is_whole_or_still_written_is_not_ended_by_act() {
    let mut lamp = Lamp::new();
    let runs = act_runs(&lamp);
    let whole = json!({"ended": "whole"});
    let words = "One. Two. Six. Ten. One. Two. Six. Ten. One. Two. Six. Ten.";
    lamp.goal("c-1", talk(1, words, whole)).unwrap();
    drop(runs);
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);

    let mut lamp = Lamp::new();
    let _runs = act_runs(&lamp);
    lamp.goal("c-1", talk(1, "Hello.", json!({}))).unwrap();
    let none = lamp.outcomes.recv(Duration::from_secs(5)).unwrap();
    assert!(none.is_none(), "it waits");
    let last = json!({"ended": "whole"});
    lamp.goal("c-2", talk(2, " I am here.", last)).unwrap();
    let end = lamp.outcome();
    assert_eq!((end.outcome, end.heard), (pai_msgs::Went::Did, Some(14)));
}

/// A person's stop ends what is still being said, and it is theirs.
#[test]
fn with_act_gone_a_person_still_stops_what_is_being_said() {
    let mut lamp = Lamp::new();
    let mut stops = lamp
        .bus
        .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
        .unwrap();
    let runs = act_runs(&lamp);
    let words = "One. Two. Six. Ten. ".repeat(6);
    lamp.goal("c-1", talk(1, &words, json!({}))).unwrap();
    drop(runs);
    // Longer than what `pai-act` said last is good for.
    thread::sleep(ActNow::LASTS + Duration::from_millis(600));
    let now = monotonic_us();
    let stop = json!({"id": "said-1", "at_us": now, "asked_by": "h-1", "from": "gate",
        "action": {"kind": "stop", "what": "said"}, "said_us": now});
    stops.publish_json(now, &stop).unwrap();
    let end = lamp.outcome();
    assert_eq!(end.outcome, pai_msgs::Went::Cut);
    assert_eq!(end.by.as_deref(), Some("person"), "{:?}", end.why);
    assert_ne!(end.why.as_deref(), Some("act_gone"));
}

/// "Hm?" is heard whole at once, beside no word, and is no speech: a hand that comes meanwhile would
/// stop the lamp.
#[test]
fn a_sound_of_its_own_is_heard_and_is_no_speech() {
    let mut lamp = Lamp::new();
    let asked = Instant::now();
    lamp.goal("c-1", json!({"sound": "hm", "expires_in_ms": 500}))
        .unwrap();
    lamp.soon(|heard| !heard.is_empty());
    let after = asked.elapsed();
    assert!(after < Duration::from_millis(150), "{after:?}");
    let end = lamp.outcome();
    assert_eq!(
        (end.outcome, end.ask.as_str()),
        (pai_msgs::Went::Did, "c-1")
    );
    while let Some(message) = lamp.states.recv(Duration::ZERO).unwrap() {
        let state = message.parse::<VoiceState>().unwrap().state;
        assert_eq!(state, Voice::Resting);
    }
    assert!(lamp.line().is_none());
}

/// Each request gets a distinct sound from the test service. A silent part
/// keeps its place in the line without becoming another request.
#[test]
fn a_wordless_part_between_sentences_never_goes_to_the_service() {
    let mut lamp = Lamp::new();
    let text = "Time to stretch. ... 再见。 …";
    lamp.goal("c-1", talk(1, text, json!({"ended": "whole"})))
        .unwrap();
    let end = lamp.outcome();
    assert_eq!(end.outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
    let line = lamp.line().unwrap();
    assert_eq!((line.text.as_str(), line.cut), (text, false));
}

/// No character was heard before the first sound, even if a silent
/// opening part finished before the voice refused the next one.
#[test]
fn nothing_was_heard_when_the_first_words_were_refused() {
    let mut lamp = Lamp::speaking_at(vec![refuses()]);
    lamp.goal(
        "c-1",
        talk(1, "... Time to stretch.", json!({"ended": "whole"})),
    )
    .unwrap();
    let end = lamp.outcome();
    assert_eq!(end.outcome, pai_msgs::Went::Failed);
    assert_eq!(end.heard, Some(0));
    assert!(lamp.line().is_none());
}

#[test]
fn punctuation_alone_finishes_without_a_spoken_line() {
    let mut lamp = Lamp::new();
    lamp.goal("c-1", talk(1, "…", json!({"ended": "whole"})))
        .unwrap();
    let end = lamp.outcome();
    assert_eq!(end.outcome, pai_msgs::Went::Did);
    assert_eq!(end.heard, Some(0));
    assert!(lamp.line().is_none());
}

/// A voice whose key is refused: the next one says it all, and the program tells which couldn't.
#[test]
fn a_refused_voice_is_told_and_the_next_one_speaks() {
    let mut lamp = Lamp::speaking_at(vec![refuses(), service()]);
    let whole = json!({"ended": "whole"});
    lamp.goal("c-1", talk(1, "Hello there you two. Bye.", whole))
        .unwrap();
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
    let is = lamp.is.lock().unwrap().clone();
    let facts: Vec<(&str, &str)> = is
        .values
        .iter()
        .map(|fact| (fact.key.as_str(), fact.value.as_str()))
        .collect();
    assert_eq!(facts, [("voice", "elevenlabs"), ("refused", "401")]);
}

/// An error that comes with status 200 is neither heard nor kept as the lamp's voice: the next voice speaks, and what
/// is kept for a time with no voice is that one's.
#[test]
fn an_error_in_words_is_no_voice() {
    let kept = tempfile::tempdir().unwrap();
    let services = vec![
        answers_in_words(),
        service_of(Arc::new(AtomicU16::new(200))),
    ];
    let mut lamp = Lamp::keeping(services, Some(kept.path().to_owned()));
    let whole = json!({"ended": "whole"});
    lamp.goal("c-1", talk(1, "Hello there you two.", whole))
        .unwrap();
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [14]);
    all_kept(kept.path());
    for file in std::fs::read_dir(kept.path()).unwrap().flatten() {
        let sound = std::fs::read(file.path()).unwrap();
        assert!(!sound.starts_with(b"{"), "{:?}", file.file_name());
    }
}

/// A line in another voice is heard in that one, also where a person's own voice speaks first; no
/// other voice says it in its stead.
#[test]
fn a_named_voice_says_its_line_alone() {
    let mut lamp = Lamp::speaking_at(vec![service(), service()]);
    let line = |voice: &str| {
        json!({"skill": "app", "text": "Hello.", "exact": true, "voice": voice,
            "expires_in_ms": 9_000})
    };
    let nobodys = lamp.goal("c-1", line("Nobody"));
    assert_eq!(nobodys, Err("no_such_voice".to_owned()));
    let no = lamp.outcome();
    assert_eq!((no.ask, no.why), ("c-1".to_owned(), nobodys.err()));
    lamp.goal("c-2", line("Rachel")).unwrap();
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [100]);
}

/// As somebody begins to speak the voice's connection is opened, once for the line, and the answer's first sentence is
/// asked on it.
#[test]
fn the_connection_is_open_before_there_are_words() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let (tell, asked) = std::sync::mpsc::channel();
    // It takes this one connection alone.
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        for sound in [Vec::new(), [7, 0].repeat(12_000)] {
            let got = String::from_utf8_lossy(&request(&mut stream)).into_owned();
            tell.send(got.lines().next().unwrap_or_default().to_owned())
                .unwrap();
            let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", sound.len());
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&sound).unwrap();
        }
    });
    let mut lamp = Lamp::speaking_at(vec![at]);
    let declared = HearingTurn::declaration();
    let mut hears = (lamp
        .bus
        .publisher_declared(HearingTurn::TOPIC, &declared, "hear"))
    .unwrap();
    let mut says = |state, words| {
        let turn = HearingTurn {
            line: "l-9".to_owned(),
            state,
            since_us: 1,
            request: None,
            words,
            began_after: false,
            faint: false,
        };
        hears.publish_json(monotonic_us(), &turn).unwrap();
    };
    says(TurnState::Speaking, None);
    says(TurnState::Pausing, None);
    let within = Duration::from_secs(20);
    assert_eq!(
        asked.recv_timeout(within).unwrap(),
        "GET /elevenlabs/models HTTP/1.1"
    );
    // Until its answer was read and the connection is free again.
    thread::sleep(Duration::from_millis(300));
    says(TurnState::Ended, Some(false));
    let line = json!({"skill": "x", "text": "Hello.", "exact": true, "expires_in_ms": 9_000});
    lamp.goal("c-1", line).unwrap();
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    assert!(asked.recv_timeout(within).unwrap().starts_with("POST "));
}

/// Muted before a line is heard, it stays silent; muted while one sounds, it ends there, and its asker is told why. A
/// gate that is gone has lifted no mute, and has muted nobody. In a fault what sounds goes on.
#[test]
fn a_mute_ends_what_the_lamp_says_and_stands_until_a_gate_lifts_it() {
    let mut lamp = Lamp::new();
    let declared = GateMaySay::declaration();
    let mut gate = (lamp
        .bus
        .publisher_declared(GateMaySay::TOPIC, &declared, "gate"))
    .unwrap();
    let mut says = |may: MaySay, asked: bool| {
        let now = monotonic_us();
        let ends_before_us = asked.then_some(now);
        let says = GateMaySay {
            may,
            ends_before_us,
        };
        gate.publish_json(now, &says).unwrap();
    };
    let line =
        |text: &str| json!({"skill": "app", "text": text, "exact": true, "expires_in_ms": 9_000});
    let long = "One two three. Four five six.";
    let sounds = |lamp: &mut Lamp, id: &str| {
        let before = lamp.heard.lock().unwrap().len();
        lamp.goal(id, line(long)).unwrap();
        lamp.soon(|heard| heard.len() > before);
    };
    let shut = |end: &RobotOutcome| (end.outcome, end.why.clone());
    let (dropped, cut) = (
        (pai_msgs::Went::Dropped, Some("shut".to_owned())),
        (pai_msgs::Went::Cut, Some("shut".to_owned())),
    );
    says(MaySay::Nothing, true);
    lamp.goal("c-1", line("Hello.")).unwrap();
    assert_eq!(shut(&lamp.outcome()), dropped);
    assert!(lamp.heard.lock().unwrap().is_empty());
    says(MaySay::All, false);
    sounds(&mut lamp, "c-2");
    says(MaySay::Nothing, true);
    assert_eq!(shut(&lamp.outcome()), cut);
    // The gate begins anew, and until it says otherwise the mute stands, however long that takes.
    thread::sleep(pai_msgs::GateSenses::LASTS + Duration::from_millis(200));
    lamp.goal("c-3", line("Hello.")).unwrap();
    assert_eq!(shut(&lamp.outcome()), dropped);
    says(MaySay::All, false);
    sounds(&mut lamp, "c-4");
    says(MaySay::Set, false);
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    lamp.goal("c-5", line("Hello.")).unwrap();
    assert_eq!(shut(&lamp.outcome()), dropped);
}

/// Muted, no recording and no sound of its own begins either, not for one look: their sound is there as they are
/// asked, and what words sound like comes only later.
#[test]
fn what_has_its_sound_at_once_is_silent_under_a_mute() {
    let mut lamp = Lamp::new();
    let folder = lamp._dir.path().to_owned();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 24_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut file = hound::WavWriter::create(folder.join("ring.wav"), spec).unwrap();
    for _ in 0..3_000 {
        file.write_sample(7_i16).unwrap();
    }
    file.finalize().unwrap();
    let mut gate = (lamp.bus)
        .publisher_declared(GateMaySay::TOPIC, &GateMaySay::declaration(), "gate")
        .unwrap();
    let now = monotonic_us();
    let muted = GateMaySay {
        may: MaySay::Nothing,
        ends_before_us: Some(now),
    };
    gate.publish_json(now, &muted).unwrap();
    // The service has read the mute.
    thread::sleep(Duration::from_millis(200));
    for n in 0..10 {
        let body = if n % 2 == 0 {
            json!({"file": folder.join("ring.wav"), "expires_in_ms": 5_000})
        } else {
            json!({"sound": "hm", "expires_in_ms": 5_000})
        };
        lamp.goal(&format!("c-{n}"), body).unwrap();
        let end = lamp.outcome();
        assert_eq!(end.outcome, pai_msgs::Went::Dropped, "{n}");
        assert_eq!(end.why.as_deref(), Some("shut"), "{n}");
    }
    assert!(lamp.heard.lock().unwrap().is_empty());
}

/// A recording sounds as it is in its file; one that isn't there fails.
#[test]
fn a_recording_is_played_as_it_is() {
    let mut lamp = Lamp::new();
    let folder = lamp._dir.path().to_owned();
    let ring = |file: &str| json!({"file": folder.join(file), "expires_in_ms": 5_000});
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 24_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut file = hound::WavWriter::create(folder.join("ring.wav"), spec).unwrap();
    for _ in 0..3_000 {
        file.write_sample(7_i16).unwrap();
    }
    file.finalize().unwrap();
    lamp.goal("c-1", ring("ring.wav")).unwrap();
    let end = lamp.outcome();
    assert_eq!(end.outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [7]);
    lamp.goal("c-2", ring("none.wav")).unwrap();
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Failed);
}

/// A clip somebody asked for is as loud as its file, a song say. One that a skill or a computer plays by itself is no louder than the
/// lamp's own sounds, but for a warning's or what they set to sound at its time, and the lamp's own recorded words are as loud as it speaks, though nobody asked for them.
#[test]
fn a_clip_is_as_loud_as_its_file_only_for_a_person_who_asked() {
    let mut lamp = Lamp::new();
    let folder = lamp._dir.path().to_owned();
    std::fs::create_dir(folder.join("notices")).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 24_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    for name in ["song.wav", "notices/wifi.wav"] {
        let mut file = hound::WavWriter::create(folder.join(name), spec).unwrap();
        for _ in 0..3_000 {
            file.write_sample(7_000_i16).unwrap();
        }
        file.finalize().unwrap();
    }
    let its_own = (f64::from(i16::MAX) * 10_f64.powf(pai_msgs::OwnSound::DBFS / 20.0)) as i16;
    for (id, name, priority, more, loud) in [
        ("c-1", "song.wav", "person", "", 7_000),
        ("c-2", "song.wav", "skill", "", its_own),
        ("c-3", "notices/wifi.wav", "skill", "", 7_000),
        ("c-4", "song.wav", "skill", "warns", 7_000),
        ("c-5", "song.wav", "skill", "rings", 7_000),
    ] {
        lamp.heard.lock().unwrap().clear();
        let claim = json!({"source": "pai-act", "priority": priority, "until_us": monotonic_us() + 9_000_000,
            "clock_id": pai_bus::kernel_boot_id().unwrap_or("here")});
        let body = json!({"file": folder.join(name), "expires_in_ms": 5_000, "cause": "l-1", "claim": claim, "warns": more == "warns", "rings": more == "rings"});
        lamp.goal(id, body).unwrap();
        assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did, "{id}");
        assert_eq!(*lamp.heard.lock().unwrap(), [loud], "{id}");
    }
}

/// Taken back while it sounds, it is quiet at once.
#[test]
fn a_talk_taken_back_is_quiet_at_once() {
    let mut lamp = Lamp::new();
    let goal = lamp
        .goal("c-1", talk(1, "One two three four. Five six. ", json!({})))
        .unwrap();
    lamp.soon(|heard| heard.contains(&2));
    let asked = Instant::now();
    let within = Duration::from_secs(3);
    lamp.client.cancel("c-9", &goal, within).unwrap();
    let end = lamp.outcome();
    println!("quiet after {} ms", asked.elapsed().as_millis());
    assert_eq!(end.outcome, pai_msgs::Went::Cut);
    assert_eq!(end.why.as_deref(), Some("cancelled"));
    // It was in its first part, and nothing of it comes after.
    assert!(end.heard < Some(15), "{end:?}");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(*lamp.heard.lock().unwrap(), [2]);
}

/// What its asker heard is said before it takes the words back for it, and is read before: a settled "wait" or a mute that comes
/// in the same moment as the taking back ends the words as that person's.
#[test]
fn words_taken_back_in_the_moment_of_a_wait_or_a_mute_end_by_the_person() {
    let mut lamp = Lamp::new();
    let mut mind = (lamp.bus)
        .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "mind")
        .unwrap();
    for n in 0..8 {
        let line = format!("l-{n}");
        let end = taken_back(&mut lamp, n, |now| {
            let wait = json!({"line": line, "called": {"open": false}, "waited_ms": 0, "at_us": now,
                "kind": "pause", "settled": true, "ended_us": now});
            mind.publish_json(now, &wait).unwrap();
        });
        let end = end.map(|end| (end.why, end.by));
        let theirs = (
            Some("user_interrupted".to_owned()),
            Some("person".to_owned()),
        );
        assert!(
            end.as_ref().is_none_or(|end| *end == theirs),
            "{n}: {end:?}"
        );
    }
    // A mute stands, so each has a lamp of its own.
    for n in 0..4 {
        let mut lamp = Lamp::new();
        let mut gate = (lamp.bus)
            .publisher_declared(GateMaySay::TOPIC, &GateMaySay::declaration(), "gate")
            .unwrap();
        let end = taken_back(&mut lamp, n, |now| {
            let muted = GateMaySay {
                may: MaySay::Nothing,
                ends_before_us: Some(now),
            };
            gate.publish_json(now, &muted).unwrap();
        });
        let end = end.map(|end| (end.why, end.by));
        let theirs = (Some("shut".to_owned()), Some("person".to_owned()));
        assert!(
            end.as_ref().is_none_or(|end| *end == theirs),
            "{n}: {end:?}"
        );
    }
}

/// The end of a talk whose asker takes it back right after `said`, at another place of the service's round for each `n`. None
/// where a busy machine let the service look only once what was said held no more: the gate says it twice a second.
fn taken_back(lamp: &mut Lamp, n: u64, mut said: impl FnMut(u64)) -> Option<RobotOutcome> {
    let id = format!("c-{n}");
    let words = talk(1, "One two three four. ", json!({"talk": format!("t-{n}")}));
    let goal = lamp.goal(&id, words).unwrap();
    thread::sleep(Duration::from_millis(20 + n));
    let from = Instant::now();
    said(monotonic_us());
    // Its goal is unknown where the words have ended by then: there is nothing left to take back.
    if let Err(error) = (lamp.client).cancel(&format!("{id}-back"), &goal, Duration::from_secs(3)) {
        assert_eq!(error.to_string(), pai_bus::action::UNKNOWN_GOAL);
    }
    let end = lamp.outcome();
    assert_eq!(end.ask, id);
    println!(
        "{id}: ended {:?} by {:?} after {:?}",
        end.why,
        end.by,
        from.elapsed()
    );
    (from.elapsed() < Duration::from_secs(1)).then_some(end)
}

/// A person's stop, which the gate passes on, ends it, and says that a person did.
#[test]
fn a_stop_ends_it() {
    let mut lamp = Lamp::new();
    lamp.goal("c-1", talk(1, "One two three four. Five six. ", json!({})))
        .unwrap();
    lamp.soon(|heard| heard.contains(&2));
    let speaks = |message: Message| message.parse::<VoiceState>().unwrap().state;
    let within = Duration::from_secs(2);
    let mut states = std::iter::from_fn(|| lamp.states.recv(within).unwrap().map(speaks));
    assert!(states.any(|state| state == Voice::Speaking));
    let declared = ActRequest::declaration();
    let mut gate = lamp
        .bus
        .publisher_declared(ActRequest::TOPIC, &declared, "gate")
        .unwrap();
    let now = monotonic_us();
    let stop = GateStop {
        id: "s-1".to_owned(),
        by: StopBy::Said,
        at_us: now,
        said_us: None,
    };
    gate.publish_json(now, &stop.asks()).unwrap();
    let end = lamp.outcome();
    assert_eq!(end.outcome, pai_msgs::Went::Cut);
    let (why, by) = (end.why.as_deref(), end.by.as_deref());
    assert_eq!((why, by), (Some("stopped"), Some("person")));
    let line = lamp.line().unwrap();
    assert!(line.cut && line.text.starts_with("One two three four."));
    assert_eq!(
        lamp.states.recv(within).unwrap().map(speaks),
        Some(Voice::Resting)
    );
}

/// Somebody talks over it: it is silent until the mind says that it wasn't for the lamp, and then goes
/// on. A turn that nobody renews, and a gate that is gone, don't silence it for good.
#[test]
fn it_is_silent_only_while_somebody_can_say_why() {
    let turn = |state, words| HearingTurn {
        line: "l-2".to_owned(),
        state,
        since_us: 1,
        request: None,
        words,
        began_after: false,
        faint: false,
    };
    let verdict: CallVerdict = serde_json::from_value(json!({"line": "l-2",
        "called": {"open": false}, "waited_ms": 0, "at_us": 1, "settled": true}))
    .unwrap();
    let short = Duration::from_millis(900);
    for judged in [true, false] {
        let mut lamp = Lamp::new();
        let bus = lamp.bus.clone();
        let mut turns = bus
            .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")
            .unwrap();
        let mut verdicts = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "mind")
            .unwrap();
        let mut mind = bus
            .publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind")
            .unwrap();
        mind.alive().unwrap();
        // Until the voice has seen the mind.
        thread::sleep(Duration::from_millis(1_100));
        let whole = json!({"ended": "whole"});
        lamp.goal("c-1", talk(1, "One two three. Four five.", whole))
            .unwrap();
        lamp.soon(|heard| heard.contains(&2));
        turns
            .publish_json(monotonic_us(), &turn(TurnState::Speaking, None))
            .unwrap();
        if judged {
            for words in [None, Some(true)] {
                let ended = turn(TurnState::Ended, words);
                turns.publish_json(monotonic_us(), &ended).unwrap();
            }
            assert!(lamp.outcomes.recv(short).unwrap().is_none());
            assert_eq!(*lamp.heard.lock().unwrap(), [2]);
            verdicts.publish_json(monotonic_us(), &verdict).unwrap();
        }
        assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
        assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
    }

    let mut lamp = Lamp::new();
    let mut gate = lamp
        .bus
        .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), "gate")
        .unwrap();
    let hold = GateHold {
        scopes: vec!["own".to_owned()],
        why: Some("quiet_hours".to_owned()),
        word_us: None,
        told_to_wait: None,
    };
    gate.publish_json(monotonic_us(), &hold).unwrap();
    let own = || {
        json!({"skill": "x", "text": "Hm.", "exact": true,
        "start_before_us": monotonic_us() + 9_000_000})
    };
    thread::sleep(Duration::from_millis(200));
    assert_eq!(lamp.goal("c-1", own()), Err("held".to_owned()));
    thread::sleep(GateHold::LASTS);
    lamp.goal("c-2", own()).unwrap();
}

/// Whatever becomes of the voice's service, the lamp's own lines are heard, also after a start with no
/// service: refused, at its limit, with no answer, or gone. Any other words are told as not said, so that
/// who asked can say one of these. Once the service is back, those are said again too.
#[test]
fn the_lamps_own_lines_are_heard_with_no_voice_to_make_them() {
    use pai_msgs::Went;
    let kept = tempfile::tempdir().unwrap();
    let status = Arc::new(AtomicU16::new(200));
    let at = service_of(status.clone());
    let folder = Some(kept.path().to_owned());
    let first = Lamp::keeping(vec![at.clone()], folder.clone());
    // Nobody asked for anything: they are made as the lamp starts.
    all_kept(kept.path());
    drop(first);
    let whole = || json!({"ended": "whole"});
    let own = |nth: usize| own_lines()[nth].clone();
    let mut lamp = Lamp::keeping(vec![at], folder);
    for (nth, down) in [401, 429, 503, 0].into_iter().enumerate() {
        status.store(down, Ordering::Relaxed);
        let ask = format!("c-{down}");
        let mut asked = talk(1, &own(nth), whole());
        asked["talk"] = json!(ask);
        let began = Instant::now();
        lamp.goal(&ask, asked).unwrap();
        lamp.soon(|heard| heard == [14]);
        assert!(began.elapsed() < BEFORE_A_SERVICE, "{down}: at once");
        let end = lamp.outcome();
        assert_eq!((end.ask, end.outcome), (ask, Went::Did), "{down}");
        lamp.heard.lock().unwrap().clear();
    }
    status.store(401, Ordering::Relaxed);
    let mut asked = talk(1, "It is noon.", whole());
    asked["talk"] = json!("t-2");
    lamp.goal("c-other", asked.clone()).unwrap();
    let end = lamp.outcome();
    assert_eq!((end.outcome, end.heard), (Went::Failed, Some(0)));
    status.store(200, Ordering::Relaxed);
    asked["talk"] = json!("t-3");
    lamp.goal("c-back", asked).unwrap();
    assert_eq!(lamp.outcome().outcome, Went::Did);
}

/// With no internet a timer is told by its beginning, whose sound is kept; the person's own word for it can't be made.
#[test]
fn a_timer_is_told_with_no_voice_to_make_its_words() {
    let kept = tempfile::tempdir().unwrap();
    let status = Arc::new(AtomicU16::new(200));
    let mut lamp = Lamp::keeping(vec![service_of(status.clone())], Some(kept.path().into()));
    all_kept(kept.path());
    status.store(503, Ordering::Relaxed);
    let line = json!({"skill": "mind", "text": "Your timer is done. pasta", "exact": true,
        "expires_in_ms": 9_000});
    lamp.goal("c-timer", line).unwrap();
    lamp.soon(|heard| !heard.is_empty());
    let end = lamp.outcome();
    // Heard to there and no further, and so it is told: the mind knows that the rest wasn't said.
    assert_eq!((end.outcome, end.heard), (pai_msgs::Went::Failed, Some(16)));
}

/// A voice that died tells no end of what it had. The next one says that it is there before anything
/// is asked of it, so whoever waits for that end knows (`pai-act`).
#[test]
fn one_that_starts_again_says_so_before_its_first_ask() {
    let mut lamp = Lamp::new();
    let mut now = lamp.bus.subscribe(VoiceNow::TOPIC, "test").unwrap();
    let mut boot = || {
        let said = now.recv(Duration::from_secs(3)).unwrap();
        said.expect("it says that it is there").header.boot
    };
    let first = boot();
    assert_eq!(boot(), first, "the same voice");
    lamp.dies();
    while now.recv(Duration::ZERO).unwrap().is_some() {}
    lamp.starts();
    let said = now.recv(Duration::ZERO).unwrap();
    assert_ne!(said.expect("before its first step").header.boot, first);
}

/// A piece of a talk says that no record may have its words, a sign-in's code: the line that tells the talk says so too, whichever piece it was. Whoever takes it
/// needs nobody else's word for it.
#[test]
fn a_line_says_itself_that_no_record_may_have_it() {
    use pai_msgs::memory_record::Withheld;
    for (first, second) in [(true, false), (false, true), (false, false)] {
        let mut lamp = Lamp::new();
        let mark = |more: Value, marked: bool| {
            let mut more = more;
            if marked {
                more["withheld"] = json!("sign_in");
            }
            more
        };
        let line = mark(json!({"answers_line": "l-2"}), first);
        lamp.goal("c-1", talk(1, "The code is", line)).unwrap();
        let rest = mark(json!({"ended": "whole"}), second);
        lamp.goal("c-2", talk(2, " four one.", rest)).unwrap();
        assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
        let withheld = lamp.line().expect("the talk is told").withheld;
        let wanted = (first || second).then_some(Withheld::SignIn);
        assert_eq!(withheld, wanted, "{first} {second}");
    }
}

/// `pai-world` is gone as the lamp speaks, and nothing on the bus is kept for it: what the lamp said is told to the next one, with the time it was
/// so, and once. What the world had time to read is told to nobody again.
#[test]
fn a_world_begun_anew_is_told_what_the_lamp_said_while_it_was_gone() {
    use pai_msgs::{Missed, WorldState};
    let mut lamp = Lamp::new();
    let bus = lamp.bus.clone();
    let mut missed = bus.subscribe(Missed::TOPIC, "test").unwrap();
    let begins = || {
        bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "lamp_world")
            .unwrap()
    };
    let says = |world: &mut pai_bus::Publisher| {
        let state = json!({"happened": {"forgot_us": 5, "entries": []}});
        world.publish_json(monotonic_us(), &state).unwrap();
        thread::sleep(Duration::from_millis(60));
    };
    let told = |lamp: &mut Lamp, id: &str| {
        let line = json!({"skill": "x", "text": "Hello.", "exact": true, "expires_in_ms": 9_000});
        lamp.goal(id, line).unwrap();
        assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    };
    let mut again = || -> Vec<(String, u64, Value)> {
        let mut again = Vec::new();
        while let Some(message) = missed.recv(Duration::from_millis(150)).unwrap() {
            let one: Missed = message.parse().unwrap();
            assert!(one.check().is_ok());
            again.push((one.topic, one.at_us, one.body));
        }
        again
    };
    let mut world = begins();
    says(&mut world);
    told(&mut lamp, "c-1");
    // It reads that, and says so twice.
    (0..2).for_each(|_| says(&mut world));
    drop(world);
    let gone = monotonic_us();
    told(&mut lamp, "c-2");
    let back = monotonic_us();
    let mut world = begins();
    says(&mut world);
    let of: Vec<_> = again();
    let topics: Vec<_> = of.iter().map(|one| one.0.as_str()).collect();
    assert_eq!(topics, [SaidLine::TOPIC]);
    assert!(of.iter().all(|one| (gone..back).contains(&one.1)), "{of:?}");
    assert_eq!(of[0].2["ask"], json!("c-2"));
    (0..3).for_each(|_| says(&mut world));
    assert!(again().is_empty(), "once");
}

/// An answer given up before its first word has no phrase, so no end of one is told either: that would
/// end what the next answer to that line has marked.
#[test]
fn an_answer_nobody_heard_tells_no_end_of_its_phrases() {
    let mut lamp = Lamp::new();
    let unsaid = json!({"answers_line": "l-1", "marks": [{"id": "m-1", "at": 0}],
        "start_before_us": monotonic_us() + 300_000});
    lamp.goal("c-1", talk(1, "He", unsaid)).unwrap();
    let end = lamp.outcome();
    assert_eq!(end.outcome, pai_msgs::Went::Dropped);
    let told = lamp.phrases.recv(Duration::from_millis(200)).unwrap();
    assert!(told.is_none());
}

/// While an answer isn't over it says whose line that answers, again and again: without it the mind
/// takes an answer longer than its turn for lost, and takes it back in the middle.
#[test]
fn it_says_which_line_it_answers_until_the_answer_is_over() {
    let mut lamp = Lamp::new();
    let mut now = lamp.bus.subscribe(VoiceNow::TOPIC, "test").unwrap();
    let line = json!({"answers_line": "l-1"});
    lamp.goal("c-1", talk(1, "Hello. I", line)).unwrap();
    let from = Instant::now();
    let mut said = Vec::new();
    while from.elapsed() < Duration::from_millis(2_500) {
        if let Some(message) = now.recv(Duration::from_millis(50)).unwrap() {
            said.push(message.parse::<VoiceNow>().unwrap());
        }
    }
    let answers = said
        .iter()
        .filter(|now| now.answers.as_deref() == Some("l-1"));
    assert!(answers.count() >= 2, "{said:?}");
    lamp.goal("c-2", talk(2, " am here.", json!({"ended": "whole"})))
        .unwrap();
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    let mut last = None;
    while let Some(message) = now.recv(Duration::from_millis(300)).unwrap() {
        last = Some(message.parse::<VoiceNow>().unwrap().answers);
        if last == Some(None) {
            break;
        }
    }
    assert_eq!(last, Some(None));
    // An answer is no remark, and words that answer nobody are one (`voice/state`, contract 0.286).
    assert_eq!(lamp.remarks(), [false]);
    lamp.goal("c-3", talk(1, "Nice light.", json!({"ended": "whole"})))
        .unwrap();
    assert_eq!(lamp.outcome().outcome, pai_msgs::Went::Did);
    assert_eq!(lamp.remarks(), [true]);
}

/// A line is said to the lamp, the mind thinks, and its answer is heard: whoever listens is told of it
/// at once, and again and again. A mind that ends takes the thought with it.
#[test]
fn it_says_that_it_thinks_until_its_answer_is_heard() {
    let verdict: CallVerdict = serde_json::from_value(json!({"line": "l-1",
        "called": {"open": true, "why": "name"}, "waited_ms": 0, "at_us": 1, "settled": true}))
    .unwrap();
    for answered in [true, false] {
        let mut lamp = Lamp::new();
        let bus = lamp.bus.clone();
        let mut states = bus.subscribe(VoiceState::TOPIC, "test").unwrap();
        let mut verdicts = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "mind")
            .unwrap();
        let mut mind = bus
            .publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind")
            .unwrap();
        mind.alive().unwrap();
        thread::sleep(Duration::from_millis(1_100));
        let mut until = |is: Voice, most: Duration| -> usize {
            let from = Instant::now();
            let mut thought = 0;
            while from.elapsed() < most {
                let Some(message) = states.recv(Duration::from_millis(20)).unwrap() else {
                    continue;
                };
                let now = message.parse::<VoiceState>().unwrap().state;
                if now == is {
                    return thought;
                }
                thought += usize::from(now == Voice::Thinking);
            }
            panic!("never {is:?}");
        };
        verdicts.publish_json(monotonic_us(), &verdict).unwrap();
        until(Voice::Thinking, Duration::from_millis(200));
        thread::sleep(Duration::from_millis(1_500));
        if answered {
            let whole = json!({"ended": "whole", "answers_line": "l-1"});
            lamp.goal("c-1", talk(1, "Hello.", whole)).unwrap();
            assert!(until(Voice::Speaking, Duration::from_secs(3)) > 0);
        } else {
            drop(mind);
        }
        until(Voice::Resting, Duration::from_secs(5));
    }
}

/// It dies in the middle of a sentence, and speaks again once it has started: the rest that never
/// came holds up nothing.
#[test]
fn after_it_died_in_the_middle_it_is_heard_again() {
    let mut lamp = Lamp::new();
    let at = |lamp: &Lamp, id| act_ends::find(&lamp.bus, act_ends::VOICE, id);
    assert_eq!(at(&lamp, "c-1"), Where::Nobody);
    lamp.goal("c-1", talk(1, "Hello. I", json!({}))).unwrap();
    // It is written down before the yes, so whoever got none knows who has it.
    assert_eq!(at(&lamp, "c-1"), Where::Held);
    lamp.soon(|heard| heard.contains(&2));
    lamp.dies();
    assert_eq!(at(&lamp, "c-1"), Where::Held);
    lamp.starts();
    let left = lamp.outcome();
    assert_eq!(
        (left.ask.as_str(), left.outcome, left.why.as_deref()),
        ("c-1", pai_msgs::Went::Failed, Some(act_ends::NOT_KNOWN))
    );
    lamp.heard.lock().unwrap().clear();
    let again = json!({"talk": "t-2", "ended": "whole"});
    lamp.goal("c-2", talk(1, "Hi.", again)).unwrap();
    let end = lamp.outcome();
    assert_eq!(
        (end.ask.as_str(), end.outcome),
        ("c-2", pai_msgs::Went::Did)
    );
    assert!(!lamp.heard.lock().unwrap().is_empty());
    assert!(matches!(at(&lamp, "c-2"), Where::Ended(_)));
}

/// Each no to an ask is its end, told once: at the door, and where it was written down already. A no to a
/// later piece of a talk ends nothing. When all is over the list is empty.
#[test]
fn an_ask_it_says_no_to_ends_there() {
    let mut lamp = Lamp::new();
    let whole = json!({"ended": "whole"});
    let first = talk(1, "Hello. I am here and I say a long line.", json!({}));
    lamp.goal("c-1", first).unwrap();
    let no_line = json!({"text": "Hi.", "expires_in_ms": 900});
    let busy = json!({"text": "Hi.", "exact": true, "skill": "s",
        "start_before_us": monotonic_us() + 9_000_000});
    for (id, body) in [("c-2", no_line), ("c-3", busy)] {
        let why = lamp.goal(id, body).unwrap_err();
        let end = lamp.outcome();
        assert_eq!((end.ask.as_str(), end.why.as_deref()), (id, Some(&*why)));
        assert_eq!(end.outcome, pai_msgs::Went::Dropped);
    }
    let later = json!({"talk": "t-9", "n": 2, "text": "Nobody's."});
    assert!(lamp.goal("c-4", later).is_err());
    lamp.goal("c-5", talk(2, "", whole)).unwrap();
    assert_eq!(lamp.outcome().ask, "c-1");
    // An end is struck off once it is told.
    let began = Instant::now();
    loop {
        let list = act_ends::held(&lamp.bus, NAME).unwrap().unwrap();
        if list.asks.is_empty() && list.telling.is_empty() {
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(9), "{list:?}");
        thread::sleep(Duration::from_millis(5));
    }
}

/// The mind's word that a call was for nobody here is really lost on the bus. With its next word the lamp goes on. Nothing is
/// kept of a verdict here: on a lamp the voice takes them from the mind alone and never from the file, which names nobody.
#[test]
fn a_verdict_lost_on_the_bus_holds_only_up_to_the_next() {
    fn sockets(at: &Path, found: &mut Vec<std::path::PathBuf>) {
        for one in std::fs::read_dir(at).into_iter().flatten().flatten() {
            if one.path().is_dir() {
                sockets(&one.path(), found);
            } else if one.path().to_string_lossy().contains("verdict")
                && one.path().extension().is_some_and(|kind| kind == "sock")
            {
                found.push(one.path());
            }
        }
    }
    let turn = |line: &str, state, words| HearingTurn {
        line: line.to_owned(),
        state,
        since_us: 1,
        request: None,
        words,
        began_after: false,
        faint: false,
    };
    let verdict = |line: &str, open: bool, settled: bool| -> CallVerdict {
        serde_json::from_value(json!({"line": line,
            "called": {"open": open, "why": open.then_some("name")}, "waited_ms": 0, "at_us": 1, "settled": settled}))
        .unwrap()
    };
    let mut lamp = Lamp::new();
    let bus = lamp.bus.clone();
    let mut turns =
        (bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")).unwrap();
    let mut verdicts = (bus.publisher_declared(
        CallVerdict::TOPIC,
        &pai_bus::Declaration::new(
            CallVerdict::TYPE,
            CallVerdict::VERSION,
            pai_bus::Kind::Event,
        ),
        "mind",
    ))
    .unwrap();
    let mut mind =
        (bus.publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind"))
            .unwrap();
    mind.alive().unwrap();
    // Until the voice has seen the mind.
    thread::sleep(Duration::from_millis(1_200));
    lamp.goal(
        "c-1",
        talk(1, "One two three. Four five.", json!({"ended": "whole"})),
    )
    .unwrap();
    lamp.soon(|heard| heard.contains(&2));
    // The hearing says its last line again and again, and the mind that it is there.
    let mut last = turn("l-2", TurnState::Speaking, None);
    let mut lives = |now: Option<HearingTurn>, for_ms: u64| {
        last = now.unwrap_or(last.clone());
        for _ in 0..=for_ms / 100 {
            turns.publish_json(monotonic_us(), &last).unwrap();
            mind.alive().unwrap();
            thread::sleep(Duration::from_millis(100));
        }
    };
    lives(Some(turn("l-2", TurnState::Speaking, None)), 0);
    verdicts
        .publish_json(monotonic_us(), &verdict("l-2", true, false))
        .unwrap();
    lives(Some(turn("l-2", TurnState::Ended, Some(true))), 0);
    lives(None, 200);
    let mut found = Vec::new();
    sockets(bus.root(), &mut found);
    let away = |at: &Path| at.with_extension("away");
    for at in &found {
        std::fs::rename(at, away(at)).unwrap();
    }
    lives(None, 1_200);
    let to = (verdicts.publish_json(monotonic_us(), &verdict("l-2", false, true))).unwrap();
    assert_eq!(to.delivered, 0, "it was to be lost");
    for at in &found {
        std::fs::rename(away(at), at).unwrap();
    }
    lives(None, 1_200);
    lives(Some(turn("l-3", TurnState::Speaking, None)), 0);
    lives(Some(turn("l-3", TurnState::Ended, Some(true))), 0);
    lives(None, 700);
    let waits = lamp.outcomes.recv(Duration::ZERO).unwrap().is_none();
    assert!(waits, "it doesn't talk over a call nobody has judged");
    let to = (verdicts.publish_json(monotonic_us(), &verdict("l-3", false, true))).unwrap();
    assert_eq!(to.delivered, 1);
    let (mut end, began) = (None, Instant::now());
    while end.is_none() && began.elapsed() < Duration::from_secs(20) {
        lives(None, 100);
        end = end.or(lamp.outcomes.recv(Duration::ZERO).unwrap());
    }
    assert_eq!(
        end.expect("it goes on")
            .parse::<RobotOutcome>()
            .unwrap()
            .outcome,
        pai_msgs::Went::Did
    );
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
}

/// The mind begins again so quickly that nobody misses it, between a call and its last word on it. The new one doesn't know
/// that call. With its first word on another line the lamp goes on (the laptop team on #13006, 27 Dec).
#[test]
fn a_call_that_another_mind_knows_nothing_of_holds_only_up_to_its_first_word() {
    let verdict = |line: &str, open: bool, settled: bool| -> CallVerdict {
        serde_json::from_value(json!({"line": line,
            "called": {"open": open, "why": open.then_some("name")}, "waited_ms": 0, "at_us": 1, "settled": settled}))
        .unwrap()
    };
    let mut lamp = Lamp::new();
    let bus = lamp.bus.clone();
    let mind = || {
        let verdicts =
            bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "mind");
        let mut decisions = bus
            .publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind")
            .unwrap();
        decisions.alive().unwrap();
        (verdicts.unwrap(), decisions)
    };
    let mut turns =
        (bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")).unwrap();
    let mut first = mind();
    // Until the voice has seen the mind.
    thread::sleep(Duration::from_millis(1_200));
    lamp.goal(
        "c-1",
        talk(1, "One two three. Four five.", json!({"ended": "whole"})),
    )
    .unwrap();
    lamp.soon(|heard| heard.contains(&2));
    let mut says = |line: &str, state, words| {
        let turn = HearingTurn {
            line: line.to_owned(),
            state,
            since_us: 1,
            request: None,
            words,
            began_after: false,
            faint: false,
        };
        turns.publish_json(monotonic_us(), &turn).unwrap();
        thread::sleep(Duration::from_millis(60));
    };
    says("l-2", TurnState::Speaking, None);
    (first.0)
        .publish_json(monotonic_us(), &verdict("l-2", true, false))
        .unwrap();
    says("l-2", TurnState::Ended, Some(true));
    drop(first);
    let mut other = mind();
    says("l-3", TurnState::Speaking, None);
    says("l-3", TurnState::Ended, Some(true));
    let waits = lamp.outcomes.recv(Duration::from_millis(300)).unwrap();
    assert!(
        waits.is_none(),
        "it doesn't talk over a call nobody has judged"
    );
    (other.0)
        .publish_json(monotonic_us(), &verdict("l-3", false, true))
        .unwrap();
    // Both stay there, and so nobody lets go of the call because the mind or the hearing is missed.
    let (mut end, began) = (None, Instant::now());
    while end.is_none() && began.elapsed() < Duration::from_secs(8) {
        other.1.alive().unwrap();
        says("l-3", TurnState::Ended, Some(true));
        end = lamp.outcomes.recv(Duration::from_millis(40)).unwrap();
    }
    let end: RobotOutcome = end.expect("it goes on").parse().unwrap();
    assert_eq!(end.outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
}

/// The same with a line that called nobody, and nobody says a word after it: the answer goes on by itself, as the mind that is there
/// now never heard that line (29 Dec, #13122). It stood still until somebody spoke again.
#[test]
fn an_answer_goes_on_though_the_mind_began_again_and_nobody_speaks_any_more() {
    // Ended in good order, or killed: then the bus lists it for some seconds more.
    for killed in [false, true] {
        goes_on_with_another_mind(killed);
    }
}

fn goes_on_with_another_mind(killed: bool) {
    let mut lamp = Lamp::new();
    let bus = lamp.bus.clone();
    let mind = || {
        let mut decisions = bus
            .publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind")
            .unwrap();
        decisions.alive().unwrap();
        decisions
    };
    let mut turns =
        (bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")).unwrap();
    let first = mind();
    // Until the voice has seen the mind.
    thread::sleep(Duration::from_millis(1_200));
    lamp.goal(
        "c-1",
        talk(1, "One two three. Four five.", json!({"ended": "whole"})),
    )
    .unwrap();
    lamp.soon(|heard| heard.contains(&2));
    for (state, words) in [
        (TurnState::Speaking, None),
        (TurnState::Ended, None),
        (TurnState::Ended, Some(true)),
    ] {
        let turn = HearingTurn {
            line: "l-2".to_owned(),
            state,
            since_us: 1,
            request: None,
            words,
            began_after: false,
            faint: false,
        };
        turns.publish_json(monotonic_us(), &turn).unwrap();
        thread::sleep(Duration::from_millis(60));
    }
    let first = killed.then_some(first);
    let mut other = mind();
    let (mut end, began) = (None, Instant::now());
    while end.is_none() && began.elapsed() < Duration::from_secs(8) {
        // Both stay there: neither is missed.
        other.alive().unwrap();
        turns.alive().unwrap();
        end = lamp.outcomes.recv(Duration::from_millis(40)).unwrap();
    }
    let end: RobotOutcome = end
        .unwrap_or_else(|| panic!("it goes on, killed: {killed}"))
        .parse()
        .unwrap();
    assert_eq!(end.outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
    drop(first);
}

/// The mind stays, its word on a line is lost on the way, and nobody speaks any more: the world has heard it and tells it. Of a line
/// the world knows nothing of yet, or of which it doesn't say for whom it was, the answer goes on waiting.
#[test]
fn an_answer_goes_on_by_what_the_world_says_of_a_line_whose_verdict_was_lost() {
    let mut lamp = Lamp::new();
    let bus = lamp.bus.clone();
    let mut mind =
        (bus.publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind"))
            .unwrap();
    mind.alive().unwrap();
    let mut turns =
        (bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")).unwrap();
    let mut world =
        (bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")).unwrap();
    thread::sleep(Duration::from_millis(1_200));
    lamp.goal(
        "c-1",
        talk(1, "One two three. Four five.", json!({"ended": "whole"})),
    )
    .unwrap();
    lamp.soon(|heard| heard.contains(&2));
    for (state, words) in [(TurnState::Speaking, None), (TurnState::Ended, Some(true))] {
        let turn = HearingTurn {
            line: "l-2".to_owned(),
            state,
            since_us: 1,
            request: None,
            words,
            began_after: false,
            faint: false,
        };
        turns.publish_json(monotonic_us(), &turn).unwrap();
        thread::sleep(Duration::from_millis(60));
    }
    let mut tells = |line: &str, called: serde_json::Value| {
        let mut heard = json!({"words": "Shall we eat?", "faced": false});
        if !called.is_null() {
            heard["called"] = called;
        }
        let entry = json!({"n": 1, "kind": "heard", "at_us": 1, "since_us": 1, "ref": line, "heard": heard,
            "to_the_lamp": (line == "l-2" && !heard["called"].is_null()).then_some(false)});
        let state = json!({"people_in_view": 0, "happened": {"n": 1, "entries": [entry]}});
        world.publish_json(monotonic_us(), &state).unwrap();
        mind.alive().unwrap();
        turns.alive().unwrap();
        lamp.outcomes.recv(Duration::from_millis(300)).unwrap()
    };
    assert!(
        tells("l-1", json!({"open": false})).is_none(),
        "another line"
    );
    assert!(tells("l-2", json!(null)).is_none(), "not settled yet");
    let (mut end, began) = (None, Instant::now());
    while end.is_none() && began.elapsed() < Duration::from_secs(8) {
        end = tells("l-2", json!({"open": false}));
    }
    let end: RobotOutcome = end.expect("it goes on").parse().unwrap();
    assert_eq!(end.outcome, pai_msgs::Went::Did);
    assert_eq!(*lamp.heard.lock().unwrap(), [2, 4]);
}

/// All of it lies there as the voice looks: the mind says that the line leaves this answer alone, and that it was for the lamp, and
/// the world has that verdict already. The mind's own word goes first, and the answer goes on (Builder 3 on #13122, 29 Dec).
#[test]
fn what_the_world_says_never_goes_before_the_minds_own_word() {
    let mut lamp = Lamp::new();
    let bus = lamp.bus.clone();
    let mut mind =
        (bus.publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind"))
            .unwrap();
    let mut pauses =
        (bus.publisher_declared(CallPause::TOPIC, &CallPause::declaration(), "mind")).unwrap();
    let mut verdicts =
        (bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "mind")).unwrap();
    let mut turns =
        (bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "hear")).unwrap();
    let mut world =
        (bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")).unwrap();
    mind.alive().unwrap();
    thread::sleep(Duration::from_millis(1_200));
    let whole = json!({"ended": "whole", "answers_line": "l-1"});
    lamp.goal("c-1", talk(1, "One two three. Four five.", whole))
        .unwrap();
    lamp.soon(|heard| heard.contains(&2));
    let mut says = |state, words| {
        let turn = HearingTurn {
            line: "l-2".to_owned(),
            state,
            since_us: 1,
            request: None,
            words,
            began_after: false,
            faint: false,
        };
        turns.publish_json(monotonic_us(), &turn).unwrap();
        thread::sleep(Duration::from_millis(60));
    };
    says(TurnState::Speaking, None);
    says(TurnState::Ended, Some(true));
    // It stands still at the end of a pass for as long as this is held.
    let is = lamp.is.clone();
    let held = is.lock().unwrap();
    thread::sleep(Duration::from_millis(200));
    let now = monotonic_us();
    let pause = json!({"line": "l-2", "until_us": 1, "finished": "not_known", "leaves": "l-1", "at_us": now});
    let pause: CallPause = serde_json::from_value(pause).unwrap();
    pause.check().unwrap();
    pauses.publish_json(now, &pause).unwrap();
    let called = json!({"open": true, "why": "for_me"});
    let verdict =
        json!({"line": "l-2", "called": called, "waited_ms": 0, "at_us": now, "settled": true});
    verdicts.publish_json(now, &verdict).unwrap();
    let entry = json!({"n": 1, "kind": "heard", "at_us": 1, "since_us": 1, "ref": "l-2", "to_the_lamp": true,
        "heard": {"words": "Go on.", "faced": false, "called": called}});
    let state = json!({"people_in_view": 0, "happened": {"n": 1, "entries": [entry]}});
    world.publish_json(now, &state).unwrap();
    drop(held);
    let end = lamp.outcome();
    assert_eq!((end.outcome, end.why), (pai_msgs::Went::Did, None));
}

/// Nothing it tells of itself can be kept any more, as where `/run` is full (a lamp was silent for three minutes, 28 Dec
/// 2026). It speaks all the same, line after line, and whoever listens hears how each went. Once there is room again, its
/// list is as it should be.
#[test]
fn it_speaks_though_nothing_it_tells_can_be_kept() {
    use std::os::unix::fs::PermissionsExt;
    let mut lamp = Lamp::new();
    let held = pai_msgs::ActHolds::topic(NAME);
    let topics = [
        "speak/say/status",
        "speak/say/result",
        "speak/say/feedback",
        VoiceNow::TOPIC,
        VoiceState::TOPIC,
        VoiceSaying::TOPIC,
        VoicePhrase::TOPIC,
        SaidLine::TOPIC,
        SpeakerPlay::TOPIC,
        &held,
    ];
    let root = lamp.bus.root().to_owned();
    let room = |there: bool| {
        for folder in topics.map(|topic| root.join(topic)) {
            let mode = if there { 0o755 } else { 0o500 };
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    room(false);
    for n in 1..5 {
        // And begun anew in the middle of it.
        if n == 3 {
            lamp.dies();
            lamp.starts();
        }
        let id = format!("c-{n}");
        let line = json!({"skill": "app", "text": "Hello.", "exact": true, "expires_in_ms": 9_000});
        lamp.goal(&id, line).unwrap();
        lamp.soon(|heard| heard.len() == n);
        let end = lamp.outcome();
        assert_eq!((end.ask.as_str(), end.outcome), (&*id, pai_msgs::Went::Did));
    }
    room(true);
    let began = Instant::now();
    let find = || act_ends::find(&lamp.bus, &[NAME], "c-4");
    while !matches!(find(), Where::Ended(_)) {
        assert!(began.elapsed() < Duration::from_secs(20), "{:?}", find());
        thread::sleep(Duration::from_millis(50));
    }
}

/// Were its place kept by a lamp that couldn't be made, the fifth would wait for ever.
#[test]
fn a_lamp_that_cannot_be_made_gives_its_place_back() {
    for _ in 0..5 {
        let made = thread::spawn(|| {
            let _place = Place::free();
            panic!("no room on the disk");
        });
        made.join().unwrap_err();
    }
    drop(Place::free());
}
