//! The loop on a real bus, with services of its own on loopback.
use super::*;
use futures_util::{SinkExt, StreamExt};
use pai_bus::{
    Declaration,
    caller::Caller,
    service::{Client, Server},
};
use pai_msgs::{
    AgainHad, CallPause, Finished, HearingHeard, HearingItsName, HearingOpen, MicrophoneSound,
    PlayedEnd, ReadAgain, Somebody, StopHeard, TurnState, WorldMe, WorldPart,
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

mod asleep;
mod called_beside;
mod in_a_room;

/// Smart Turn isn't there: 600 ms of quiet end a line.
struct NoJudge;

/// It is, and says at each pause that they hardly sounded as if they had finished.
#[derive(Default)]
struct Hardly(Option<Token>);

impl Classifier for Hardly {
    fn submit(&mut self, token: Token, _: &[i16]) -> Submit {
        self.0 = Some(token);
        Submit::Accepted
    }
    fn poll(&mut self) -> Option<Outcome> {
        let token = self.0.take()?;
        let result = Ok(pai_turn_end_wire::Verdict {
            probability: 0.12,
            ..Default::default()
        });
        Some(Outcome {
            token,
            worker: 1,
            request: 1,
            result,
        })
    }
    fn availability(&self) -> Availability {
        Availability::Ready
    }
    fn cancel(&mut self) {
        self.0 = None;
    }
}

/// The room in which that one listens.
const HARDLY: &str = "hardly";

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

/// The byte a loud block of `mic2/over_voice` is made of; `mic2/audio`'s is 1.
const OVER_ITS_VOICE: u8 = 3;

/// A chair, twice: in pieces speech to text makes a word of each time, and in one piece none.
const A_CHAIR: u8 = 7;

/// The room's own reader has the lamp's name in this.
const ITS_NAME: u8 = 12;

/// Asked at a pause it is "words", as everything; left alone, speech to text settles it in the quiet as "ice cream".
const ICE_CREAM: u8 = 9;

/// The live reader never says what this was, at no pause and not at the end.
const NEVER_READ: u8 = 24;

/// "words" as everything, but asked at a pause it takes as long as the real one.
const TAKES_ITS_TIME: u8 = 23;

/// "words" as everything, but asked at a pause it answers only once more sound has come: by then the ear has heard a block more, and with it
/// what its judge had to say. The real one takes far longer than a block, and on a loaded machine this one overtook it.
const A_BLOCK_LATER: u8 = 25;

/// "words" as everything, and "Wait." where the sound is cut off in it, as the room's own reader makes one of half a "Hey Lamp".
const CUT_OFF: u8 = 13;

/// The word a loud block of this byte is part of, for voices that are told apart by their words: one each half second.
fn word_of(byte: u8) -> Option<&'static str> {
    match byte {
        called_beside::RADIO => Some("news"),
        called_beside::CALLER | called_beside::BOTH => Some("call"),
        called_beside::NOT_SAID => Some("news"),
        called_beside::HURT => Some("suicide"),
        called_beside::NAMES => Some("Lamp,"),
        in_a_room::SEVEN => Some("sev"),
        _ => None,
    }
}

/// Everything heard so far, while it may still change: with the time of each word, as Nova says it, or without, as Parakeet.
fn so_far(speech: &[u8], timed: bool) -> Option<String> {
    const WORD: usize = 16_000;
    let words = speech
        .chunks_exact(WORD)
        .enumerate()
        .filter_map(|(n, sound)| {
            let (from, to) = (n as f64 / 2.0, (n + 1) as f64 / 2.0);
            let word = word_of(sound[WORD / 2])?;
            Some(if timed {
                serde_json::json!({"word": word, "start": from + 0.05, "end": to - 0.05})
            } else {
                serde_json::json!({"word": word, "punctuated_word": word})
            })
        });
    let words: Vec<_> = words.collect();
    let said: Vec<&str> = words
        .iter()
        .filter_map(|word| word["word"].as_str())
        .collect();
    (!words.is_empty()).then(|| {
        serde_json::json!({
            "type": "Results", "is_final": false, "start": 0.0, "duration": speech.len() as f64 / 32_000.0,
            "channel": {"alternatives": [{"transcript": said.join(" "), "words": words}]},
        })
        .to_string()
    })
}

/// How many bytes of sound a request with a WAV file has.
fn spoken_in(request: &[u8]) -> usize {
    let at = request.windows(4).position(|four| four == b"data");
    at.and_then(|at| request.get(at + 4..at + 8))
        .map_or(0, |size| {
            u32::from_le_bytes(size.try_into().unwrap()) as usize
        })
}

/// What the live reading says of a sound, as the answer to a whole recording.
fn read_whole(said: &str) -> String {
    let said: serde_json::Value = serde_json::from_str(said).unwrap();
    let body = serde_json::json!({"results": {"channels": [said["channel"]]}}).to_string();
    let length = body.len();
    format!("HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}")
}

/// The same of what comes behind the first `from` bytes, `settled` or still open. A reader settles what it has listened to every few
/// seconds, and tells how far it is in between, also where it made no word of it (hear-m2 on #13038, 28 Dec: 23 to 27 times in 25 s).
fn part_of(all: &[u8], from: usize, settled: bool) -> String {
    let seconds = |bytes: usize| bytes as f64 / 32_000.0;
    let nothing = || {
        serde_json::json!({"type": "Results", "duration": seconds(all.len() - from),
            "channel": {"alternatives": [{"transcript": "", "words": []}]}})
    };
    let said = so_far(&all[from..], true).map(|said| serde_json::from_str(&said).unwrap());
    let mut said: serde_json::Value = said.unwrap_or_else(nothing);
    (said["is_final"], said["start"]) = (settled.into(), seconds(from).into());
    let words = said["channel"]["alternatives"][0]["words"].as_array_mut();
    for word in words.into_iter().flatten() {
        // Heard for a second more, a word can become another in the same place.
        if word["word"] == "sev"
            && all.len() as f64 / 32_000.0 > seconds(from) + word["end"].as_f64().unwrap() + 0.45
        {
            word["word"] = "seven".into();
        }
        for at in ["start", "end"] {
            word[at] = (word[at].as_f64().unwrap() + seconds(from)).into();
        }
    }
    said.to_string()
}

/// The language a request asks for.
fn language_of(asked: &str) -> String {
    let language = asked.split("language=").nth(1).unwrap_or_default();
    language
        .chars()
        .take_while(|one| one.is_alphabetic())
        .collect()
}

/// Speech to text that hears each piece as "words", and as "words over its voice" when all of it is from `mic2/over_voice`.
/// Each connection is told by its language: to `opened` one of the room's own reader, to `better` one of the better.
async fn hearing(
    listener: TcpListener,
    opened: mpsc::UnboundedSender<String>,
    better: mpsc::UnboundedSender<String>,
    slow: bool,
) {
    // The one that breaks off at `BREAKS_OFF`, and the one more it is read by at once: what comes of a reader that stays broken.
    let times = Arc::new(Mutex::new(0));
    while let Ok((socket, _)) = listener.accept().await {
        let (opened, better, broke) = (opened.clone(), better.clone(), times.clone());
        tokio::spawn(async move {
            let (mut language, mut timed) = (String::new(), false);
            // The refusal it never gives is the library's own type.
            #[allow(clippy::result_large_err)]
            let asked = |request: &Request, answer: Response| {
                language = language_of(&request.uri().to_string());
                timed = request.uri().path() == "/called";
                Ok(answer)
            };
            let Ok(mut socket) = tokio_tungstenite::accept_hdr_async(socket, asked).await else {
                return;
            };
            let _ = if timed { better } else { opened }.send(language);
            let (mut samples, mut from) = (0_u32, 0.0);
            let mut speech = Vec::new();
            let mut all = Vec::new();
            let mut quiet = 0;
            let mut read_by = tokio::time::Instant::now();
            let mut settled = 0;
            let mut held = None;
            while let Some(Ok(frame)) = socket.next().await {
                match frame {
                    Frame::Binary(sound) => {
                        if slow && timed {
                            read_by = in_a_room::reads_live(read_by, sound.len()).await;
                        }
                        // As Parakeet does: 0.12 s of each message, and the rest is dropped.
                        let kept = &sound[..sound.len().min(3_840)];
                        if timed && kept.contains(&called_beside::BREAKS_OFF) && {
                            let mut times = broke.lock().unwrap();
                            *times += 1;
                            *times <= 2
                        } {
                            return;
                        }
                        samples += kept.len() as u32 / 2;
                        let words = all.len() / 16_000;
                        all.extend_from_slice(kept);
                        let said = if slow && timed {
                            let from = settled;
                            let through = all.len() - from >= 3 * 32_000;
                            settled = if through { all.len() } else { from };
                            Some(part_of(&all, from, through))
                        } else {
                            so_far(&all, timed)
                        };
                        if all.len() / 16_000 > words
                            && let Some(said) = said
                        {
                            let _ = socket.send(Frame::text(said)).await;
                        }
                        speech.extend(kept.iter().copied().filter(|byte| *byte != 0));
                        let before = quiet;
                        quiet = if kept.iter().all(|byte| *byte == 0) {
                            quiet + kept.len()
                        } else {
                            0
                        };
                        // 0.7 s after the last of it.
                        if before < 22_400 && quiet >= 22_400 && all.contains(&ICE_CREAM) {
                            let settled = serde_json::json!({
                                "type": "Results", "is_final": true, "start": 0.0,
                                "duration": f64::from(samples) / 16_000.0,
                                "channel": {"alternatives": [{"transcript": "ice cream"}]},
                            });
                            let _ = socket.send(Frame::text(settled.to_string())).await;
                        }
                        if all.len() / 16_000 > words && all.contains(&A_CHAIR) {
                            let nothing = serde_json::json!({
                                "type": "Results", "is_final": false, "start": 0.0,
                                "duration": f64::from(samples) / 16_000.0,
                                "channel": {"alternatives": [{"transcript": ""}]},
                            });
                            let _ = socket.send(Frame::text(nothing.to_string())).await;
                        }
                        if let Some(answer) = held.take() {
                            let _ = socket.send(answer).await;
                        }
                    }
                    Frame::Text(text) if text.contains("Finalize") => {
                        if speech.contains(&NEVER_READ) {
                            continue;
                        }
                        if speech.contains(&TAKES_ITS_TIME) {
                            tokio::time::sleep(Duration::from_millis(150)).await;
                        }
                        let to = f64::from(samples) / 16_000.0;
                        // With the 300 ms before it and the pause after it, a knock is shorter.
                        let all_from = |one: u8| speech.iter().all(|byte| *byte == one);
                        let words = match to - from > 0.6 {
                            true if all.ends_with(&[CUT_OFF]) => "Wait.",
                            true if all_from(OVER_ITS_VOICE) => "words over its voice",
                            true if all_from(A_CHAIR) && to - from > 3.0 => "",
                            true if all_from(ITS_NAME) => "Hey Lamp, what now?",
                            true => "words",
                            false => "",
                        };
                        let later = speech.contains(&A_BLOCK_LATER);
                        speech.clear();
                        let result = serde_json::json!({
                            "type": "Results", "is_final": true, "from_finalize": true,
                            "start": from, "duration": to - from,
                            "channel": {"alternatives": [{"transcript": words}]},
                        });
                        from = to;
                        let answer = Frame::text(result.to_string());
                        if later {
                            held = Some(answer);
                        } else {
                            let _ = socket.send(answer).await;
                        }
                    }
                    _ => {}
                }
            }
        });
    }
}

