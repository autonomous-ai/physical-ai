//! The voice must sound as it did in the lamp's old voice. Equal requests get equal sound, so each request is held
//! word for word as the old voice's own client sent it (`requests.txt`, taken while both were compared, 26 December
//! 2026), and what is made of an answer is held to the
//! sample, by its SHA-256 below each request.
use pai_speak::service::{Provider, Service, Setting};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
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

#[test]
fn each_piece_is_asked_for_as_the_old_voice_asked_and_sounds_as_it_came() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut all = String::new();
    for (provider, voice, model) in [
        (Provider::ElevenLabs, "Piper", "eleven_v4_turbo"),
        (Provider::ElevenLabs, "Ngan", "eleven_flash_v2_5"),
        (Provider::ElevenLabs, "abcDEF123", "eleven_v3"),
        (Provider::OpenAi, "nova", "tts-1"),
    ] {
        let (at, asked) = stand_in();
        let here = at.trim_start_matches("http://").to_owned();
        let service = Service::new(Setting {
            provider,
            base_url: at,
            key: "a-key".to_owned(),
            voice: voice.to_owned(),
            model: model.to_owned(),
            speed: 1.0,
        })
        .unwrap();
        for piece in PIECES {
            let heard = runtime.block_on(async {
                let mut heard = Vec::new();
                let mut stream = service.say(piece).await.unwrap();
                while let Some(samples) = stream.next().await.unwrap() {
                    heard.extend(samples);
                }
                heard
            });
            let asked = std::mem::take(&mut *asked.lock().unwrap());
            match &asked[..] {
                [] => assert!(heard.is_empty(), "{piece:?}"),
                [one] => {
                    assert_eq!(heard.len(), 4_500);
                    all += &one.replace(&here, "HERE").replace("\r\n", "\n");
                    let sound: Vec<u8> = heard.iter().flat_map(|one| one.to_le_bytes()).collect();
                    let sum = Sha256::digest(sound);
                    let sum: String = sum.iter().map(|byte| format!("{byte:02x}")).collect();
                    all += &format!("\n--- {sum}\n");
                }
                other => panic!("{model}, {piece:?}: asked {} times", other.len()),
            }
        }
    }
    let was = include_str!("requests.txt");
    for (now, was) in all.lines().zip(was.lines()) {
        assert_eq!(now, was, "it asks otherwise than the old voice did");
    }
    assert_eq!(all.len(), was.len(), "more or less than the old voice");
}
