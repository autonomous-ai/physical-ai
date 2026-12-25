//! The loop on a real bus, with services of its own on loopback.
use super::*;
use futures_util::{SinkExt, StreamExt};
use pai_msgs::{NamedAct, TurnState};
use pai_turn_end_wire::{Availability, Classifier, Outcome, Submit, Token};
use std::{path::PathBuf, sync::Arc, thread};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message as Frame;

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

/// Speech to text that hears each line as "words" and what it was told to listen for as it opened.
async fn hearing(listener: TcpListener, opened: mpsc::UnboundedSender<()>) {
    while let Ok((socket, _)) = listener.accept().await {
        let opened = opened.clone();
        tokio::spawn(async move {
            let Ok(mut socket) = tokio_tungstenite::accept_async(socket).await else {
                return;
            };
            let _ = opened.send(());
            let (mut samples, mut from) = (0, 0.0);
            while let Some(Ok(frame)) = socket.next().await {
                match frame {
                    Frame::Binary(sound) => samples += sound.len() / 2,
                    Frame::Text(text) if text.contains("Finalize") => {
                        let to = samples as f64 / 16_000.0;
                        let words = if to - from > 0.45 { "words" } else { "" };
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

struct Room {
    root: PathBuf,
    runtime: tokio::runtime::Runtime,
    stop: Arc<AtomicBool>,
    ear: Option<thread::JoinHandle<()>>,
    senses: Publisher,
    sound: Publisher,
    acts: Publisher,
    lines: Subscriber,
    turns: Subscriber,
    opened: mpsc::UnboundedReceiver<()>,
    sequence: u64,
}

impl Room {
    fn new(name: &str) -> Self {
        let root = PathBuf::from(format!("/tmp/hear-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let at = listener.local_addr().unwrap();
        let (opens, opened) = mpsc::unbounded_channel();
        runtime.spawn(hearing(listener, opens));
        let service = |scheme: &str| Service {
            address: format!("{scheme}://{at}/listen"),
            key: "the-key".into(),
            language: "en".into(),
            terms: Vec::new(),
        };
        let services = Services {
            live: service("ws"),
            by: HeardBy::Parakeet,
            whole: service("http"),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let lines = bus.subscribe(LINE, "test").unwrap();
        let turns = bus.subscribe(TURN, "test").unwrap();
        let ear = {
            let (bus, stop, handle) = (bus.clone(), stop.clone(), runtime.handle().clone());
            let turn = Turn::new(Box::new(NoJudge));
            thread::spawn(move || {
                serve(&bus, "run".into(), services, turn, &handle, &stop).unwrap();
            })
        };
        let by = Instant::now() + Duration::from_secs(10);
        while bus.subscribers(SOUND).unwrap().is_empty() {
            assert!(Instant::now() < by, "it never listened");
            thread::sleep(Duration::from_millis(10));
        }
        let says = |topic, declared| bus.publisher_declared(topic, declared, "test").unwrap();
        Self {
            senses: says(GateSenses::TOPIC, &GateSenses::declaration()),
            sound: says(SOUND, &Audio::declaration()),
            acts: says(ActLibrary::TOPIC, &ActLibrary::declaration()),
            root,
            runtime,
            stop,
            ear: Some(ear),
            lines,
            turns,
            opened,
            sequence: 0,
        }
    }

    fn senses(&mut self, open: bool) {
        let why = (!open).then(|| "muted".to_owned());
        let says = GateSenses { open, why };
        self.senses.publish_json(monotonic_us(), &says).unwrap();
        if open {
            // Its connection for the first line.
            self.opens();
        }
    }

    fn opens(&mut self) {
        let _inside = self.runtime.enter();
        let within = tokio::time::timeout(Duration::from_secs(5), self.opened.recv());
        let within = self.runtime.block_on(within);
        assert_eq!(within, Ok(Some(())));
    }

    /// `ms` of sound, as fast as it is taken.
    fn hears(&mut self, ms: u64, loud: bool) {
        for _ in 0..ms / 20 {
            let header = Audio {
                sample_rate: 16_000,
                channels: 1,
                sample_format: Audio::S16LE.into(),
                sequence: self.sequence,
            };
            self.sequence += 1;
            let sound = [u8::from(loud); 640];
            let block = header.block(&sound).unwrap();
            // Faster than it is said, so its queue may be full: then again, as nothing here is to be lost.
            loop {
                let at_us = monotonic_us();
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
fn a_gate_that_says_nothing_any_more_is_shut() {
    let mut room = Room::new("gone");
    room.senses(true);
    room.hears(1_000, true);
    assert!(!room.line().unwrap().r#final);
    let since = Instant::now();
    let message = room.lines.recv(Duration::from_secs(5)).unwrap().unwrap();
    let over: HearingLine = message.parse().unwrap();
    assert!(over.r#final && over.words.is_none());
    assert!(since.elapsed() > Duration::from_millis(2_000));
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

#[test]
fn a_new_act_is_listened_for_from_the_next_line_on() {
    let mut room = Room::new("acts");
    room.senses(true);
    let library = library(&["music_chill"]);
    room.acts.publish_json(monotonic_us(), &library).unwrap();
    // Another connection, told of it.
    room.opens();
}

fn library(names: &[&str]) -> ActLibrary {
    let act = |name: &&str| serde_json::json!({"name": name, "line": "it does this", "digest": "a".repeat(64)});
    let acts: Vec<_> = names.iter().map(act).collect();
    serde_json::from_value(serde_json::json!({ "acts": acts })).unwrap()
}

#[test]
fn acts_are_listened_for_as_they_are_said_and_those_left_out_are_counted() {
    let (terms_of, left_out) = terms(&library(&["music_chill", "bow"]));
    assert_eq!(terms_of, ["Lamp", "Hey Lamp", "music chill", "bow"]);
    assert_eq!(left_out, 0);
    let act = NamedAct::clone(&library(&["bow"]).acts[0]);
    let many = ActLibrary {
        acts: vec![act; TERMS + 3],
    };
    let (terms_of, left_out) = terms(&many);
    assert_eq!((terms_of.len(), left_out), (TERMS + 2, 3));
}