/// Reads a whole recording: as the same words, and more of them when it is longer than two seconds. Told that it is Vietnamese, it
/// has other words and is surer of them.
async fn reading(listener: TcpListener, asked: mpsc::UnboundedSender<(usize, String)>, slow: bool) {
    let answer = |words: &str, sure: f64| {
        let body = format!(
            r#"{{"results":{{"channels":[{{"alternatives":[{{"transcript":"{words}","words":[{{"word":"{words}","confidence":{sure}}}]}}]}}]}}}}"#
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
                let language = language_of(&text);
                let _ = asked.send((got.len(), language.clone()));
                if slow {
                    in_a_room::reads_whole(got.len()).await;
                }
                let longer = got.len() > 2 * 32_000 + 1_000;
                let words = if longer {
                    "better words and more"
                } else {
                    "better words"
                };
                // Voices that are told apart by their words have a time for each, as live.
                let speech = &got[got.len() - spoken_in(&got)..];
                let answer = match (language.as_str(), so_far(speech, true)) {
                    ("vi", _) => answer("mấy giờ rồi", 0.9),
                    (_, Some(said)) => read_whole(&said),
                    // Of talk that it can't write it has no word either.
                    (_, None) if speech.contains(&in_a_room::UNREAD) => answer("", 0.5),
                    (_, None) => answer(words, 0.5),
                };
                let _ = socket.write_all(answer.as_bytes()).await;
                break;
            }
        }
    }
}

struct Room {
    name: String,
    root: PathBuf,
    runtime: tokio::runtime::Runtime,
    stop: Arc<AtomicBool>,
    ear: Option<thread::JoinHandle<()>>,
    /// The gate's word, open or shut, and who says it; none: the gate is gone.
    senses: Arc<Mutex<Gate>>,
    sound: Publisher,
    /// Who speaks: what a loud block is made of.
    voice: u8,
    /// Microphone 2 where a person over the lamp's voice is kept, while it is there, and its count.
    over_voice: Option<(Publisher, u64)>,
    /// When the next sound is heard, for a test that goes by it: sent faster than it is said, it would all be now.
    clock: Option<u64>,
    verdicts: Publisher,
    pauses: Publisher,
    lines: Subscriber,
    turns: Subscriber,
    /// The language of each connection.
    opened: mpsc::UnboundedReceiver<String>,
    better: mpsc::UnboundedReceiver<String>,
    /// How much each second reading was sent, and its language.
    asked: mpsc::UnboundedReceiver<(usize, String)>,
    sequence: u64,
}

struct Gate {
    says: Publisher,
    /// None: it isn't there.
    open: Option<bool>,
    asleep: bool,
    /// Something like its name opened the ears of a sleeping lamp.
    by_its_name: bool,
}

/// The gate says its word, if it is there.
fn gate(senses: &Mutex<Gate>) {
    let Gate {
        says,
        open,
        asleep,
        by_its_name,
    } = &mut *senses.lock().unwrap();
    if let Some(open) = *open {
        let name = *asleep && !open;
        let why = if name {
            GateSenses::PUT_TO_SLEEP
        } else {
            "muted"
        };
        let word = GateSenses {
            open,
            why: match open {
                false => Some(why.to_owned()),
                true => by_its_name.then(|| GateSenses::LIKE_ITS_NAME.to_owned()),
            },
            name,
        };
        says.publish_json(monotonic_us(), &word).unwrap();
    }
}

impl Room {
    /// The journal's lines of `line`, after it has had time to be written.
    fn journal(&self, line: &str) -> Vec<String> {
        thread::sleep(Duration::from_millis(100));
        let name = self.name.clone();
        let written = crate::line::WRITTEN.lock().unwrap();
        let of = format!("line {line}: ");
        (written.iter())
            .filter(|(by, one)| *by == name && one.starts_with(&of))
            .map(|(_, one)| one[of.len()..].to_owned())
            .collect()
    }

    fn new(name: &str) -> Self {
        Self::on(name, FOR_THE_LAMP)
    }

    fn on(name: &str, topics: Topics) -> Self {
        Self::with(name, topics, None, false)
    }

    /// `slow`: speech to text takes as long as the real one ([`in_a_room`]).
    fn with_readers(name: &str, topics: Topics, slow: bool) -> Self {
        Self::with(name, topics, None, slow)
    }

    /// In a home where `also` is spoken too.
    fn with(name: &str, topics: Topics, also: Option<&str>, slow: bool) -> Self {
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
        let (opens_better, better) = mpsc::unbounded_channel();
        runtime.spawn(hearing(listener, opens, opens_better, slow));
        let reads = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let read_at = reads.local_addr().unwrap();
        let (asks, asked) = mpsc::unbounded_channel();
        runtime.spawn(reading(reads, asks, slow));
        let service = |address: String| Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: Vec::new(),
            path: "listen",
            near: Default::default(),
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
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-name.service".into()),
        };
        let (slept, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        let allowed = &[Writer::new("pai-name.service", "root")];
        let slept = Server::bind_private_for_test(&bus, slept, of, "hear", allowed, caller);
        let services = Services {
            asleep: Asleep::new(slept.unwrap()),
            also: also.map(str::to_owned),
            door: Door::new(door.unwrap()),
            live: service(format!("ws://{at}/listen")),
            by: HeardBy::Parakeet,
            talk: Some(service(format!("ws://{at}/called"))),
            whole: service(format!("http://{read_at}/listen")),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let lines = bus.subscribe(topics.line, "test").unwrap();
        let turns = bus.subscribe(topics.turn, "test").unwrap();
        let ear = {
            let (bus, stop, handle) = (bus.clone(), stop.clone(), runtime.handle().clone());
            let judge: Box<dyn Classifier> = match name {
                HARDLY => Box::<Hardly>::default(),
                _ => Box::new(NoJudge),
            };
            let turn = Turn::new(judge, crate::speech::Speech::older());
            thread::Builder::new()
                // What it writes in the journal is found by it ([`Room::journal`]).
                .name(name.to_owned())
                .spawn(move || {
                    serve(&bus, topics, "run".into(), services, turn, &handle, &stop).unwrap();
                })
                .unwrap()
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
        let senses = Arc::new(Mutex::new(Gate {
            says: senses,
            open: None,
            asleep: false,
            by_its_name: false,
        }));
        // It says its word again and again, as the real one does: it lapses.
        let (word, over) = (senses.clone(), stop.clone());
        thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                gate(&word);
                thread::sleep(GateSenses::LASTS / 5);
            }
        });
        Self {
            name: name.to_owned(),
            senses,
            sound: says(SOUND, Audio::declaration()),
            voice: 1,
            over_voice: None,
            clock: None,
            verdicts: says(CallVerdict::TOPIC, CallVerdict::declaration()),
            pauses: says(CallPause::TOPIC, CallPause::declaration()),
            root,
            runtime,
            stop,
            ear: Some(ear),
            lines,
            turns,
            opened,
            better,
            asked,
            sequence: 0,
        }
    }

    fn senses(&mut self, open: bool) {
        self.senses.lock().unwrap().open = Some(open);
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
            if let Some((over_voice, count)) = &mut self.over_voice {
                let audio = Audio {
                    sequence: *count,
                    ..header.audio.clone()
                };
                *count += 1;
                let block = audio.block(&[OVER_ITS_VOICE; 640]).unwrap();
                let at_us = heard_us.expect("both say the same time");
                while (over_voice.publish_bytes(at_us, Audio::ENCODING, &block))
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
    /// Its words so far seem to be for the lamp, or don't any more.
    fn seems(&mut self, line: &str, so: bool) {
        let verdict: CallVerdict = serde_json::from_value(serde_json::json!({
            "line": line, "called": {"open": false}, "waited_ms": 1, "at_us": 1, "settled": false, "seems_for_it": so,
        }))
        .unwrap();
        self.verdicts
            .publish_json(monotonic_us(), &verdict)
            .unwrap();
    }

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
    room.turn_is(TurnState::Pausing, Some(true));
    room.hears(400, false);
    let over = room.over();
    assert_eq!(over.line, "run-line-1");
    assert!(over.words.is_some() && !over.called.open);
    assert_eq!(over.sound.unwrap().heard_by, Some(HeardBy::Parakeet));
    room.turn_is(TurnState::Ended, Some(true));
    let journal = room.journal(&over.line);
    let [one] = &journal[..] else {
        panic!("{journal:?}");
    };
    assert!(one.starts_with("read live by parakeet, "), "{one}");
    // The next line had its connection before it began.
    room.opens();
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().line, "run-line-2");
}

