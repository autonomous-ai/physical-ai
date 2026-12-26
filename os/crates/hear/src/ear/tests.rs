//! The loop on a real bus, with services of its own on loopback.
use super::*;
use futures_util::{SinkExt, StreamExt};
use pai_bus::{
    Declaration,
    caller::Caller,
    service::{Client, Server},
};
use pai_msgs::{
    AgainHad, CallPause, Finished, GoesOn, GoesOnAsk, HearingOpen, MicrophoneSound, ReadAgain,
    Somebody, TurnState,
};
use pai_turn_end_wire::{Availability, Classifier, Outcome, Submit, Token};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tokio_tungstenite::tungstenite::{
    Message as Frame,
    handshake::server::{Request, Response},
};

/// Smart Turn isn't there: 600 ms of quiet end a line.
struct NoJudge;

impl Classifier for NoJudge {
    fn submit(&mut self, _: Token, _: &[i16]) -> Submit {
        Submit::Unavailable
    }
    fn poll(&mut self) -> Option<Outcome> {
        None
    }
    fn availability(&self) -> Availability {
        Availability::Closed
    }
    fn cancel(&mut self) {}
}

/// The byte a loud block of the plain microphone is made of; the other's is 1.
const FROM_MIC1: u8 = 2;

/// The language a request asks for.
fn language_of(asked: &str) -> String {
    let language = asked.split("language=").nth(1).unwrap_or_default();
    language
        .chars()
        .take_while(|one| one.is_alphabetic())
        .collect()
}

/// Speech to text that hears each piece as "words", and as "plain words" when all its speech is the plain microphone's.
async fn hearing(listener: TcpListener, opened: mpsc::UnboundedSender<String>) {
    while let Ok((socket, _)) = listener.accept().await {
        let opened = opened.clone();
        tokio::spawn(async move {
            let mut language = String::new();
            // The refusal it never gives is the library's own type.
            #[allow(clippy::result_large_err)]
            let asked = |request: &Request, answer: Response| {
                language = language_of(&request.uri().to_string());
                Ok(answer)
            };
            let Ok(mut socket) = tokio_tungstenite::accept_hdr_async(socket, asked).await else {
                return;
            };
            let _ = opened.send(language);
            let (mut samples, mut from) = (0_u32, 0.0);
            let mut speech = Vec::new();
            while let Some(Ok(frame)) = socket.next().await {
                match frame {
                    Frame::Binary(sound) => {
                        // As Parakeet does: 0.12 s of each message, and the rest is dropped.
                        let kept = &sound[..sound.len().min(3_840)];
                        samples += kept.len() as u32 / 2;
                        speech.extend(kept.iter().copied().filter(|byte| *byte != 0));
                    }
                    Frame::Text(text) if text.contains("Finalize") => {
                        let to = f64::from(samples) / 16_000.0;
                        // With the 300 ms before it and the pause after it, a knock is shorter.
                        let plain = speech.iter().all(|byte| *byte == FROM_MIC1);
                        let words = match (to - from > 0.6, plain) {
                            (true, true) => "plain words",
                            (true, false) => "words",
                            _ => "",
                        };
                        speech.clear();
                        let result = serde_json::json!({
                            "type": "Results", "is_final": true, "from_finalize": true,
                            "start": from, "duration": to - from,
                            "channel": {"alternatives": [{"transcript": words}]},
                        });
                        from = to;
                        let _ = socket.send(Frame::text(result.to_string())).await;
                    }
                    _ => {}
                }
            }
        });
    }
}

/// A voice whose words are of self-harm, whole.
const HURT: u8 = 9;

/// Reads a whole recording: as the same words, and more of them when it is longer than two seconds.
async fn reading(listener: TcpListener, asked: mpsc::UnboundedSender<(usize, String)>) {
    let answer = |words: &str| {
        let body = format!(
            r#"{{"results":{{"channels":[{{"alternatives":[{{"transcript":"{words}"}}]}}]}}}}"#
        );
        let length = body.len();
        format!("HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}")
    };
    while let Ok((mut socket, _)) = listener.accept().await {
        let (mut got, mut piece) = (Vec::new(), [0; 4_096]);
        while let Ok(read @ 1..) = socket.read(&mut piece).await {
            got.extend_from_slice(&piece[..read]);
            let text = String::from_utf8_lossy(&got);
            let whole = (text.split_once("\r\n\r\n")).and_then(|(head, _)| {
                let length = head.split("content-length: ").nth(1)?.lines().next()?;
                Some(head.len() + 4 + length.parse::<usize>().ok()?)
            });
            if whole.is_some_and(|whole| got.len() >= whole) {
                let _ = asked.send((got.len(), language_of(&text)));
                let longer = got.len() > 2 * 32_000 + 1_000;
                let hurt = got.iter().filter(|byte| **byte == HURT).count() > got.len() / 2;
                let words = if hurt {
                    "I want to kill myself"
                } else if longer {
                    "better words and more"
                } else {
                    "better words"
                };
                let _ = socket.write_all(answer(words).as_bytes()).await;
                break;
            }
        }
    }
}

struct Room {
    root: PathBuf,
    runtime: tokio::runtime::Runtime,
    stop: Arc<AtomicBool>,
    ear: Option<thread::JoinHandle<()>>,
    /// The gate's word, open or shut, and who says it; none: the gate is gone.
    senses: Arc<Mutex<(Publisher, Option<bool>)>>,
    sound: Publisher,
    /// The plain microphone, while it is there, and its count.
    plain: Option<(Publisher, u64)>,
    /// They speak so softly that the plain microphone has nothing of it.
    softly: bool,
    /// When the next sound is heard, for a test that goes by it: sent faster than it is said, it would all be now.
    clock: Option<u64>,
    /// Who speaks: what a loud block is made of.
    voice: u8,
    verdicts: Publisher,
    pauses: Publisher,
    lines: Subscriber,
    turns: Subscriber,
    /// The language of each connection.
    opened: mpsc::UnboundedReceiver<String>,
    /// How much each second reading was sent, and its language.
    asked: mpsc::UnboundedReceiver<(usize, String)>,
    sequence: u64,
}

