//! The whole way with no mind and no service for its voice: a name and a line come, and `pai-speak` gives
//! out sound. Here and not beside `pai-speak`'s own tests: on Linux only this crate's test build takes the
//! gate's word from a test.
use crate::Act;
use pai_bus::{Bus, action::Server, caller::Caller, monotonic_us};
use pai_msgs::{
    ActRequest, CallVerdict, GateHold, GateSenses, HearingLine, HearingTurn, MindDecision,
    NameHeard, SpeakerPlay, SpeakerPlayed, VoiceMute, trouble,
};
use pai_speak::{
    keep::{Keep, parts},
    serve::{Doors, NAME, SAY, Serve},
    service::{Provider, Setting},
};
use serde_json::json;
use std::{
    collections::HashSet,
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// A voice's service: 100 ms of sound for each ask, and once it is `gone` no answer at all. It counts
/// what it was asked since.
fn service(gone: Arc<AtomicBool>, asks: Arc<AtomicUsize>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        let mut unanswered = Vec::new();
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4_096]);
            if gone.load(Ordering::Relaxed) {
                asks.fetch_add(1, Ordering::Relaxed);
                unanswered.push(stream);
                continue;
            }
            let sound = [7, 0].repeat(2_400);
            let head = format!(
                "HTTP/1.1 200 x\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                sound.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&sound);
        }
    });
    at
}

fn lines() -> Vec<String> {
    let lines = trouble::all("en").map(str::to_owned);
    lines.chain([pai_care::line_here("en")]).collect()
}

/// `pai-speak` on `bus`, its voice at `at`, the sound of its lines in `kept`.
fn speak(bus: &Bus, at: String, kept: &Path) -> Serve {
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-act.service".into()),
    };
    let allowed = [pai_bus::Writer::new("pai-act.service", "root")];
    let typed = |topic, of| bus.subscribe_typed(topic, NAME, of).unwrap();
    let doors = Doors {
        goals: Server::bind_private_for_test(bus, SAY, "pai_msgs/Say", NAME, &allowed, caller)
            .unwrap(),
        played: typed(SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE),
        stops: typed(ActRequest::TOPIC, ActRequest::TYPE),
        hold: typed(GateHold::TOPIC, GateHold::TYPE),
        senses: typed(GateSenses::TOPIC, GateSenses::TYPE),
        mute: typed(VoiceMute::GATE_TOPIC, VoiceMute::TYPE),
        turns: typed(HearingTurn::TOPIC, HearingTurn::TYPE),
        verdicts: typed(CallVerdict::TOPIC, CallVerdict::TYPE),
        decisions: typed(MindDecision::TOPIC, MindDecision::TYPE),
    };
    let voices = move || {
        vec![Setting {
            provider: Provider::ElevenLabs,
            base_url: at.clone(),
            key: "k".to_owned(),
            voice: "Piper".to_owned(),
            model: "m".to_owned(),
            speed: 1.0,
        }]
    };
    let serve = Serve::on(bus, doors, voices).unwrap();
    serve.keeping(Keep::at(kept.to_owned()), lines)
}

/// Somebody says the lamp's name and asks something, or says to nobody that they might harm themselves:
/// each hears the lamp, and the service isn't even asked, so nobody waits for it.
#[test]
fn who_calls_a_lamp_with_no_mind_and_no_service_hears_it_speak() {
    let kept = tempfile::tempdir().unwrap();
    let lines = lines();
    let all: HashSet<String> = lines.iter().flat_map(|line| parts(line)).collect();
    let gone = Arc::<AtomicBool>::default();
    let asks = Arc::<AtomicUsize>::default();
    let at = service(gone.clone(), asks.clone());
    for (called, harm) in [(true, false), (false, true)] {
        // A socket's path is short, and a Mac's own folder for such files is not.
        let short = Some(std::env::temp_dir()).filter(|at| at.as_os_str().len() < 32);
        let root = tempfile::tempdir_in(short.unwrap_or("/tmp".into())).unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut speak = speak(&bus, at.clone(), kept.path());
        let from = Instant::now();
        let made = || {
            let files = std::fs::read_dir(kept.path()).unwrap().flatten();
            let sounds = files.filter(|file| file.path().extension().is_some_and(|of| of == "s16"));
            sounds.count()
        };
        while made() < all.len() {
            assert!(from.elapsed() < Duration::from_secs(60), "never kept");
            speak.step().unwrap();
        }
        gone.store(true, Ordering::Relaxed);
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let out = |topic, declared: &pai_bus::Declaration, by| {
            bus.publisher_declared(topic, declared, by).unwrap()
        };
        let mut senses = out(GateSenses::TOPIC, &GateSenses::declaration(), "gate");
        let mut hold = out(GateHold::TOPIC, &GateHold::declaration(), "gate");
        let mut names = out(NameHeard::TOPIC, &NameHeard::declaration(), "name");
        let mut heard = out(HearingLine::TOPIC, &HearingLine::declaration(), "hear");
        let mut sound = out(SpeakerPlayed::TOPIC, &SpeakerPlayed::declaration(), "sound");
        let mut plays = bus
            .subscribe_typed(SpeakerPlay::TOPIC, "sound", SpeakerPlay::TYPE)
            .unwrap();
        let now = monotonic_us();
        if called {
            let name = json!({"score": 0.99, "ago_ms": 900});
            names.publish_json(now, &name).unwrap();
        }
        let line = json!({"line": "h-1", "final": true, "called": {"open": false}, "harm": harm,
            "care": harm, "start_us": now, "words": "what is it"});
        heard.publish_json(now, &line).unwrap();
        let (said, mut told) = (Instant::now(), None);
        loop {
            assert!(said.elapsed() < Duration::from_secs(20), "never heard");
            if told.is_none_or(|at: Instant| at.elapsed() > Duration::from_secs(1)) {
                told = Some(Instant::now());
                let now = monotonic_us();
                senses.publish_json(now, &json!({"open": true})).unwrap();
                hold.publish_json(now, &json!({"scopes": []})).unwrap();
                // `pai-sound` is there, and has let go of all that came before.
                let let_go = json!({"from": 0, "to": 0, "start_us": now, "end_us": now,
                    "level": 0.0, "ended": "dropped"});
                sound.publish_json(now, &let_go).unwrap();
            }
            act.poll(monotonic_us());
            speak.step().unwrap();
            if let Some(message) = plays.recv(Duration::ZERO).unwrap() {
                let (_, sound) = SpeakerPlay::split(&message.payload).unwrap();
                if sound.iter().any(|byte| *byte != 0) {
                    break;
                }
            }
        }
        assert_eq!(asks.load(Ordering::Relaxed), 0, "it asked the service");
        println!(
            "called {called}: its first sound after {:?}",
            said.elapsed()
        );
    }
}