/// The judge says "in the middle" of two words that only the pieces of the line have. In one piece it has none, and that reading
/// has listened as far, so nobody waits for the rest: the line is over as it sounded, with no words. Of somebody whose words
/// are there in one piece too, a "middle" holds the line as ever (the lamp, 27 Dec, 17:56:03: thirteen times in seven seconds).
/// So it does in a line that is called, before the "middle" or after it: its words are the whole reading's (Hear 2, 27 Dec).
#[test]
fn a_line_without_a_word_in_one_piece_is_not_held_by_the_judge() {
    for (name, chair, called) in [
        ("chair", true, None),
        ("speech", false, None),
        ("called", true, Some(false)),
        ("called-late", true, Some(true)),
    ] {
        let mut room = Room::new(name);
        let bus = Bus::new(&room.root).unwrap();
        let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
        room.senses(true);
        room.voice = if chair {
            A_CHAIR
        } else {
            called_beside::CALLER
        };
        // The lines of a talk are heard in one piece too.
        let declared = WorldState::declaration();
        let mut world = (bus.publisher_declared(WorldState::TOPIC, &declared, "world")).unwrap();
        let talk = serde_json::json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": true,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
        });
        world.publish_json(monotonic_us(), &talk).unwrap();
        thread::sleep(Duration::from_millis(300));
        for pause in 0..2 {
            room.hears(1_000, true);
            // Called after the "middle", it is still short of where the quiet alone would end it.
            let late = pause == 1 && called == Some(true);
            room.hears(if late { 300 } else { 1_000 }, false);
            let line = loop {
                let line = room.line().expect("the words at the pause");
                assert!(!line.r#final, "{name}: {line:?}");
                if line.until_us.is_some() {
                    break line;
                }
            };
            assert!(line.words.is_some());
            if pause == 1 && called == Some(false) {
                room.called(&line.line);
                thread::sleep(Duration::from_millis(50));
            }
            let answer = serde_json::json!({"line": line.line, "until_us": line.until_us,
                "finished": "no", "at_us": monotonic_us()});
            room.pauses.publish_json(monotonic_us(), &answer).unwrap();
            thread::sleep(Duration::from_millis(50));
            if late {
                room.called(&line.line);
                thread::sleep(Duration::from_millis(50));
            }
        }
        // Whoever waits for them to finish is told as well, in this very pause and not only at the end: an answer stood
        // still for a chair. Not of a called line, whose words are those of its whole reading: said before the call, it
        // is taken back.
        let by = Instant::now() + Duration::from_millis(500);
        let mut words = None;
        while Instant::now() < by {
            if let Ok(Some(message)) = room.turns.recv(Duration::from_millis(20)) {
                let turn = message.parse::<HearingTurn>().unwrap();
                if turn.state == TurnState::Pausing {
                    words = turn.words;
                }
            }
        }
        assert_eq!(words, Some(!chair || called.is_some()), "{name}");
        room.hears(1_000, false);
        // A called line comes once more with its better words while it is open.
        let last = std::iter::from_fn(|| room.lines.recv(Duration::from_millis(600)).unwrap())
            .map(|message| message.parse::<HearingLine>().unwrap())
            .find(|line| line.r#final);
        assert_eq!(
            last.is_some(),
            chair && called.is_none(),
            "{name}: {last:?}"
        );
        if let Some(line) = last {
            assert!(line.r#final && line.words.is_none(), "{line:?}");
        }
    }
}

/// In one piece the line has other words than its pieces. They will be its words, so whoever judges the pause has them
/// while it lasts, though nobody called the line (contract 0.516).
#[test]
fn the_words_the_line_will_have_are_told_at_its_pause() {
    let mut room = Room::new("one-piece");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    room.senses(true);
    room.voice = ICE_CREAM;
    let declared = WorldState::declaration();
    let mut world = (bus.publisher_declared(WorldState::TOPIC, &declared, "world")).unwrap();
    let talk = serde_json::json!({
        "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
        "talking_to": "unknown", "voices_recent": 0, "conversation_open": true,
        "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
        "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
    });
    world.publish_json(monotonic_us(), &talk).unwrap();
    thread::sleep(Duration::from_millis(300));
    let at_a_pause = |room: &mut Room, again: Option<ReadAgain>| loop {
        let line = room.line().expect("the words at the pause");
        assert!(!line.r#final, "{line:?}");
        if line.until_us.is_some() && line.again == again {
            break line;
        }
    };
    for pause in 0..2 {
        room.hears(1_000, true);
        room.hears(1_000, false);
        let line = at_a_pause(&mut room, None);
        let answer = serde_json::json!({"line": line.line, "until_us": line.until_us,
            "finished": "no", "at_us": monotonic_us()});
        room.pauses.publish_json(monotonic_us(), &answer).unwrap();
        thread::sleep(Duration::from_millis(50));
        if pause == 1 {
            let better = at_a_pause(&mut room, Some(ReadAgain::Better));
            assert_eq!(better.until_us, line.until_us);
            assert_ne!(better.words, line.words);
            assert_eq!(better.words.as_deref(), Some("ice cream ice cream"));
            assert!(!better.called.open);
        }
    }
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
            theirs: None,
            to_others: None,
            others_follow: false,
            leaves: None,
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
    let mut another = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    drop(judge);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(room.over_in_quiet().line, "run-line-2");

    // A knock has no words to ask about.
    room.hears(100, true);
    room.hears(300, false);
    room.turn_is(TurnState::Pausing, Some(false));
    room.hears(700, false);
    let knock = room.over_in_quiet();
    assert_eq!((knock.line.as_str(), knock.words), ("run-line-3", None));

    // A judge that says it is asking is waited for. Then it hangs, and says neither: over without it.
    room.hears(1_000, true);
    room.hears(1_000, false);
    let asked = paused(&mut room);
    assert_eq!(asked.line, "run-line-4");
    for _ in 0..3 {
        // It reads on, or it would count as gone.
        while another.recv(Duration::ZERO).unwrap().is_some() {}
        // Its word is good for 1.5 s of sound, and the sound here comes faster than it is said.
        says(&mut room, &asked, Finished::Asked);
        room.hears(500, false);
        nothing(&mut room);
    }
    room.hears(2_000, false);
    assert_eq!(room.over().line, "run-line-4");
    // Over by its quiet, and not because the gate's word had lapsed: it hears on.
    room.hears(1_000, true);
    assert_eq!(room.line().unwrap().line, "run-line-5");
}

/// In a talk the first half of a sentence seems to be for another person. The mind says so, and in the same message that they are waited for
/// (contract 0.389): the line stays open, and is one line in the end.
#[test]
fn half_a_sentence_that_seems_for_a_person_stays_open() {
    let mut room = Room::new("half");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    room.senses(true);
    let paused = |room: &mut Room| loop {
        let line = room.line().expect("the words at the pause");
        assert!(!line.r#final, "over at {:?}", line.until_us);
        if line.until_us.is_some() {
            return line;
        }
    };
    let says = |room: &mut Room, line: &HearingLine, to_others, finished| {
        let answer = CallPause {
            theirs: None,
            to_others,
            others_follow: false,
            leaves: None,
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
    let half = paused(&mut room);
    says(&mut room, &half, None, Finished::Asked);
    // Whose it is comes first, and only then that they haven't finished.
    says(&mut room, &half, Some(true), Finished::Asked);
    room.hears(1_000, false);
    says(&mut room, &half, None, Finished::No);
    room.hears(3_000, false);
    // The rest.
    room.hears(1_000, true);
    room.hears(1_000, false);
    let whole = paused(&mut room);
    assert_eq!(whole.line, half.line);
    says(&mut room, &whole, Some(false), Finished::Yes);
    assert_eq!(room.over_in_quiet().words.as_deref(), Some("words words"));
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
    // Told at the pause it was read from, once, for the same moment as the first words there.
    let (mut paused, mut better) = (Vec::new(), Vec::new());
    while let Some(message) = room.lines.recv(Duration::from_millis(200)).unwrap() {
        let line: HearingLine = message.parse().unwrap();
        assert_eq!(line.check(), Ok(()));
        assert!(!line.r#final, "it isn't over yet");
        match line.again {
            None => paused.extend(line.until_us),
            Some(again) => {
                assert_eq!(again, ReadAgain::Better);
                assert_eq!(line.sound.as_ref().unwrap().heard_by, Some(HeardBy::Nova));
                better.push((line.until_us.unwrap(), line.words.unwrap()));
            }
        }
    }
    let (last_us, words) = better.last().expect("the better words at the pause");
    assert_eq!(words, "better words and more");
    assert!(better.len() <= 2, "each reading once");
    // With nobody there to ask, the first words aren't told at a pause: these are.
    assert!(paused.is_empty() || paused.last() == Some(last_us));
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
    assert_eq!(room.journal(&over.line), ["shut before it was read"]);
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

/// The lines of a talk are heard by the better reader from their first sound: nothing is read again, whoever calls them. Once
/// nobody says any more that it is open, the room's reader hears the next one.
#[test]
fn a_talks_lines_are_heard_by_the_better_reader() {
    let mut room = Room::new("talk");
    let bus = Bus::new(&room.root).unwrap();
    let mut world = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
        .unwrap();
    room.senses(true);
    for (open, by) in [
        (false, HeardBy::Parakeet),
        (true, HeardBy::Nova),
        (false, HeardBy::Parakeet),
    ] {
        let state = serde_json::json!({
            "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": open,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
        });
        world.publish_json(monotonic_us(), &state).unwrap();
        thread::sleep(Duration::from_millis(300));
        room.hears(1_000, true);
        room.hears(700, false);
        let line = room.over();
        assert_eq!(line.sound.as_ref().unwrap().heard_by, Some(by), "{open}");
        assert!(line.words.is_some());
        room.called(&line.line);
        if by == HeardBy::Nova {
            thread::sleep(Duration::from_millis(300));
            assert!(room.asked.try_recv().is_err(), "nothing is read again");
        } else {
            assert_eq!(room.over().again, Some(ReadAgain::Coming));
            let better = room.over();
            assert_eq!(better.again, Some(ReadAgain::Better));
            let had = CallVerdict {
                again: Some(AgainHad::Had),
                ..room.called(&line.line)
            };
            room.verdicts.publish_json(monotonic_us(), &had).unwrap();
            thread::sleep(Duration::from_millis(300));
            while room.lines.recv(Duration::ZERO).unwrap().is_some() {}
            while room.asked.try_recv().is_ok() {}
        }
    }
}

/// The mind can't tell from the first words before the pause, or only a sound like the name was heard: called in its pause, the
/// line is read again there and then, and its better words are told while they still pause. Not once it is over.
#[test]
fn a_line_called_in_its_pause_has_its_better_words_there() {
    for (at, named) in [("late", false), ("held", true)] {
        let mut room = Room::new(at);
        let bus = Bus::new(&room.root).unwrap();
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        room.senses(true);
        room.hears(500, true);
        let line = room.line().unwrap().line;
        room.hears(500, true);
        room.hears(300, false);
        if named {
            // Told only now, though it was heard before the pause.
            let weak = serde_json::json!({"hearing": 1, "score": 0.6, "ago_ms": 300});
            names.publish_json(monotonic_us(), &weak).unwrap();
            let next =
                async { tokio::time::timeout(Duration::from_secs(3), room.asked.recv()).await };
            assert!(room.runtime.block_on(next).expect("read ahead").is_some());
        }
        while let Some(message) = room.lines.recv(Duration::from_millis(200)).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            assert!(line.again.is_none(), "nobody called it yet");
        }
        let called = serde_json::json!({"line": line, "called": {"open": true, "why": "name"}, "waited_ms": 1,
            "at_us": monotonic_us(), "settled": false});
        room.verdicts.publish_json(monotonic_us(), &called).unwrap();
        // The first words may be told once more before them.
        let better = loop {
            let line = room.line().expect("the better words in the pause");
            if line.again.is_some() {
                break line;
            }
        };
        assert_eq!(
            (better.again, better.words.as_deref(), better.r#final),
            (Some(ReadAgain::Better), Some("better words"), false)
        );
        room.hears(1_000, false);
        assert_eq!(room.over().again, Some(ReadAgain::Coming));
        assert_eq!(room.over().words.as_deref(), Some("better words"));
        while room.asked.try_recv().is_ok() {
            assert!(!named, "read a second time");
        }
    }
}

/// Something like the lamp's name, far under the bar: the better reading begins at the pause and is told to nobody while
/// nothing calls the line. As the line is over it is said that one comes, and it does, for whoever judges whose line it is. With
/// nobody there who judges, only a call brings it. It is read once.
#[test]
fn a_weak_hearing_of_the_name_begins_the_better_reading_and_calls_nothing() {
    for judged in [false, true] {
        weakly_named(judged);
    }
}

fn weakly_named(judged: bool) {
    let mut room = Room::new(if judged { "weak-judged" } else { "weak" });
    let bus = Bus::new(&room.root).unwrap();
    let _judge = judged.then(|| bus.subscribe(HearingLine::TOPIC, "call").unwrap());
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .unwrap();
    room.senses(true);
    room.hears(500, true);
    let line = room.line().unwrap().line;
    let weak = serde_json::json!({"hearing": 1, "score": 0.4, "ago_ms": 100});
    names.publish_json(monotonic_us(), &weak).unwrap();
    thread::sleep(Duration::from_millis(100));
    room.hears(500, true);
    room.hears(300, false);
    let next = async { tokio::time::timeout(Duration::from_secs(3), room.asked.recv()).await };
    assert!(room.runtime.block_on(next).expect("read ahead").is_some());
    while let Some(message) = room.lines.recv(Duration::from_millis(200)).unwrap() {
        let line: HearingLine = message.parse().unwrap();
        assert!(line.again.is_none(), "nobody called it");
    }
    room.hears(1_000, false);
    if !judged {
        let first = room.over();
        assert_eq!((first.line.as_str(), first.again), (line.as_str(), None));
        room.called(&line);
    }
    let coming = room.over();
    assert_eq!((coming.line, coming.again), (line, Some(ReadAgain::Coming)));
    assert_eq!(room.over().again, Some(ReadAgain::Better));
    assert!(room.asked.try_recv().is_err(), "read a second time");
}

/// While they still speak their words seem to be for the lamp: the better reading begins at the pause, is told to nobody, and is there
/// once the line is called, read once. Said again without it, as the line is somebody else's, it ends as any other: nothing comes.
#[test]
fn a_line_that_seems_to_be_for_the_lamp_begins_the_better_reading_and_is_called_by_nothing() {
    for (name, ours) in [("seems", true), ("seems-not", false)] {
        let mut room = Room::new(name);
        let bus = Bus::new(&room.root).unwrap();
        let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
        room.senses(true);
        room.hears(500, true);
        let line = room.line().unwrap().line;
        room.seems(&line, true);
        if !ours {
            room.seems(&line, false);
        }
        thread::sleep(Duration::from_millis(100));
        room.hears(500, true);
        room.hears(300, false);
        // Long enough for a reading here to begin, and too short for the line to be over.
        let wait = Duration::from_millis(if ours { 2_000 } else { 300 });
        let next = async { tokio::time::timeout(wait, room.asked.recv()).await };
        let read = room.runtime.block_on(next).ok().flatten().is_some();
        assert_eq!(read, ours, "{name}");
        while let Some(message) = room.lines.recv(Duration::from_millis(200)).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            assert!(line.again.is_none(), "nobody called it");
        }
        room.hears(1_000, false);
        let over = room.over();
        assert_eq!(over.line, line);
        assert_eq!(over.again, ours.then_some(ReadAgain::Coming), "{name}");
        if ours {
            room.called(&line);
            assert_eq!(room.over().again, Some(ReadAgain::Better));
            assert!(room.asked.try_recv().is_err(), "read a second time");
        }
    }
}

/// How loud the room was while they spoke goes with the line, over the room's own quiet. With the lamp's voice in it, or before
/// the ears know what quiet is, it isn't known.
#[test]
fn a_line_says_how_loud_it_was_over_the_room() {
    let mut room = Room::new("loud");
    let bus = Bus::new(&room.root).unwrap();
    let mut ears = bus
        .publisher_declared(RoomSound::TOPIC, &RoomSound::declaration(), "ears")
        .unwrap();
    room.clock = Some(monotonic_us());
    room.senses(true);
    for (floor_db, own_voice, over_db) in [
        (Some(-82.0), false, Some(49)),
        (Some(-82.0), true, None),
        (None, false, None),
    ] {
        room.hears(500, true);
        let level = RoomSound {
            level_db: -33.0,
            floor_db,
            own_voice,
        };
        ears.publish_json(room.clock.unwrap(), &level).unwrap();
        thread::sleep(Duration::from_millis(100));
        room.hears(500, true);
        room.hears(700, false);
        let line = room.over();
        assert_eq!(line.sound.unwrap().over_room_db, over_db, "{level:?}");
    }
}

/// The owner chooses a language while the lamp runs: the next line is heard in it, though a connection stood ready in
/// the language before. The room's own reader can't read any but English, so there the better one hears the room as well, and the other
/// isn't asked at all. With none chosen, or English, all is as the settings file has it.
#[test]
fn lines_are_heard_in_the_language_the_owner_chose_by_a_reader_that_can() {
    let mut room = Room::new("language");
    let bus = Bus::new(&room.root).unwrap();
    let mut setup = bus
        .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
        .unwrap();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .unwrap();
    room.clock = Some(monotonic_us());
    room.senses(true);
    let others = SetupLanguage::CODES
        .into_iter()
        .filter(|code| *code != "en");
    for code in others.chain(["en"]) {
        let set = SetupLanguage::of_text(Some(code));
        setup.publish_json(monotonic_us(), &set).unwrap();
        // What stood ready before is let go of, and the next one opens.
        thread::sleep(Duration::from_millis(300));
        while room.opened.try_recv().is_ok() {}
        let mut better = String::new();
        while let Ok(language) = room.better.try_recv() {
            better = language;
        }
        let begins_us = room.clock.unwrap();
        room.hears(1_000, true);
        // Its sound is there before its name is told.
        thread::sleep(Duration::from_millis(200));
        // Something like its name opens the line. That piece is read by the room's reader where it can, and by nobody where it can't.
        let now_us = room.clock.unwrap();
        let name = NameHeard {
            hearing: begins_us + 500_000,
            score: 0.6,
            ago_ms: u32::try_from((now_us - begins_us - 500_000) / 1_000).unwrap(),
            rising: false,
            greeted: None,
        };
        names.publish_json(now_us, &name).unwrap();
        thread::sleep(Duration::from_millis(300));
        room.hears(700, false);
        let line = room.over();
        let by = line.sound.unwrap().heard_by;
        assert_eq!(line.words.as_deref(), Some("words"), "{code}");
        if code == "en" {
            assert_eq!(by, Some(HeardBy::Parakeet));
            // For the piece, and for the next line.
            assert_eq!([(); 2].map(|()| room.opens()), ["en", "en"]);
        } else {
            assert_eq!((by, better.as_str()), (Some(HeardBy::Nova), code));
            assert!(room.opened.try_recv().is_err(), "{code}: asked, and can't");
        }
    }
}

/// A home with two languages: a called line is read again in both, the surer one's words are its words, and the other's go along
/// for whoever judges it. A line that nobody calls is read once, as in every home.
#[test]
fn a_called_line_is_read_in_both_languages_of_a_home() {
    let mut room = Room::with("two", FOR_THE_LAMP, Some("vi"), false);
    room.senses(true);
    room.hears(1_000, true);
    room.hears(700, false);
    let line = room.over();
    assert_eq!((&line.language, &line.other_reading), (&None, &None));
    assert!(room.asked.try_recv().is_err(), "nobody called it");
    room.called(&line.line);
    assert_eq!(room.over().again, Some(ReadAgain::Coming));
    let better = room.over();
    assert_eq!(better.check(), Ok(()));
    assert_eq!(
        (better.words.as_deref(), better.language.as_deref()),
        (Some("mấy giờ rồi"), Some("vi"))
    );
    let other = better.other_reading.expect("what the English one had");
    assert_eq!(
        (other.language.as_str(), other.words.as_str()),
        ("en", "better words")
    );
    let mut asked = [
        room.asked.try_recv().unwrap().1,
        room.asked.try_recv().unwrap().1,
    ];
    asked.sort();
    assert_eq!(asked, ["en", "vi"]);
    assert!(room.asked.try_recv().is_err(), "each once");
}

#[test]
fn a_gate_that_says_nothing_any_more_is_shut() {
    let mut room = Room::new("gone");
    room.senses(true);
    room.hears(1_000, true);
    assert!(!room.line().unwrap().r#final);
    room.senses.lock().unwrap().open = None;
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

/// Over the lamp's voice `mic2/audio` says that somebody speaks and `mic2/over_voice` what they say, from the line's first
/// sound on. Where a block of it is lost, the other stands in. It begins no line, and out of the quiet it is read there too.
#[test]
fn what_is_said_over_the_lamps_voice_is_read_where_the_person_is_kept() {
    let mut room = Room::new("over");
    let bus = Bus::new(&room.root).unwrap();
    let says =
        |topic, declared: Declaration| bus.publisher_declared(topic, &declared, "test").unwrap();
    room.over_voice = Some((says(Audio::OVER_VOICE_TOPIC, Audio::declaration()), 0));
    room.clock = Some(monotonic_us());
    room.senses(true);
    let mut played = says(SpeakerPlayed::TOPIC, SpeakerPlayed::declaration());
    let mut sounds = |room: &Room| {
        let now = room.clock.unwrap();
        let sounds = SpeakerPlayed {
            of: Some("say-1".into()),
            from: 0,
            to: 48_000,
            start_us: now,
            end_us: now + 2_000_000,
            level: 0.5,
            coming: Vec::new(),
            ended: None,
        };
        played.publish_json(monotonic_us(), &sounds).unwrap();
        thread::sleep(Duration::from_millis(50));
    };
    sounds(&room);
    room.hears(3_000, false);
    let line = room.lines.recv(Duration::from_millis(200)).unwrap();
    assert!(line.is_none(), "it is loud there, and nobody speaks");

    sounds(&room);
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().words.as_deref(), Some("words over its voice"));

    sounds(&room);
    room.hears(500, true);
    let kept = room.over_voice.take();
    room.hears(500, true);
    room.over_voice = kept;
    room.hears(700, false);
    assert_eq!(room.over().words.as_deref(), Some("words"), "of both");

    room.hears(2_000, false);
    room.hears(1_000, true);
    room.hears(700, false);
    assert_eq!(room.over().words.as_deref(), Some("words over its voice"));
}

/// Whoever judges whether they have finished is told how it sounded, with the words at the pause. The line itself goes without:
/// then it is over anyhow. Where nobody listens to that, nothing is said of it.
#[test]
fn how_they_sounded_goes_with_the_words_at_a_pause() {
    for (name, sounded) in [(HARDLY, Some(12)), ("nobody-says", None)] {
        let mut room = Room::new(name);
        let bus = Bus::new(&room.root).unwrap();
        let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
        room.voice = A_BLOCK_LATER;
        room.senses(true);
        room.hears(1_000, true);
        // The pause and a little more. Then a block at a time until its words are there: a loaded machine would else have the line over first.
        room.hears(240, false);
        let line = loop {
            let Some(line) = room.lines.recv(Duration::from_millis(200)).unwrap() else {
                room.hears(20, false);
                continue;
            };
            let line: HearingLine = line.parse().unwrap();
            assert!(!line.r#final, "over before its words");
            if line.until_us.is_some() {
                break line;
            }
        };
        assert_eq!(line.check(), Ok(()));
        assert_eq!(line.sound.unwrap().finished, sounded, "{name}");
        assert_eq!(room.over_in_quiet().sound.unwrap().finished, None, "{name}");
    }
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

/// By a short word somebody was taken for a voice that is known. They speak on, and by all of it they are like nobody's: then the line has
/// no number, and not the guess from before.
#[test]
fn a_guess_by_a_short_word_goes_when_more_of_it_is_like_nobodys() {
    let mut room = Room::new("whose-short");
    let bus = Bus::new(&room.root).unwrap();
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
            let short =
                request.attachment(1 << 20).unwrap().unwrap().len() / 2 < WhoseVoice::LEAST_SAMPLES;
            let answer = if short {
                serde_json::json!({"voice": 77, "sure": 80})
            } else {
                serde_json::json!({})
            };
            knows.reply(request, Ok(answer)).unwrap();
            if asks.send(short).is_err() {
                return;
            }
        }
    });
    room.clock = Some(monotonic_us());
    room.senses(true);
    room.hears(700, true);
    room.hears(300, false);
    assert_eq!(asked.recv_timeout(Duration::from_secs(5)), Ok(true));
    thread::sleep(Duration::from_millis(200));
    room.hears(2_000, true);
    assert_eq!(asked.recv_timeout(Duration::from_secs(5)), Ok(false));
    thread::sleep(Duration::from_millis(200));
    room.hears(2_000, false);
    let sound = room.over().sound.unwrap();
    assert_eq!((sound.voice, sound.sure), (None, None));
}

/// The guess comes after the words at the pause, and whom the line is for is being judged by then (Radio, 29 Dec 2026). The line says no
/// other speaker at its end than at its pause, or that would be asked anew: the next one tells whose voice it was. In time, it is there at both.
#[test]
fn a_guess_that_comes_after_its_pause_goes_with_the_next_line() {
    let mut room = Room::new("whose-late");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-hear.service".into()),
    };
    let allowed = &[Writer::new("pai-hear.service", "root")];
    let (service, of) = (WhoseVoice::SERVICE, WhoseVoice::TYPE);
    let knows = Server::bind_private_for_test(&bus, service, of, "test", allowed, caller);
    let mut knows = knows.unwrap();
    let (says, said) = std::sync::mpsc::channel();
    thread::spawn(move || {
        while let Ok(request) = knows.recv(Duration::from_millis(20)) {
            let Some(request) = request else { continue };
            let Ok(voice) = said.recv() else { return };
            let answer = serde_json::json!({ "voice": voice, "sure": 80 });
            knows.reply(request, Ok(answer)).unwrap();
        }
    });
    room.clock = Some(monotonic_us());
    room.senses(true);
    let paused = |room: &mut Room| loop {
        let line = room.line().expect("the words at the pause");
        if line.until_us.is_some() {
            break line;
        }
    };
    room.hears(700, true);
    room.hears(1_000, false);
    let late = paused(&mut room);
    assert_eq!(late.sound.unwrap().voice, None);
    says.send(77).unwrap();
    thread::sleep(Duration::from_millis(200));
    room.hears(2_000, false);
    let over = room.over();
    assert_eq!((over.sound.unwrap().voice, over.voices.len()), (None, 0));

    says.send(78).unwrap();
    room.hears(700, true);
    room.hears(200, false);
    // Its answer is there before its words are asked for a second time.
    thread::sleep(Duration::from_millis(200));
    room.hears(2_000, false);
    let mut told = Vec::new();
    let next = loop {
        let line = room.line().expect("the next line");
        told.extend(line.voices.clone());
        if line.r#final {
            break line;
        }
    };
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(
        (told[0].of.as_str(), told[0].voice, told[0].sure),
        (over.line.as_str(), Some(77), Some(80))
    );
    // In time, the line itself says how sure it is.
    let sound = next.sound.unwrap();
    assert_eq!(sound.sure, sound.voice.map(|_| 80));
    assert_ne!(next.line, over.line);
}

/// Guessed in time at one pause. They say a little more, and of all of it they are like nobody's, but that comes after the next pause was
/// told: this line keeps who spoke in it, and the next one takes the guess back.
#[test]
fn a_guess_is_taken_back_with_the_next_line_when_more_was_like_nobodys() {
    let mut room = Room::new("whose-back");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-hear.service".into()),
    };
    let allowed = &[Writer::new("pai-hear.service", "root")];
    let (service, of) = (WhoseVoice::SERVICE, WhoseVoice::TYPE);
    let knows = Server::bind_private_for_test(&bus, service, of, "test", allowed, caller);
    let mut knows = knows.unwrap();
    let (says, said) = std::sync::mpsc::channel::<Option<u64>>();
    thread::spawn(move || {
        while let Ok(request) = knows.recv(Duration::from_millis(20)) {
            let Some(request) = request else { continue };
            let Ok(voice) = said.recv() else { return };
            let answer = serde_json::json!({ "voice": voice });
            knows.reply(request, Ok(answer)).unwrap();
        }
    });
    room.clock = Some(monotonic_us());
    room.senses(true);
    room.voice = TAKES_ITS_TIME;
    let paused = |room: &mut Room| loop {
        let line = room.line().expect("the words at the pause");
        if line.until_us.is_some() {
            break line;
        }
    };
    says.send(Some(77)).unwrap();
    room.hears(600, true);
    room.hears(200, false);
    thread::sleep(Duration::from_millis(200));
    room.hears(300, false);
    assert_eq!(paused(&mut room).sound.unwrap().voice, Some(77));
    room.hears(300, true);
    room.hears(700, false);
    while paused(&mut room).sound.unwrap().voice != Some(77) {}
    says.send(None).unwrap();
    thread::sleep(Duration::from_millis(200));
    room.hears(2_000, false);
    let over = room.over();
    assert_eq!(over.sound.unwrap().voice, Some(77), "as at its pause");

    says.send(Some(78)).unwrap();
    room.hears(2_000, true);
    room.hears(2_000, false);
    let mut told = Vec::new();
    loop {
        let line = room.line().expect("the next line");
        told.extend(line.voices.clone());
        if line.r#final {
            break;
        }
    }
    let back = told.iter().find(|known| known.of == over.line);
    assert_eq!(back.map(|known| known.voice), Some(None), "{told:?}");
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

    // A short word is asked about at its pause. Said on after it, the line is asked about once more, with all of it.
    room.hears(600, true);
    room.hears(400, false);
    let sent = asked.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        (WhoseVoice::LIKE_SAMPLES..WhoseVoice::LEAST_SAMPLES).contains(&sent),
        "{sent}"
    );
    room.hears(2_000, true);
    let sent = asked.recv_timeout(Duration::from_secs(5));
    assert_eq!(sent, Ok(WhoseVoice::ASKED_SAMPLES), "all of it");
    room.hears(2_000, false);
    room.over();
    assert!(asked.try_recv().is_err(), "and no third time");
    room.hears(300, true);
    room.hears(2_000, false);
    assert_eq!(room.over().sound.unwrap().voice, None, "too short");
    let now_us = room.clock.unwrap();
    room.hears(1_000, true);
    let sounded = SpeakerPlayed {
        of: Some("an-ask".into()),
        from: 0,
        to: 2_400,
        start_us: now_us - 500_000,
        end_us: now_us + 4_000_000,
        level: 0.5,
        coming: Vec::new(),
        ended: None,
    };
    played.publish_json(monotonic_us(), &sounded).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(1_000, true);
    room.hears(2_000, false);
    assert_eq!(
        room.over().sound.unwrap().voice,
        None,
        "the lamp sounded in all of it"
    );
    assert!(asked.try_recv().is_err(), "and nobody was asked");

    // They begin while it still sounds: whose voice it is, is asked of what they say in its silence.
    room.hears(1_000, false);
    let now_us = room.clock.unwrap();
    room.hears(1_000, true);
    let beside = SpeakerPlayed {
        start_us: now_us - 500_000,
        end_us: now_us + 700_000,
        ..sounded.clone()
    };
    played.publish_json(monotonic_us(), &beside).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(1_000, true);
    room.hears(400, false);
    let sent = asked.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        (WhoseVoice::LEAST_SAMPLES..=16 * 1_310).contains(&sent),
        "1.3 s of the 2 s: {sent}"
    );
    room.hears(2_000, false);
    room.over();

    // An answer dropped before its first sound says only that it is over.
    let now_us = room.clock.unwrap();
    room.hears(1_000, true);
    let dropped = SpeakerPlayed {
        to: 0,
        start_us: now_us + 200_000,
        end_us: now_us + 200_000,
        level: 0.0,
        ended: Some(PlayedEnd::Dropped),
        ..sounded
    };
    dropped.check().unwrap();
    played.publish_json(monotonic_us(), &dropped).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(1_000, true);
    let sent = asked.recv_timeout(Duration::from_secs(5));
    assert_eq!(sent, Ok(WhoseVoice::ASKED_SAMPLES), "the lamp was silent");
}