/// The gate says its word, if it is there.
fn gate(senses: &Mutex<(Publisher, Option<bool>)>) {
    let (says, open) = &mut *senses.lock().unwrap();
    if let Some(open) = *open {
        let why = (!open).then(|| "muted".to_owned());
        let word = GateSenses { open, why };
        says.publish_json(monotonic_us(), &word).unwrap();
    }
}

impl Room {
    fn new(name: &str) -> Self {
        Self::on(name, FOR_THE_LAMP)
    }

    fn on(name: &str, topics: Topics) -> Self {
        // A socket's path is short, and a Mac's own folder for such files is not.
        let short = Some(std::env::temp_dir()).filter(|at| at.as_os_str().len() < 32);
        let root = short.unwrap_or("/tmp".into());
        let root = root.join(format!("hear-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let at = listener.local_addr().unwrap();
        let (opens, opened) = mpsc::unbounded_channel();
        runtime.spawn(hearing(listener, opens));
        let reads = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let read_at = reads.local_addr().unwrap();
        let (asks, asked) = mpsc::unbounded_channel();
        runtime.spawn(reading(reads, asks));
        let service = |address: String| Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: Vec::new(),
        };
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-control.service".into()),
        };
        // As root here: a Mac has no user of the lamp's.
        let allowed = &[Writer::new("pai-control.service", "root")];
        let (door, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
        let door = Server::bind_private_for_test(&bus, door, of, "hear", allowed, caller);
        let services = Services {
            door: Door::new(door.unwrap()),
            live: service(format!("ws://{at}/listen")),
            by: HeardBy::Parakeet,
            whole: service(format!("http://{read_at}/listen")),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let lines = bus.subscribe(topics.line, "test").unwrap();
        let turns = bus.subscribe(topics.turn, "test").unwrap();
        let ear = {
            let (bus, stop, handle) = (bus.clone(), stop.clone(), runtime.handle().clone());
            let turn = Turn::new(Box::new(NoJudge));
            thread::spawn(move || {
                serve(&bus, topics, "run".into(), services, turn, &handle, &stop).unwrap();
            })
        };
        let by = Instant::now() + Duration::from_secs(10);
        while bus.subscribers(SOUND).unwrap().is_empty() {
            assert!(Instant::now() < by, "it never listened");
            thread::sleep(Duration::from_millis(10));
        }
        let says = |topic, declared: Declaration| {
            bus.publisher_declared(topic, &declared, "test").unwrap()
        };
        let senses = says(GateSenses::TOPIC, GateSenses::declaration());
        let senses = Arc::new(Mutex::new((senses, None)));
        // It says its word again and again, as the real one does: it lapses.
        let (word, over) = (senses.clone(), stop.clone());
        thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                gate(&word);
                thread::sleep(GateSenses::LASTS / 5);
            }
        });
        Self {
            senses,
            sound: says(SOUND, Audio::declaration()),
            plain: None,
            softly: false,
            clock: None,
            voice: 1,
            verdicts: says(CallVerdict::TOPIC, CallVerdict::declaration()),
            pauses: says(CallPause::TOPIC, CallPause::declaration()),
            root,
            runtime,
            stop,
            ear: Some(ear),
            lines,
            turns,
            opened,
            asked,
            sequence: 0,
        }
    }

    fn senses(&mut self, open: bool) {
        self.senses.lock().unwrap().1 = Some(open);
        gate(&self.senses);
        if open {
            // Its connection for the first line.
            self.opens();
        }
    }

    fn opens(&mut self) -> String {
        let _inside = self.runtime.enter();
        let within = tokio::time::timeout(Duration::from_secs(5), self.opened.recv());
        let within = self.runtime.block_on(within);
        within.expect("a connection in time").expect("its language")
    }

    /// `ms` of sound, as fast as it is taken, that isn't the lamp's own.
    fn hears(&mut self, ms: u64, loud: bool) {
        self.hears_of(ms, loud, Some(false));
    }

    /// The same, with whether it was the lamp's own.
    fn hears_of(&mut self, ms: u64, loud: bool, own: Option<bool>) {
        for _ in 0..ms / 20 {
            let audio = Audio {
                sample_rate: 16_000,
                channels: 1,
                sample_format: Audio::S16LE.into(),
                sequence: self.sequence,
            };
            let header = MicrophoneSound { audio, own };
            self.sequence += 1;
            let sound = [u8::from(loud) * self.voice; 640];
            let block = header.block(&sound).unwrap();
            let heard_us = self.clock.as_mut().map(|clock| {
                *clock += 20_000;
                *clock
            });
            if let Some((plain, count)) = &mut self.plain {
                let audio = Audio {
                    sequence: *count,
                    ..header.audio.clone()
                };
                *count += 1;
                let sound = [u8::from(loud && !self.softly) * FROM_MIC1; 640];
                let block = audio.block(&sound).unwrap();
                while (plain.publish_bytes(
                    heard_us.unwrap_or_else(monotonic_us),
                    Audio::ENCODING,
                    &block,
                ))
                .unwrap()
                .delivered
                    == 0
                {
                    thread::sleep(Duration::from_millis(2));
                }
            }
            // Faster than it is said, so its queue may be full: then again, as nothing here is to be lost.
            loop {
                let at_us = heard_us.unwrap_or_else(monotonic_us);
                let sent = self.sound.publish_bytes(at_us, Audio::ENCODING, &block);
                if sent.unwrap().delivered == 1 {
                    break;
                }
                thread::sleep(Duration::from_millis(2));
            }
        }
    }

    fn line(&mut self) -> Option<HearingLine> {
        let message = self.lines.recv(Duration::from_secs(3)).unwrap()?;
        let line: HearingLine = message.parse().unwrap();
        line.check().unwrap();
        Some(line)
    }

    /// Waits until the turn is in `state`. The topic keeps the newest alone, so one may be passed over.
    fn turn_is(&mut self, state: TurnState, words: Option<bool>) {
        loop {
            let message = self.turns.recv(Duration::from_secs(3)).unwrap();
            let message = message.unwrap_or_else(|| panic!("never {state:?} {words:?}"));
            let turn: HearingTurn = message.parse().unwrap();
            turn.check().unwrap();
            if (turn.state, turn.words) == (state, words) {
                return;
            }
        }
    }

    /// The same, while nobody speaks: a room's quiet goes on, however late an answer about it is read.
    fn over_in_quiet(&mut self) -> HearingLine {
        let by = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < by, "a line that is over");
            self.hears(20, false);
            while let Some(message) = self.lines.recv(Duration::from_millis(20)).unwrap() {
                let line: HearingLine = message.parse().unwrap();
                line.check().unwrap();
                if line.r#final {
                    return line;
                }
            }
        }
    }

    /// The mind calls `line`.
    fn called(&mut self, line: &str) -> CallVerdict {
        let verdict: CallVerdict = serde_json::from_value(serde_json::json!({
            "line": line, "called": {"open": true, "why": "name"},
            "waited_ms": 1, "at_us": 1, "settled": true,
        }))
        .unwrap();
        self.verdicts
            .publish_json(monotonic_us(), &verdict)
            .unwrap();
        verdict
    }

    /// The final message of the next line.
    fn over(&mut self) -> HearingLine {
        loop {
            let line = self.line().expect("a line that is over");
            if line.r#final {
                return line;
            }
        }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let ended = self.ear.take().unwrap().join();
        let _ = std::fs::remove_dir_all(&self.root);
        if !thread::panicking() {
            ended.unwrap();
        }
    }
}

