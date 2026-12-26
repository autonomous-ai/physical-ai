//! The voice must sound as it did: the old voice's client and this one are given the same pieces
//! against one stand-in service, which keeps each request as it came. Equal requests get equal sound,
//! and what each makes of the same answer is equal to the sample.
use pai_speak::service::{Provider, Service, Setting};
use pai_voice::{second_config, second_provider::net};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    process::Command,
    sync::{Arc, Mutex},
    thread,
};

const PIECES: &[&str] = &[
    "It is warm and ",
    "sunny in \"Hanoi\" today. ",
    "[whispers] Don't tell — anyone! ",
    " It's 3.5 °C, 你好。",
    "[laughs]",
    "  ",
];

/// A service that answers each request with a sound of its own, cut in the middle of a sample, and
/// keeps what it was asked.
fn stand_in() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::<Mutex<Vec<String>>>::default();
    let kept = asked.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let kept = kept.clone();
            thread::spawn(move || while answer(&stream, &kept).is_some() {});
        }
    });
    (at, asked)
}

fn answer(mut stream: &TcpStream, asked: &Mutex<Vec<String>>) -> Option<()> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))?
        .parse()
        .unwrap();
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    asked
        .lock()
        .unwrap()
        .push(head + &String::from_utf8(body).unwrap());
    let sound: Vec<u8> = (0..9_001_u32).map(|n| (n * n % 251) as u8).collect();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n"
    )
    .ok()?;
    for part in sound.chunks(1_231) {
        write!(stream, "{:x}\r\n", part.len()).ok()?;
        stream.write_all(part).ok()?;
        write!(stream, "\r\n").ok()?;
    }
    write!(stream, "0\r\n\r\n").ok()
}

fn old(at: &str, provider: &str, voice: &str, model: &str) -> net::Tts {
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(dir.path(), PermissionsExt::from_mode(0o700)).unwrap();
    let private = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        path
    };
    let key = private("key", "a-key");
    let config = private(
        "second.json",
        &serde_json::json!({
            "llm_base_url": "https://llm.example.invalid",
            "llm_model": "m",
            "llm_credential_file": key,
            "tts_base_url": at,
            "tts_provider": provider,
            "tts_voice": voice,
            "tts_model": model,
        })
        .to_string(),
    );
    net::Tts::new(&second_config::load_from_path(&config).unwrap()).unwrap()
}

#[test]
fn the_same_pieces_make_the_same_requests_and_the_same_sound() {
    // The old voice takes a plain address only where its switch says so, and reads that as it starts.
    if std::env::var(second_config::LOOPBACK_SERVICES_ENV).as_deref() != Ok("on") {
        let name = "the_same_pieces_make_the_same_requests_and_the_same_sound";
        let ran = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(second_config::LOOPBACK_SERVICES_ENV, "on")
            .status()
            .unwrap();
        assert!(ran.success());
        return;
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut requests = 0;
    for (name, provider, voice, model) in [
        (
            "elevenlabs",
            Provider::ElevenLabs,
            "Piper",
            "eleven_v4_turbo",
        ),
        (
            "elevenlabs",
            Provider::ElevenLabs,
            "Ngan",
            "eleven_flash_v2_5",
        ),
        ("elevenlabs", Provider::ElevenLabs, "abcDEF123", "eleven_v3"),
        ("openai", Provider::OpenAi, "nova", "tts-1"),
    ] {
        let (at, asked) = stand_in();
        let old = old(&at, name, voice, model);
        let new = Service::new(Setting {
            provider,
            base_url: at,
            key: "a-key".to_owned(),
            voice: voice.to_owned(),
            model: model.to_owned(),
            speed: 1.0,
        })
        .unwrap();
        for piece in PIECES {
            let (was, is) = runtime.block_on(async {
                let mut was = Vec::new();
                let mut stream = old.speak(piece).await.unwrap();
                while let Some(packet) = stream.next().await.unwrap() {
                    was.extend(packet);
                }
                let mut is = Vec::new();
                let mut stream = new.say(piece).await.unwrap();
                while let Some(samples) = stream.next().await.unwrap() {
                    is.extend(samples);
                }
                (was, is)
            });
            assert!(was == is, "{model}, {piece:?}: another sound");
            let asked = std::mem::take(&mut *asked.lock().unwrap());
            match &asked[..] {
                [] => assert!(is.is_empty(), "{piece:?}"),
                [was, now] => {
                    assert_eq!(was, now, "{model}, {piece:?}");
                    assert_eq!(is.len(), 4_500);
                    requests += 1;
                }
                other => panic!("{model}, {piece:?}: asked {} times", other.len()),
            }
        }
    }
    // Four pieces with words in them, by each of the four.
    assert_eq!(requests, 16);
}

#[test]
fn its_own_sounds_are_the_old_voices() {
    use pai_msgs::OwnSound;
    use pai_voice::head_cue::{DBFS, breath, hum};
    let now = pai_speak::own_sound::samples;
    assert_eq!(now(OwnSound::Hm), hum(DBFS));
    assert_eq!(now(OwnSound::Breath), breath(DBFS));
}