/// Like nobody's at first, a line is known by the next one of the same voice: that is told with the next one.
#[test]
fn whose_voice_an_earlier_line_is_goes_with_the_next_one() {
    let mut room = Room::new("known-since");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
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
        let mut before: Option<String> = None;
        while let Ok(request) = knows.recv(Duration::from_millis(20)) {
            let Some(request) = request else { continue };
            let of = request.body["of"].as_str().unwrap().to_owned();
            let answer = match &before {
                None => serde_json::json!({}),
                Some(first) => {
                    let changed = serde_json::json!([{"of": first, "voice": 5}]);
                    serde_json::json!({"voice": 5, "changed": changed})
                }
            };
            knows.reply(request, Ok(answer)).unwrap();
            before = Some(of.clone());
            if asks.send(of).is_err() {
                return;
            }
        }
    });
    room.clock = Some(monotonic_us());
    room.senses(true);
    let mut says = || {
        room.hears(2_000, true);
        let of = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        thread::sleep(Duration::from_millis(200));
        room.hears(2_000, false);
        let mut known = Vec::new();
        loop {
            let line = room.line().expect("a line that is over");
            known.extend(line.voices);
            if line.r#final {
                assert_eq!(line.line, of, "it is called by its line's id");
                return (line.line, line.sound.unwrap().voice, known);
            }
        }
    };
    let (first, voice, known) = says();
    assert_eq!((voice, known), (None, Vec::new()));
    let (_, voice, known) = says();
    assert_eq!(voice, Some(5));
    let voice = Some(5);
    assert_eq!(
        known,
        [VoiceOf {
            of: first,
            voice,
            sure: None
        }]
    );
}