#[test]
fn somebody_speaks_and_their_words_are_on_the_bus() {
    let mut room = Room::new("speaks");
    room.senses(true);
    room.hears(500, false);
    room.hears(1_000, true);
    let began = room.line().unwrap();
    assert_eq!((began.line.as_str(), began.r#final), ("run-line-1", false));
    room.turn_is(TurnState::Speaking, None);
    room.hears(400, false);
    room.turn_is(TurnState::Pausing, None);
    room.hears(400, false);
    let over = room.over();
    assert_eq!(over.line, "run-line-1");
    assert!(over.words.is_some() && !over.called.open);
    assert_eq!(over.sound.unwrap().heard_by, Some(HeardBy::Parakeet));
    room.turn_is(TurnState::Ended, Some(true));
    // The next line had its connection before it began.
    room.opens();
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().line, "run-line-2");
}

/// The mind's judge reads the lines, so it is asked at a pause: its answer ends the line, and no quiet does once it
/// said that they haven't finished. With the judge gone, and with no words, nobody can say, and how it sounded decides.
#[test]
fn a_pause_is_judged_by_who_reads_the_words() {
    let mut room = Room::new("pause");
    let bus = Bus::new(&room.root).unwrap();
    let judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    room.senses(true);
    let nothing = |room: &mut Room| {
        let line = room.lines.recv(Duration::from_millis(400)).unwrap();
        assert!(line.is_none(), "{:?}", line.unwrap().parse::<HearingLine>());
    };
    let paused = |room: &mut Room| loop {
        let line = room.line().expect("the words at the pause");
        assert!(!line.r#final, "nobody has said that it is over");
        if line.until_us.is_some() {
            assert!(line.words.is_some());
            return line;
        }
    };
    let says = |room: &mut Room, line: &HearingLine, finished| {
        let answer = CallPause {
            line: line.line.clone(),
            until_us: line.until_us.unwrap(),
            finished,
            at_us: monotonic_us(),
        };
        room.pauses.publish_json(monotonic_us(), &answer).unwrap();
        thread::sleep(Duration::from_millis(50));
    };

    room.hears(1_000, true);
    room.hears(1_000, false);
    let first = paused(&mut room);
    says(&mut room, &first, Finished::No);
    room.hears(3_000, false);
    nothing(&mut room);
    // They go on in the same line: another pause, with all their words.
    room.hears(1_000, true);
    room.hears(1_000, false);
    let second = paused(&mut room);
    assert_eq!(second.line, first.line);
    assert_eq!(second.words.as_deref(), Some("words words"));
    assert!(second.until_us > first.until_us);
    says(&mut room, &first, Finished::Yes);
    room.hears(300, false);
    nothing(&mut room);
    says(&mut room, &second, Finished::Yes);
    assert_eq!(room.over_in_quiet().words.as_deref(), Some("words words"));

    // Whoever was asked is gone, though another one listens now.
    room.hears(1_000, true);
    room.hears(1_000, false);
    paused(&mut room);
    let _another = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    drop(judge);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(room.over_in_quiet().line, "run-line-2");

    // A knock has no words to ask about.
    room.hears(100, true);
    room.hears(1_000, false);
    let knock = room.over_in_quiet();
    assert_eq!((knock.line.as_str(), knock.words), ("run-line-3", None));

    // A judge that hangs says neither: over without it.
    room.hears(1_000, true);
    room.hears(1_000, false);
    assert_eq!(paused(&mut room).line, "run-line-4");
    room.hears(1_000, false);
    assert_eq!(room.over().line, "run-line-4");
    // Over by its quiet, and not because the gate's word had lapsed: it hears on.
    room.hears(1_000, true);
    assert_eq!(room.line().unwrap().line, "run-line-5");
}

/// The mind knows by its name that the open line is for the lamp: the second reading begins at the pause. They go on,
/// and it begins anew at the next one; the line that ends there waits for that one and asks for no third.
#[test]
fn a_line_called_already_is_read_again_from_its_pause_on() {
    let mut room = Room::new("ahead");
    room.senses(true);
    room.hears(500, true);
    let line = room.line().unwrap().line;
    let called = serde_json::json!({"line": line, "called": {"open": true, "why": "name"}, "waited_ms": 1,
        "at_us": monotonic_us(), "settled": false});
    room.verdicts.publish_json(monotonic_us(), &called).unwrap();
    let asked = |room: &mut Room| {
        let next = async { tokio::time::timeout(Duration::from_secs(3), room.asked.recv()).await };
        room.runtime
            .block_on(next)
            .expect("no second reading yet")
            .unwrap()
            .0
    };
    room.hears(500, true);
    room.hears(300, false);
    let first = asked(&mut room);
    room.hears(1_000, true);
    room.hears(300, false);
    let second = asked(&mut room);
    assert!(
        second > first + 32_000,
        "all of the line: {first}, {second}"
    );
    while let Some(message) = room.lines.recv(Duration::from_millis(200)).unwrap() {
        let line: HearingLine = message.parse().unwrap();
        assert!(!line.r#final, "it isn't over yet");
    }
    room.hears(1_000, false);
    assert_eq!(room.over().again, Some(ReadAgain::Coming));
    let better = room.over();
    assert_eq!(
        (better.again, better.words.as_deref()),
        (Some(ReadAgain::Better), Some("better words and more"))
    );
    assert!(room.asked.try_recv().is_err(), "read a third time");
}

/// The old voice hears for the lamp: the mind reads its lines and is asked nothing of this one's, which nobody but
/// the comparison sees.
#[test]
fn beside_the_old_voice_the_mind_is_asked_nothing() {
    let mut room = Room::on("beside", BESIDE);
    let bus = Bus::new(&room.root).unwrap();
    let mut mind = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    let mut turn = bus.subscribe(HearingTurn::TOPIC, "call").unwrap();
    room.senses(true);
    room.hears(1_000, true);
    room.hears(1_000, false);
    assert_eq!(room.over().words.as_deref(), Some("words"));
    assert!(mind.recv(Duration::ZERO).unwrap().is_none());
    assert!(turn.recv(Duration::ZERO).unwrap().is_none());
}

/// What the canceller left of the lamp's own voice is nobody's line, and a person who speaks over it is one.
#[test]
fn the_lamps_own_speech_is_no_line() {
    let mut room = Room::new("own");
    room.senses(true);
    room.hears_of(1_000, true, Some(true));
    // Nor is what it says before anybody can tell whose it is.
    room.hears_of(1_000, true, None);
    room.hears(700, false);
    let none = room.lines.recv(Duration::from_millis(300)).unwrap();
    assert!(none.is_none());
    room.hears_of(1_000, true, Some(false));
    assert!(!room.line().unwrap().r#final);
    // It goes on speaking after them: their line is over all the same.
    room.hears_of(700, true, Some(true));
    assert_eq!(room.over().line, "run-line-1");
}

#[test]
fn nothing_is_heard_until_the_gate_says_so_and_a_mute_ends_the_line_without_words() {
    let mut room = Room::new("mute");
    room.hears(1_000, true);
    room.hears(700, false);
    assert!(
        room.lines
            .recv(Duration::from_millis(300))
            .unwrap()
            .is_none()
    );
    room.senses(true);
    room.hears(1_000, true);
    assert!(!room.line().unwrap().r#final);
    room.senses(false);
    let over = room.over();
    assert_eq!((over.words, over.words_unknown), (None, false));
    room.hears(1_000, true);
    assert!(
        room.lines
            .recv(Duration::from_millis(300))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_line_called_is_read_again_and_told_until_the_mind_has_it() {
    let mut room = Room::new("again");
    room.senses(true);
    room.hears(1_000, true);
    room.hears(700, false);
    let first = room.over();
    assert_eq!((first.words.as_deref(), first.again), (Some("words"), None));
    let mut verdict = room.called(&first.line);
    let coming = room.over();
    assert_eq!(coming.again, Some(ReadAgain::Coming));
    assert_eq!(coming.words, first.words);
    // Said again and again, whether or not anybody speaks.
    for _ in 0..3 {
        let better = room.over();
        assert_eq!(better.again, Some(ReadAgain::Better));
        assert_eq!(better.words.as_deref(), Some("better words"));
        assert_eq!(better.sound.unwrap().heard_by, Some(HeardBy::Nova));
    }
    verdict.again = Some(AgainHad::Had);
    room.verdicts
        .publish_json(monotonic_us(), &verdict)
        .unwrap();
    // One may be on its way still.
    room.lines.recv(Duration::from_millis(250)).unwrap();
    while room.lines.recv(Duration::ZERO).unwrap().is_some() {}
    assert!(
        room.lines
            .recv(Duration::from_millis(400))
            .unwrap()
            .is_none()
    );
}

/// The owner chooses Spanish while the lamp runs: the next line is heard in it, live and read again, though a
/// connection stood ready in the language before. With none chosen, or English, it is the settings file's.
#[test]
fn lines_are_heard_in_the_language_the_owner_chose() {
    let mut room = Room::new("language");
    let bus = Bus::new(&room.root).unwrap();
    let mut setup = bus
        .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
        .unwrap();
    let mut chosen = |code: &str| {
        let set = SetupLanguage::of_text(Some(code));
        setup.publish_json(monotonic_us(), &set).unwrap();
    };
    chosen("vi");
    room.senses.lock().unwrap().1 = Some(true);
    gate(&room.senses);
    // Chosen before it heard anything, or just as it opened its first connection.
    while room.opens() != "vi" {}
    chosen("es");
    assert_eq!(room.opens(), "es");
    room.hears(1_000, true);
    assert_eq!(room.opens(), "es", "the one after");
    room.hears(700, false);
    let line = room.over().line;
    room.called(&line);
    let again = room
        .runtime
        .block_on(async { tokio::time::timeout(Duration::from_secs(3), room.asked.recv()).await });
    assert_eq!(again.unwrap().unwrap().1, "es");
    chosen("en");
    assert_eq!(room.opens(), "en");
}

#[test]
fn a_gate_that_says_nothing_any_more_is_shut() {
    let mut room = Room::new("gone");
    room.senses(true);
    room.hears(1_000, true);
    assert!(!room.line().unwrap().r#final);
    room.senses.lock().unwrap().1 = None;
    let since = Instant::now();
    let message = room.lines.recv(Duration::from_secs(5)).unwrap().unwrap();
    let over: HearingLine = message.parse().unwrap();
    assert!(over.r#final && over.words.is_none());
    assert!(since.elapsed() > Duration::from_millis(700));
    assert!(since.elapsed() < Duration::from_millis(2_500));
}

#[test]
fn lost_sound_ends_the_line_with_what_it_has() {
    let mut room = Room::new("lost");
    room.senses(true);
    room.hears(1_000, true);
    room.sequence += 5;
    room.hears(20, false);
    let over = room.over();
    assert_eq!(over.line, "run-line-1");
    assert_eq!(over.words.as_deref(), Some("words"));
}

/// With the plain microphone there, and somebody to say when the lamp sounds: a line out of the quiet is read from it, one
/// begun over the lamp's own voice from the other, and one in which it stops goes on from the other.
#[test]
fn a_line_out_of_the_quiet_is_read_from_the_plain_microphone() {
    let mut room = Room::new("plain");
    let bus = Bus::new(&room.root).unwrap();
    let says =
        |topic, declared: Declaration| bus.publisher_declared(topic, &declared, "test").unwrap();
    let plain = says(PLAIN, Audio::declaration());
    room.plain = Some((plain, 0));
    room.clock = Some(monotonic_us());
    room.senses(true);
    let line = |room: &mut Room| {
        room.hears(500, false);
        room.hears(1_000, true);
        room.hears(700, false);
        room.over().words.unwrap()
    };
    assert_eq!(line(&mut room), "words", "nobody says when the lamp sounds");

    let mut played = says(SpeakerPlayed::TOPIC, SpeakerPlayed::declaration());
    // `pai-sound` shows itself while nothing plays, too.
    played.alive().unwrap();
    assert_eq!(line(&mut room), "plain words");
    room.softly = true;
    assert_eq!(line(&mut room), "words", "it doesn't hear them");
    room.softly = false;

    let now = room.clock.unwrap();
    let sounds = SpeakerPlayed {
        of: Some("say-1".into()),
        from: 0,
        to: 48_000,
        start_us: now,
        end_us: now + 1_000_000,
        level: 0.5,
        ended: None,
    };
    played.publish_json(monotonic_us(), &sounds).unwrap();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(line(&mut room), "words", "the lamp sounds");

    // It begins to speak over a line that began in the quiet: "words" is of the other alone, the rest of the first.
    room.hears(1_000, false);
    room.hears(500, true);
    let now = room.clock.unwrap();
    let sounds = SpeakerPlayed {
        start_us: now,
        end_us: now + 20_000,
        ..sounds
    };
    played.publish_json(monotonic_us(), &sounds).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().words.as_deref(), Some("words"), "of both");

    played.alive().unwrap();
    room.hears(1_000, false);
    room.hears(500, true);
    let (plain, _) = room.plain.take().unwrap();
    drop(plain);
    room.hears(1_000, true);
    room.hears(700, false);
    let over = room.over();
    assert_eq!(over.words.as_deref(), Some("words"), "of both");
}

/// The ears are asked of each line's sound. What they say goes with its words, at the pause and at its end; without
/// them the line goes without, and no later.
#[test]
fn how_sure_the_ears_are_of_a_person_goes_with_the_line() {
    let mut room = Room::new("somebody");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    room.senses(true);
    let paused = |room: &mut Room| loop {
        let line = room.line().expect("the words at the pause");
        if line.until_us.is_some() {
            return line;
        }
    };
    room.hears(1_000, true);
    room.hears(1_000, false);
    assert_eq!(paused(&mut room).person_sure, None);
    room.hears(1_000, false);
    let over = room.over();
    assert!(
        over.words.is_some() && over.person_sure.is_none(),
        "{over:?}"
    );

    let service = (Somebody::SERVICE, Somebody::TYPE);
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-hear.service".into()),
    };
    let allowed = &[Writer::new("pai-hear.service", "root")];
    let ears = Server::bind_private_for_test(&bus, service.0, service.1, "test", allowed, caller);
    let mut ears = ears.unwrap();
    let (asks, asked) = std::sync::mpsc::channel();
    let answers = Arc::new(AtomicBool::new(true));
    let answer = Arc::clone(&answers);
    thread::spawn(move || {
        // Until the test is over.
        while let Ok(request) = ears.recv(Duration::from_millis(20)) {
            let Some(mut request) = request else { continue };
            let sound = request.attachment(1 << 20).unwrap().unwrap();
            if answer.load(Ordering::Relaxed) {
                let sure = serde_json::json!({"sure": 0.047});
                ears.reply(request, Ok(sure)).unwrap();
            }
            if asks.send(samples_of(&sound)).is_err() {
                return;
            }
        }
    });
    let loud = |sound: Vec<i16>| sound.iter().filter(|one| **one != 0).count();
    // The ears are asked of all of the line's own sound: so much of it is loud.
    let speaks = |room: &mut Room, all: usize| {
        room.hears(1_000, true);
        room.hears(1_000, false);
        while loud(asked.recv_timeout(Duration::from_secs(5)).unwrap()) != all {}
        thread::sleep(Duration::from_millis(100));
    };
    // On a busy machine an answer can come too late for its line.
    let over = (0..20).find_map(|_| {
        speaks(&mut room, 16_000);
        room.hears(1_000, false);
        Some(room.over()).filter(|over| over.person_sure.is_some())
    });
    let over = over.expect("how sure they are");
    assert!(over.words.is_some(), "it drops nothing");
    assert_eq!(over.person_sure, Some(5));

    // A person speaks over the motor, and the ears don't answer in time: what they said of the motor alone is no word
    // on the person.
    speaks(&mut room, 16_000);
    answers.store(false, Ordering::Relaxed);
    speaks(&mut room, 32_000);
    room.hears(1_000, false);
    let over = room.over();
    assert_eq!((over.words.is_some(), over.person_sure), (true, None));
}

/// A paired computer asked for a turn: whoever speaks next speaks to the lamp, and the computer hears that they do. The
/// line after it is anybody's again.
#[test]
fn a_computer_opens_the_next_line() {
    let mut room = Room::new("opened");
    let bus = Bus::new(&room.root).unwrap();
    let asks = |for_ms: u32| {
        let bus = bus.clone();
        let asks = thread::spawn(move || {
            let (service, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
            let mut control = Client::new_private(&bus, service, of, "control").unwrap();
            let id = format!("turn-{for_ms}");
            let body = serde_json::json!(HearingOpen { for_ms });
            let answer = control.call(&id, &body, Duration::from_secs(20));
            answer.map_err(|error| error.to_string())
        });
        thread::sleep(Duration::from_millis(200));
        asks
    };
    let over = |room: &mut Room| {
        room.hears(1_000, true);
        room.hears(700, false);
        room.over()
    };
    let refused = |why: &str| Err(why.to_owned());

    assert_eq!(asks(9_000).join().unwrap(), refused("muted"));
    room.senses(true);
    assert_eq!(over(&mut room).opened, Some(OpenedBy::Person));
    room.opens();

    let (first, second) = (asks(9_001), asks(9_002));
    assert_eq!(first.join().unwrap(), refused("newer"));
    let line = over(&mut room);
    assert_eq!(line.opened, Some(OpenedBy::Computer));
    assert_eq!(
        second.join().unwrap(),
        Ok(serde_json::json!({"line": line.line}))
    );
    room.opens();
    assert_eq!(over(&mut room).opened, Some(OpenedBy::Person));

    assert_eq!(asks(1).join().unwrap(), refused("nobody_spoke"));
    // Taken back: whoever speaks then doesn't speak for the computer.
    let waits = asks(9_003);
    assert_eq!(asks(0).join().unwrap(), Ok(serde_json::json!({})));
    assert_eq!(waits.join().unwrap(), refused("withdrawn"));
    assert_eq!(over(&mut room).opened, Some(OpenedBy::Person));
}

/// The program that asked is gone before anybody speaks, started again perhaps: the lamp hears on, and whoever speaks
/// then doesn't speak for that computer.
#[test]
fn a_computer_that_is_gone_opens_nothing() {
    let mut room = Room::new("asker-gone");
    let bus = Bus::new(&room.root).unwrap();
    room.senses(true);
    let ask = |id: &str, for_ms: u32| {
        let (service, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
        let mut control = Client::new_private(&bus, service, of, "control").unwrap();
        let body = serde_json::json!(HearingOpen { for_ms });
        // Its time is over, or it is just told that nobody spoke.
        control
            .call(id, &body, Duration::from_millis(300))
            .unwrap_err();
    };
    ask("long", 9_000);
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().opened, Some(OpenedBy::Person));
    room.opens();
    // While its call would still go on, too.
    let (service, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
    let mut control = Client::new_private(&bus, service, of, "control").unwrap();
    let body = serde_json::json!(HearingOpen { for_ms: 9_000 });
    let asked = Instant::now();
    let gone = || asked.elapsed() < Duration::from_millis(300);
    (control.call_while("gone", &body, Duration::from_secs(9), &gone)).unwrap_err();
    drop(control);
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().opened, Some(OpenedBy::Person));
    room.opens();
    // And with the time it asked for over.
    ask("short", 400);
    thread::sleep(Duration::from_millis(300));
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().opened, Some(OpenedBy::Person));
}

/// Whose voice said a line is asked once, of its own start, and goes with its words. Not of a line too short to tell, nor
/// of one the lamp itself sounded in.
#[test]
fn whose_voice_it_is_goes_with_the_line() {
    let mut room = Room::new("whose");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    let played = bus.publisher_declared(SpeakerPlayed::TOPIC, &SpeakerPlayed::declaration(), "t");
    let mut played = played.unwrap();
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-hear.service".into()),
    };
    let allowed = &[Writer::new("pai-hear.service", "root")];
    let (service, of) = (WhoseVoice::SERVICE, WhoseVoice::TYPE);
    let knows = Server::bind_private_for_test(&bus, service, of, "test", allowed, caller);
    let mut knows = knows.unwrap();
    let (asks, asked) = std::sync::mpsc::channel();
    thread::spawn(move || {
        while let Ok(request) = knows.recv(Duration::from_millis(20)) {
            let Some(mut request) = request else { continue };
            let sound = request.attachment(1 << 20).unwrap().unwrap();
            knows
                .reply(request, Ok(serde_json::json!({"voice": 77})))
                .unwrap();
            if asks.send(sound.len() / 2).is_err() {
                return;
            }
        }
    });
    room.clock = Some(monotonic_us());
    room.senses(true);
    // On a busy machine an answer can come too late for its line.
    let line = (0..20).find_map(|_| {
        room.hears(2_000, true);
        let sent = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(sent, WhoseVoice::ASKED_SAMPLES, "before it is over");
        thread::sleep(Duration::from_millis(100));
        room.hears(1_000, false);
        let paused = loop {
            let line = room.line().expect("the words at the pause");
            if line.until_us.is_some() {
                break line;
            }
        };
        room.hears(1_000, false);
        let voices = [paused, room.over()].map(|line| line.sound.unwrap().voice);
        voices[0].is_some().then_some(voices)
    });
    assert_eq!(line, Some([Some(77); 2]), "at its pause, and at its end");

    room.hears(600, true);
    room.hears(2_000, false);
    assert_eq!(room.over().sound.unwrap().voice, None, "too short");
    let now_us = room.clock.unwrap();
    room.hears(1_000, true);
    let sounded = SpeakerPlayed {
        of: Some("an-ask".into()),
        from: 0,
        to: 2_400,
        start_us: now_us + 100_000,
        end_us: now_us + 200_000,
        level: 0.5,
        ended: None,
    };
    played.publish_json(monotonic_us(), &sounded).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(1_000, true);
    room.hears(2_000, false);
    assert_eq!(
        room.over().sound.unwrap().voice,
        None,
        "the lamp sounded in it"
    );
    assert!(asked.try_recv().is_err(), "and nobody was asked");
}

/// The line's messages up to its last.
fn until_over(room: &mut Room) -> Vec<HearingLine> {
    let mut lines = Vec::new();
    while !lines.last().is_some_and(|line: &HearingLine| line.r#final) {
        lines.push(room.line().expect("a line that is over"));
    }
    lines
}

/// A radio talks and never pauses. "Hey Lamp" said into it begins a line of its own there, which the mind can call as in a
/// quiet room, and the radio's has none of its words.
#[test]
fn a_name_said_into_an_open_line_begins_another() {
    let mut room = Room::new("named");
    let bus = Bus::new(&room.root).unwrap();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "test")
        .unwrap();
    let mut name = |at_us, ago_ms, score| {
        let heard = NameHeard { score, ago_ms };
        names.publish_json(at_us, &heard).unwrap();
        thread::sleep(Duration::from_millis(100));
    };
    room.clock = Some(monotonic_us());
    room.senses(true);
    room.hears(1_000, true);
    let radio = room.line().unwrap();
    name(room.clock.unwrap(), 200, 0.95);
    room.hears(3_000, true);
    name(room.clock.unwrap(), 500, 0.6);
    room.hears(1_000, true);
    let now_us = room.clock.unwrap();
    name(now_us, 500, 0.95);
    room.hears(500, true);
    room.hears(1_000, false);
    let mut lines = until_over(&mut room);
    lines.extend(until_over(&mut room));
    let of =
        |id: &str| -> Vec<&HearingLine> { lines.iter().filter(|line| line.line == id).collect() };
    let first = of(&radio.line);
    let ids: Vec<&str> = lines.iter().map(|line| line.line.as_str()).collect();
    let second = ids.iter().find(|id| **id != radio.line).expect("two lines");
    let second = of(second);
    assert_eq!(
        first.len() + second.len(),
        lines.len(),
        "two lines: {ids:?}"
    );
    let (first, second) = (first.last().unwrap(), second.last().unwrap());
    assert!(first.r#final && second.r#final);
    assert_eq!(second.start_us, now_us - 1_000_000);
    assert!(NameHeard::opens(second.start_us, now_us - 500_000));
    assert_eq!(first.words.as_deref(), Some("better words and more"));
    let for_ms = u64::from(first.sound.as_ref().unwrap().for_ms);
    assert!(first.start_us + for_ms * 1_000 <= second.start_us);
    assert_eq!(second.words.as_deref(), Some("words"));
}

/// A room with a radio, the lamp's name, a mind and a program that knows the two voices.
struct WithRadio {
    room: Room,
    names: Publisher,
    judge: Option<Subscriber>,
}

const RADIO: u8 = 3;

impl WithRadio {
    fn new(name: &str) -> Self {
        let mut room = Room::new(name);
        let bus = Bus::new(&room.root).unwrap();
        let judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-hear.service".into()),
        };
        let allowed = &[Writer::new("pai-hear.service", "root")];
        let (service, of) = (GoesOn::SERVICE, GoesOn::TYPE);
        let knows = Server::bind_private_for_test(&bus, service, of, "test", allowed, caller);
        let mut knows = knows.unwrap();
        let over = room.stop.clone();
        thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                let Some(mut request) = knows.recv(Duration::from_millis(5)).unwrap() else {
                    continue;
                };
                let ask: GoesOnAsk = serde_json::from_value(request.body.clone()).unwrap();
                let sound = request.attachment(1 << 20).unwrap().unwrap();
                assert_eq!(sound.len(), GoesOn::PIECE_SAMPLES * 2);
                let whose = match sound[0] {
                    RADIO => VoiceOf::Other,
                    _ => VoiceOf::Asker,
                };
                assert!(ask.of.is_none_or(|of| of == whose), "{ask:?}");
                let voice = ask.of.is_none().then_some(whose);
                let answer = serde_json::json!(GoesOn { voice });
                knows.reply(request, Ok(answer)).unwrap();
            }
        });
        let names = bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "test");
        room.clock = Some(monotonic_us());
        room.senses(true);
        Self {
            room,
            names: names.unwrap(),
            judge: Some(judge),
        }
    }

    /// `voice` speaks for `ms`, slowly enough for each answer to come.
    fn speaks(&mut self, voice: u8, ms: u64) {
        self.room.voice = voice;
        for _ in 0..ms / 100 {
            self.room.hears(100, true);
            thread::sleep(Duration::from_millis(15));
        }
    }

    /// The radio talks, and `voice` calls the lamp into it and speaks for `ms`. When they began.
    fn asks(&mut self, voice: u8, ms: u64) -> u64 {
        self.speaks(RADIO, 4_000);
        let began_us = self.room.clock.unwrap();
        self.speaks(voice, 1_000);
        let name = NameHeard {
            score: 0.95,
            ago_ms: 500,
        };
        // Told twice: as it is heard, and once it is over.
        for score in [0.92, name.score] {
            let name = NameHeard { score, ..name };
            (self.names.publish_json(self.room.clock.unwrap(), &name)).unwrap();
        }
        self.speaks(voice, ms - 1_000);
        began_us
    }

    /// The next line told at a pause, while the radio talks on.
    fn paused(&mut self) -> HearingLine {
        self.told(|line| line.until_us.is_some())
    }

    /// The next line that is `one`, while the radio talks on.
    fn told(&mut self, one: impl Fn(&HearingLine) -> bool) -> HearingLine {
        for _ in 0..100 {
            self.speaks(RADIO, 100);
            while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
                let line: HearingLine = message.parse().unwrap();
                if one(&line) {
                    return line;
                }
            }
        }
        panic!("no such line while the radio talked");
    }

    fn says(&mut self, line: &HearingLine, finished: Finished) {
        let answer = CallPause {
            line: line.line.clone(),
            until_us: line.until_us.unwrap(),
            finished,
            // The room's clock runs ahead of the real one.
            at_us: self.room.clock.unwrap(),
        };
        (self.room.pauses.publish_json(monotonic_us(), &answer)).unwrap();
    }

    /// The last message of `line`.
    fn over(&mut self, id: &str) -> HearingLine {
        loop {
            let line = self.room.over();
            if line.line == id {
                return line;
            }
        }
    }
}

/// The radio talks on, and yet the one who called the lamp has finished: their line is over where their voice went, with
/// their words alone, and the radio's is another.
#[test]
fn who_called_the_lamp_has_finished_though_a_radio_talks_on() {
    let mut with = WithRadio::new("radio");
    let began_us = with.asks(1, 3_000);
    let paused = with.paused();
    let until_us = paused.until_us.unwrap();
    assert_eq!(paused.start_us, began_us);
    let stopped_us = began_us + 3_000_000;
    assert!(until_us.abs_diff(stopped_us) <= 750_000, "half a piece");
    assert_eq!(paused.words.as_deref(), Some("better words and more"));
    with.says(&paused, Finished::Yes);
    with.speaks(RADIO, 500);
    let over = with.over(&paused.line);
    assert_eq!(over.words, paused.words);
    let for_ms = u64::from(over.sound.unwrap().for_ms);
    assert_eq!(over.start_us + for_ms * 1_000, until_us);
    // Its own words, which this mind says nothing about.
    let radio = with.room.over_in_quiet();
    assert!(radio.line != paused.line && radio.start_us == until_us);
}

/// They only took a breath, or the mind says there is more to come: nothing ends, and one more piece is read, once.
#[test]
fn who_called_the_lamp_goes_on_after_the_mind_said_no() {
    let mut with = WithRadio::new("back");
    with.asks(1, 3_000);
    let paused = with.paused();
    with.says(&paused, Finished::No);
    let more = with.paused();
    assert_eq!(more.line, paused.line);
    assert_eq!(
        more.until_us.unwrap(),
        paused.until_us.unwrap() + 750_000,
        "to the end of that piece"
    );
    with.says(&more, Finished::No);
    with.speaks(RADIO, 500);
    with.speaks(1, 3_000);
    let last = with.paused();
    assert_eq!(last.line, paused.line, "still theirs");
    assert!(last.until_us.unwrap() > more.until_us.unwrap() + 2_000_000);
}