/// Behind an answer whoever speaks is held against the voice of the line that was answered, also once the voice has said all of it. How
/// likely it is the same one goes with their line, 0 too. Before any answer, and behind a mute, there is nobody to hold it against.
#[test]
fn whether_it_is_whoever_was_answered_goes_with_the_next_line() {
    let mut room = Room::new("as-answered");
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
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
            let Some(request) = request else { continue };
            let against = request.body["against"].as_str().map(str::to_owned);
            let answer = match against {
                Some(_) => serde_json::json!({"same": 0}),
                None => serde_json::json!({}),
            };
            knows.reply(request, Ok(answer)).unwrap();
            if asks.send(against).is_err() {
                return;
            }
        }
    });
    let mut now = bus
        .publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "speak")
        .unwrap();
    let mut played = bus
        .publisher_declared(SpeakerPlayed::TOPIC, &SpeakerPlayed::declaration(), "t")
        .unwrap();
    room.clock = Some(monotonic_us());
    room.senses(true);
    let says = |room: &mut Room| {
        room.hears(2_000, true);
        let against = asked.recv_timeout(Duration::from_secs(5)).unwrap();
        thread::sleep(Duration::from_millis(200));
        room.hears(2_000, false);
        let line = room.over();
        (line.line, against, line.sound.unwrap().as_answered)
    };
    let (called, against, same) = says(&mut room);
    assert_eq!((against, same), (None, None), "nobody was answered yet");
    for answers in [Some(called.clone()), None] {
        let said = VoiceNow {
            owed: false,
            silent: false,
            heard: None,
            at_us: monotonic_us(),
            answers,
        };
        now.publish_json(monotonic_us(), &said).unwrap();
        thread::sleep(Duration::from_millis(100));
        room.hears(100, false);
    }
    let (_, against, same) = says(&mut room);
    assert_eq!((against, same), (Some(called), Some(0)));
    // The lamp speaks in the middle of a line: who spoke before it may be another than who speaks behind it, and it is asked of one alone.
    let now_us = room.clock.unwrap();
    let sounds = SpeakerPlayed {
        of: Some("an-ask".into()),
        from: 0,
        to: 2_400,
        start_us: now_us + 800_000,
        end_us: now_us + 1_000_000,
        level: 0.5,
        coming: Vec::new(),
        ended: None,
    };
    played.publish_json(monotonic_us(), &sounds).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(2_000, true);
    // Neither side is long enough to be asked about before they pause.
    room.hears(300, false);
    let against = asked.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(against.is_some());
    thread::sleep(Duration::from_millis(200));
    room.hears(2_000, false);
    assert_eq!(room.over().sound.unwrap().as_answered, None, "of one side");
    room.senses(false);
    thread::sleep(Duration::from_millis(100));
    room.senses(true);
    let (_, against, same) = says(&mut room);
    assert_eq!((against, same), (None, None), "a mute lets go of it");
}