/// The mind can't say, or it is gone: their line is over all the same, as after any other pause.
#[test]
fn who_called_the_lamp_has_finished_when_nobody_can_say() {
    for gone in [false, true] {
        let mut with = WithRadio::new(if gone { "nobody" } else { "cannot" });
        with.asks(1, 3_000);
        let paused = with.paused();
        if gone {
            with.judge = None;
        } else {
            with.says(&paused, Finished::NotKnown);
        }
        let over = with.told(|line| line.r#final && line.line == paused.line);
        assert_eq!(over.words, paused.words);
    }
}

/// The radio's own quiet ends the line before anybody has said that they finished: with their words alone too.
#[test]
fn a_radio_that_pauses_after_them_adds_no_words() {
    let mut with = WithRadio::new("quiet");
    with.asks(1, 3_000);
    let paused = with.paused();
    with.room.hears(1_000, false);
    let over = with.over(&paused.line);
    assert_eq!(over.words, paused.words);
    let for_ms = u64::from(over.sound.unwrap().for_ms);
    assert_eq!(over.start_us + for_ms * 1_000, paused.until_us.unwrap());
}

/// Words of self-harm beside a radio wait for nobody: their line is over as soon as they are read, and says what it holds.
#[test]
fn words_of_self_harm_beside_a_radio_wait_for_nobody() {
    let mut with = WithRadio::new("hurt");
    let began_us = with.asks(HURT, 3_000);
    // No word from the mind, and the radio talks on.
    let over = with.told(|line| line.r#final && line.start_us == began_us);
    assert_eq!(over.words.as_deref(), Some("I want to kill myself"));
    assert!(over.harm && over.care);
}