/// Up to where it has listened: whoever heard a word in the same sound knows by it whether a line has that word, or
/// nobody spoke. It reaches the end of all the sound on a mute, and when no more comes.
#[test]
fn it_says_up_to_where_it_has_listened() {
    let mut room = Room::new("listened");
    let bus = Bus::new(&room.root).unwrap();
    let mut says = (bus.subscribe_typed(HearingHeard::TOPIC, "test", HearingHeard::TYPE)).unwrap();
    // What it says once it has said that `is` so.
    let mut said = |what: &str, is: &dyn Fn(&HearingHeard) -> bool| {
        let by = Instant::now() + Duration::from_secs(5);
        loop {
            let message = says.recv(Duration::from_secs(5)).unwrap().expect(what);
            let heard: HearingHeard = message.parse().unwrap();
            heard.check().unwrap();
            if is(&heard) {
                return heard;
            }
            assert!(Instant::now() < by, "{what}: {heard:?}");
        }
    };
    let begins = monotonic_us();
    room.clock = Some(begins);
    room.senses(true);
    room.hears(500, false);
    // A line that is noticed now would begin with the 0.3 s before.
    let now_us = room.clock.unwrap();
    let quiet = said("quiet", &|heard| heard.until_us >= now_us - 300_000);
    assert!(
        quiet.line.is_none() && quiet.until_us <= now_us - 280_000,
        "{quiet:?}"
    );

    room.hears(1_000, true);
    let now_us = room.clock.unwrap();
    let open = said("a line", &|heard| heard.until_us == now_us);
    let line = open.line.expect("the open line");
    assert_eq!(line.id, "run-line-1");
    assert!((quiet.until_us..now_us).contains(&line.start_us));
    room.hears(700, false);
    // Told of until its last message is out.
    said("no line", &|heard| heard.line.is_none());
    let mut told = false;
    while let Some(message) = room.lines.recv(Duration::ZERO).unwrap() {
        told |= message.parse::<HearingLine>().unwrap().r#final;
    }
    assert!(told, "its last message comes first");

    room.hears(1_000, true);
    said("the next", &|heard| heard.line.is_some());
    room.senses(false);
    let now_us = room.clock.unwrap();
    said("a mute", &|heard| {
        heard.line.is_none() && heard.until_us == now_us
    });

    room.senses(true);
    room.hears(1_000, true);
    said("one more", &|heard| heard.line.is_some());
    let now_us = room.clock.unwrap();
    // The microphone hangs: whoever gives its sound is there, and gives none.
    said("a microphone that hangs", &|heard| {
        heard.line.is_none() && heard.until_us == now_us
    });
    room.hears(1_000, true);
    said("and is back", &|heard| heard.line.is_some());
    let now_us = room.clock.unwrap();
    let nobody = bus
        .publisher_declared("mic9/audio", &Audio::declaration(), "test")
        .unwrap();
    drop(std::mem::replace(&mut room.sound, nobody));
    said("no more sound", &|heard| {
        heard.line.is_none() && heard.until_us == now_us
    });
}

/// "Stop" said over the lamp's voice: in `mic2/audio` that person is taken out with the lamp, so nobody spoke there. The
/// sound the word was heard in is read by itself, and told as no line; also when the ears are past it already, and while a
/// line of somebody else's goes on.
#[test]
fn the_sound_around_a_stop_word_is_read_for_that_word_alone() {
    let mut room = Room::with_readers("word", FOR_THE_LAMP, true);
    let bus = Bus::new(&room.root).unwrap();
    let _judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
    let says =
        |topic: &str, of: &pai_bus::Declaration| bus.publisher_declared(topic, of, "test").unwrap();
    let mut over = says(Audio::OVER_VOICE_TOPIC, &Audio::declaration());
    let mut stops = says(StopHeard::TOPIC, &StopHeard::declaration());
    let mut listened =
        (bus.subscribe_typed(HearingHeard::TOPIC, "test", HearingHeard::TYPE)).unwrap();
    let mut read = (bus.subscribe_typed(HearingWord::TOPIC, "test", HearingWord::TYPE)).unwrap();
    room.clock = Some(monotonic_us());
    room.senses(true);
    let mut sequence = 0;
    // The lamp tells its story, and somebody speaks over it; or, not its own, a radio talks beside it.
    let mut story = |room: &mut Room, ms: u64, own: bool| {
        for _ in 0..ms / 20 {
            room.hears_of(20, true, Some(own));
            let head = Audio {
                sample_rate: 16_000,
                channels: 1,
                sample_format: Audio::S16LE.to_owned(),
                sequence,
            };
            sequence += 1;
            let block = head.block(&[CUT_OFF; 640]).unwrap();
            let at_us = room.clock.unwrap();
            over.publish_bytes(at_us, Audio::ENCODING, &block).unwrap();
        }
        thread::sleep(Duration::from_millis(50));
    };
    let mut stop = |word_us: u64, words: bool| {
        let heard = serde_json::json!({"score": 0.8, "ago_ms": 100, "word_us": word_us,
            "over": {"words": words, "move": false}});
        stops.publish_json(monotonic_us(), &heard).unwrap();
    };
    let mut word = |wait_ms: u64| {
        let message = read.recv(Duration::from_millis(wait_ms)).unwrap()?;
        let word: HearingWord = message.parse().unwrap();
        word.check().unwrap();
        Some(word)
    };
    story(&mut room, 4_000, true);

    // Told 0.1 s after the word, then so late that the ears are long past it, then while a line is open.
    for (late_us, own) in [(100_000, true), (900_000, true), (100_000, false)] {
        story(&mut room, 3_000, own);
        let word_us = room.clock.unwrap() - late_us;
        stop(word_us, true);
        // The room's reader has it first, in its own words. They speak on, and it makes no other word of where the piece ends.
        let first = word(3_000).expect("the first reading");
        assert_eq!((first.word_us, first.first), (word_us, true));
        assert_eq!(first.words.as_deref(), Some("words"));
        // The better one is still to come, so the ears aren't past the word: whoever settles it by them would do it too soon.
        while listened.recv(Duration::ZERO).unwrap().is_some() {}
        let heard = listened.recv(Duration::from_millis(500)).unwrap();
        let heard: HearingHeard = heard.unwrap().parse().unwrap();
        assert!(heard.until_us < word_us, "{heard:?} {word_us}");
        let heard = word(3_000).expect("what stands around the word");
        assert!(!heard.first);
        assert_eq!(
            (heard.from_us, heard.until_us),
            (first.from_us, first.until_us)
        );
        assert_eq!((heard.word_us, heard.words_unknown), (word_us, false));
        assert_eq!(heard.words.as_deref(), Some("better words and more"));
        let before_us = word_us - heard.from_us;
        assert!((2_000_000..=2_060_000).contains(&before_us), "{before_us}");
        assert!(heard.until_us >= word_us);
        // Whoever holds the lamp for the word learns that the ears are past it.
        let past = (0..100).any(|_| {
            let heard = listened.recv(Duration::from_millis(100)).unwrap();
            heard.is_some_and(|heard| heard.parse::<HearingHeard>().unwrap().until_us >= word_us)
        });
        assert!(past);
        // The same word again, an older one, and one over nothing: each is read once, and only for something to stop.
        stop(word_us, true);
        stop(word_us - 200_000, true);
        stop(word_us + 1, false);
        assert!(word(300).is_none());
        if own {
            let line = room.lines.recv(Duration::from_millis(200)).unwrap();
            assert!(line.is_none(), "no line begins by it");
        }
    }
    assert!(room.line().is_some(), "the radio's own line went on");

    // Its senses shut between the two readings: the sound on its way to the better one goes no further, and nothing of it is told.
    room.hears(1_000, false);
    story(&mut room, 3_000, true);
    stop(room.clock.unwrap() - 100_000, true);
    assert!(word(3_000).expect("the first reading").first);
    room.senses(false);
    assert!(word(3_000).is_none(), "read on after the senses shut");
    room.senses(true);
    thread::sleep(Duration::from_millis(100));

    // Of sound that isn't there, nobody can say what it was.
    let gone_us = room.clock.unwrap() + 60_000_000;
    stop(gone_us, true);
    let heard = word(3_000).expect("it is told all the same");
    assert_eq!((heard.word_us, heard.words), (gone_us, None));
    assert!(heard.words_unknown);

    room.senses(false);
    thread::sleep(Duration::from_millis(100));
    stop(gone_us + 1_000, true);
    assert!(word(300).is_none(), "its senses are shut");
}

/// Put to sleep it hears its name and no more, so a sentence that goes on as it wakes is no line: not a word of its rest
/// is told or read. What they say after a pause is one, and so is what is said at once after a mute.
#[test]
fn what_was_being_said_as_it_woke_is_no_line_and_the_next_is() {
    for asleep in [true, false] {
        let mut room = Room::new(if asleep { "woke" } else { "lifted" });
        room.senses(true);
        room.senses.lock().unwrap().asleep = asleep;
        room.senses(false);
        thread::sleep(Duration::from_millis(100));
        if asleep {
            let bus = Bus::new(&room.root).unwrap();
            let names = bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name");
            let name = serde_json::json!({"score": 0.95, "ago_ms": 0});
            // A second into its sleep.
            let at_us = monotonic_us() + 1_000_000;
            names.unwrap().publish_json(at_us, &name).unwrap();
            thread::sleep(Duration::from_millis(50));
        }
        room.senses(true);
        // "... what time is it?"
        room.hears(100, false);
        room.hears(900, true);
        room.hears(100, false);
        room.hears(500, true);
        if asleep {
            room.hears(1_000, false);
            assert!(
                room.lines
                    .recv(Duration::from_millis(300))
                    .unwrap()
                    .is_none()
            );
            while let Some(message) = room.turns.recv(Duration::from_millis(20)).unwrap() {
                let turn: HearingTurn = message.parse().unwrap();
                assert!(
                    turn.line.is_empty() || turn.state != TurnState::Speaking,
                    "{turn:?}"
                );
            }
            room.hears(900, true);
        }
        let line = room.over_in_quiet();
        let told = serde_json::to_string(&line).unwrap();
        assert!(told.contains("words"), "{told}");
    }
}

/// A connection opened ahead of a line that fails while the line waits for it leaves the line to be read whole at once.
/// One that had failed before the line began is opened anew for it.
#[tokio::test]
async fn a_line_does_not_open_again_what_failed_as_it_waited() {
    use std::sync::atomic::AtomicUsize;
    // It takes each connection and lets it go at once.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("ws://{}/listen", listener.local_addr().unwrap());
    let took = Arc::new(AtomicUsize::new(0));
    let taking = took.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            taking.fetch_add(1, Ordering::SeqCst);
            drop(socket);
        }
    });
    let service = Service {
        address,
        key: "the-key".into(),
        signs: "Bearer",
        language: "en".into(),
        terms: Vec::new(),
        path: "listen",
        near: Default::default(),
    };
    let failing = tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        None
    });
    assert!(kept_or_open(Some(failing), service.clone()).await.is_none());
    assert_eq!(took.load(Ordering::SeqCst), 0);
    let failed = tokio::spawn(async { None });
    while !failed.is_finished() {
        tokio::task::yield_now().await;
    }
    assert!(kept_or_open(Some(failed), service).await.is_none());
    assert_eq!(took.load(Ordering::SeqCst), 1);
}

/// A line that is over as `pai-world` begins anew is said to it once more, each message as it was and with its own time, a second reading too. A
/// world that was there is told nothing, and what was forgotten isn't said again.
#[test]
fn a_world_begun_anew_is_told_the_lines_it_cant_have_heard() {
    let mut room = Room::with("anew", FOR_THE_LAMP, Some("vi"), false);
    let bus = Bus::new(&room.root).unwrap();
    let mut lines = bus.subscribe(HearingLine::TOPIC, "world").unwrap();
    let mut missed = bus.subscribe(Missed::TOPIC, "world").unwrap();
    let root = room.root.clone();
    // Each publisher is a world of its own.
    let begins = || {
        let of = WorldState::declaration();
        (Bus::new(&root).unwrap())
            .publisher_declared(WorldState::TOPIC, &of, "world")
            .unwrap()
    };
    let mut told = |says: &mut Publisher, forgot_us: Option<u64>| {
        let state = serde_json::json!({"happened": {"forgot_us": forgot_us}});
        says.publish_json(monotonic_us(), &state).unwrap();
        thread::sleep(Duration::from_millis(300));
        let mut came: Vec<Missed> = Vec::new();
        while let Some(message) = missed.recv(Duration::ZERO).unwrap() {
            came.push(message.parse::<Missed>().unwrap());
        }
        came
    };
    let mut one = begins();
    assert_eq!(told(&mut one, None), []);
    room.senses(true);
    room.hears(1_000, true);
    room.hears(700, false);
    let line = room.over();
    room.called(&line.line);
    assert_eq!(room.over().again, Some(ReadAgain::Coming));
    assert_eq!(room.over().again, Some(ReadAgain::Better));
    // Nobody has said that they have its better words: they are said again and again, and count once.
    thread::sleep(HearingTurn::EVERY * 3);
    let mut said: Vec<Missed> = Vec::new();
    while let Some(message) = lines.recv(Duration::ZERO).unwrap() {
        let again = message.parse::<HearingLine>().unwrap();
        let body: serde_json::Value = message.json().unwrap();
        if again.r#final && said.last().is_none_or(|last| last.body != body) {
            said.push(Missed {
                topic: HearingLine::TOPIC.into(),
                at_us: message.header.at_us,
                body,
                boot: Some(message.header.boot.clone()),
            });
        }
    }
    assert_eq!(said.len(), 3);
    let mut two = begins();
    assert_eq!(told(&mut two, None), said);
    // It ended before it had said two states: the next is told again, but for what was forgotten.
    let mut three = begins();
    assert_eq!(told(&mut three, Some(said[0].at_us)), said[1..]);
    assert_eq!(told(&mut three, None), []);
    assert_eq!(told(&mut three, None), []);
    let mut four = begins();
    assert_eq!(told(&mut four, None), [], "read for certain before");
}

/// Whoever mutes the lamp leaves none of their words waiting for a world that is gone. What put it to sleep the world is still told.
#[test]
fn a_mute_lets_go_of_the_lines_held_for_the_world_and_sleep_does_not() {
    for asleep in [false, true] {
        let mut room = Room::new(if asleep { "held-asleep" } else { "held-muted" });
        let bus = Bus::new(&room.root).unwrap();
        let mut missed = bus.subscribe(Missed::TOPIC, "world").unwrap();
        let begins = || {
            let of = WorldState::declaration();
            let mut says = bus
                .publisher_declared(WorldState::TOPIC, &of, "world")
                .unwrap();
            let state = serde_json::json!({});
            says.publish_json(monotonic_us(), &state).unwrap();
            thread::sleep(Duration::from_millis(300));
        };
        begins();
        room.senses(true);
        room.hears(1_000, true);
        room.hears(700, false);
        let line = room.over();
        room.senses.lock().unwrap().asleep = asleep;
        room.senses(false);
        thread::sleep(Duration::from_millis(300));
        begins();
        let mut told = Vec::new();
        while let Some(message) = missed.recv(Duration::ZERO).unwrap() {
            told.push(message.parse::<Missed>().unwrap().body["line"].clone());
        }
        let wanted = if asleep {
            vec![line.line.into()]
        } else {
            vec![]
        };
        assert_eq!(told, wanted as Vec<serde_json::Value>, "asleep: {asleep}");
    }
}

/// Put to sleep and muted after that: the senses were shut already, and nothing of before may still wait.
#[test]
fn a_mute_behind_sleep_lets_go_of_them_too() {
    let mut room = Room::new("held-asleep-muted");
    let bus = Bus::new(&room.root).unwrap();
    let mut missed = bus.subscribe(Missed::TOPIC, "world").unwrap();
    let begins = || {
        let of = WorldState::declaration();
        let mut says = bus
            .publisher_declared(WorldState::TOPIC, &of, "world")
            .unwrap();
        says.publish_json(monotonic_us(), &serde_json::json!({}))
            .unwrap();
        thread::sleep(Duration::from_millis(300));
    };
    begins();
    room.senses(true);
    room.hears(1_000, true);
    room.hears(700, false);
    room.over();
    room.senses.lock().unwrap().asleep = true;
    room.senses(false);
    thread::sleep(Duration::from_millis(300));
    room.senses.lock().unwrap().asleep = false;
    room.senses(false);
    thread::sleep(Duration::from_millis(300));
    begins();
    let came = missed.recv(Duration::ZERO).unwrap();
    assert!(
        came.is_none(),
        "{:?}",
        came.map(|m| m.parse::<Missed>().unwrap())
    );
}

/// Others tell a new world so much at once that its queue is full: the line that found no room there comes with its next word.
#[test]
fn a_line_that_found_no_room_in_the_new_worlds_queue_is_told_again() {
    let mut room = Room::new("no-room");
    let bus = Bus::new(&room.root).unwrap();
    let mut missed = bus.subscribe(Missed::TOPIC, "world").unwrap();
    let begins = || {
        let of = WorldState::declaration();
        bus.publisher_declared(WorldState::TOPIC, &of, "world")
            .unwrap()
    };
    let says = |world: &mut Publisher| {
        let state = serde_json::json!({});
        world.publish_json(monotonic_us(), &state).unwrap();
        thread::sleep(Duration::from_millis(300));
    };
    says(&mut begins());
    room.senses(true);
    room.hears(1_000, true);
    room.hears(700, false);
    let line = room.over();
    // Till a sender that has sent nothing yet finds no room. On Linux what one sender has under way is bounded for that sender
    // too, so one alone does not fill the queue for the others.
    let of = Missed::declaration();
    let filler = serde_json::json!({ "filler": "" });
    let mut others = Vec::new();
    loop {
        let mut one = bus.publisher_declared(Missed::TOPIC, &of, "act").unwrap();
        if one.publish_json(monotonic_us(), &filler).unwrap().dropped > 0 {
            break;
        }
        while one.publish_json(monotonic_us(), &filler).unwrap().dropped == 0 {}
        others.push(one);
        assert!(others.len() < 512, "the queue never filled");
    }
    let mut two = begins();
    says(&mut two);
    let mut lines = || {
        let mut told = Vec::new();
        while let Some(message) = missed.recv(Duration::ZERO).unwrap() {
            told.extend(
                message
                    .parse::<Missed>()
                    .ok()
                    .map(|one| one.body["line"].clone()),
            );
        }
        told
    };
    assert_eq!(lines(), Vec::<serde_json::Value>::new(), "no room for it");
    says(&mut two);
    assert_eq!(lines(), [line.line]);
}

/// The world decides in which language the lamp hears, also that none is chosen; the setting's own topic for as long as the world knows no language,
/// though it has said who the lamp is.
#[test]
fn the_language_is_the_worlds_and_its_topics_until_the_world_knows_it() {
    let mut room = Room::new("me");
    let bus = Bus::new(&room.root).unwrap();
    let mut setup = bus
        .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
        .unwrap();
    let topic = WorldPart::topic(WorldMe::PART).unwrap();
    let mut part = bus
        .publisher_declared(&topic, &WorldPart::declaration(), "world")
        .unwrap();
    let mut state = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
        .unwrap();
    let mut world_says = |n: u64, me: serde_json::Value| {
        let me = WorldPart {
            name: WorldMe::PART.into(),
            run_us: 1,
            n,
            forgot_us: None,
            body: me,
        };
        part.publish_json(monotonic_us(), &me).unwrap();
        let parts = serde_json::json!({"parts": {"run_us": 1, "n": {"me": n}}});
        state.publish_json(monotonic_us(), &parts).unwrap();
        thread::sleep(Duration::from_millis(300));
    };
    room.senses(true);
    // Which language the better reader was last opened in; the room's own reads English alone.
    let mut better = String::new();
    let mut heard_in = |room: &mut Room| {
        room.hears(1_000, true);
        room.hears(700, false);
        let by = room.over().sound.unwrap().heard_by;
        while let Ok(language) = room.better.try_recv() {
            better = language;
        }
        match by {
            Some(HeardBy::Parakeet) => "en".to_owned(),
            _ => better.clone(),
        }
    };
    let mut set = |code: &str| {
        let set = SetupLanguage::of_text(Some(code));
        setup.publish_json(monotonic_us(), &set).unwrap();
        thread::sleep(Duration::from_millis(300));
    };
    set("vi");
    assert_eq!(heard_in(&mut room), "vi", "no word of the world yet");
    world_says(1, serde_json::json!({}));
    set("fr");
    assert_eq!(heard_in(&mut room), "fr", "the world knows none yet");
    let speaks = |code: Option<&str>| serde_json::json!({"language": {"language": code}});
    world_says(2, speaks(Some("ko")));
    assert_eq!(heard_in(&mut room), "ko");
    set("ja");
    assert_eq!(heard_in(&mut room), "ko", "the world hasn't said so");
    world_says(3, speaks(None));
    assert_eq!(heard_in(&mut room), "en", "none is set");
}
