//! The rooms of [`super::in_a_room`] with made voices, played from recordings, and the readers of the settings: what no played reader can
//! show. `tools/brain-counts/afternoon/made_voices.py` makes the recordings and starts this; nothing here runs by itself.
use super::called_beside::WithRadio;
use super::*;
use serde::Deserialize;
use std::path::Path;

/// One room: a recording, and what is so in it.
#[derive(Clone, Deserialize)]
struct Made {
    name: String,
    /// 16 kHz mono, without a header.
    sound: PathBuf,
    /// When the lamp's name is over, and the call, in seconds.
    name_s: f64,
    call_s: f64,
    /// What they said to the lamp.
    call: String,
    /// Every word: when, and whether an English reader can write it. For the reader that knows ([`knows`]).
    words: Vec<(String, f64, f64, bool)>,
}

fn plain(word: &str) -> String {
    word.chars()
        .filter(|one| one.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Which of `words` the caller said, by what they did say: the stretch with the most of the call's words. None if it has hardly any.
fn theirs(words: &[&str], call: &str) -> Option<(usize, usize)> {
    let call: Vec<String> = call.split(' ').map(plain).collect();
    let of = |from: usize| {
        let stretch = words[from..].iter().take(call.len());
        stretch.filter(|word| call.contains(&plain(word))).count()
    };
    let from = (0..words.len()).rev().max_by_key(|from| of(*from))?;
    (of(from) * 2 >= call.len()).then(|| (from, (from + call.len()).min(words.len())))
}

fn play(made: &Made, readers: Readers) -> String {
    let sound = std::fs::read(&made.sound).unwrap();
    let mut with = WithRadio::with_readers(&made.name, readers);
    with.room.clock = Some(monotonic_us());
    let began = Instant::now();
    let (mut named, mut asked, mut parted, mut cut) = (false, None, None, String::new());
    for (n, block) in sound.chunks_exact(640).enumerate() {
        let at = n as f64 * 0.02;
        with.room.plays(block);
        if !named && at >= made.name_s {
            named = true;
            let said_us = with.room.clock.unwrap() - 400_000;
            with.name_told(said_us, true);
        }
        while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            line.check().unwrap();
            let words: Vec<&str> = line
                .words
                .as_deref()
                .unwrap_or_default()
                .split(' ')
                .collect();
            let found = theirs(&words, &made.call);
            if line.since_name {
                // The whole call is in it, whether or not a reader can write what follows: they have finished, as the mind says.
                let call = made.call.split(' ').count();
                let whole = found.filter(|(from, to)| to - from == call);
                if whole.is_some() {
                    asked.get_or_insert(at - made.call_s);
                }
                let theirs = whole.map(|(from, to)| (from as u16, to as u16));
                let finished = theirs.map_or(Finished::No, |_| Finished::Yes);
                with.says(&line, finished, theirs);
            } else if line.r#final
                && parted.is_none()
                && named
                && asked.is_some()
                && found.is_some()
            {
                parted = Some(at - made.call_s);
                cut = words.join(" ");
            }
        }
        if parted.is_some() {
            break;
        }
        let next = began + Duration::from_millis(20 * (n as u64 + 1));
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let s = |one: Option<f64>| one.map_or("never".to_owned(), |one| format!("{one:.1}"));
    format!(
        "MADE {} | {} | {} | {cut:?}",
        made.name,
        s(asked),
        s(parted)
    )
}

/// A reader that knows what is in the recording, so that these rooms can be tried where there is no key: by the sound itself it finds where
/// in the recording it is. It tells what comes behind the first `after` bytes of what it `heard`: for good if `settled`, also that there was no
/// word in it.
fn knows(
    made: &Made,
    sound: &[u8],
    heard: &[u8],
    (after, settled): (usize, bool),
) -> Option<String> {
    const MARK: usize = 1_280;
    let loud = |at: &usize| {
        heard[*at..*at + MARK]
            .iter()
            .any(|byte| *byte > 40 && *byte < 216)
    };
    let at = (0..heard.len().saturating_sub(MARK))
        .step_by(640)
        .find(loud)?;
    let there = (0..sound.len() - MARK)
        .step_by(2)
        .find(|n| sound[*n..*n + MARK] == heard[at..at + MARK])?;
    let from = (there as f64 - at as f64) / 32_000.0;
    let to = from + heard.len() as f64 / 32_000.0;
    let after = after as f64 / 32_000.0;
    let words: Vec<_> = (made.words.iter())
        .filter(|(_, since, until, read)| *read && *since >= from && *until > from + after && *until <= to)
        .map(|(word, since, until, _)| serde_json::json!({"word": word, "punctuated_word": word, "start": since - from, "end": until - from}))
        .collect();
    let said: Vec<&str> = words
        .iter()
        .filter_map(|word| word["word"].as_str())
        .collect();
    Some(
        serde_json::json!({
            "type": "Results", "is_final": settled, "start": after, "duration": to - from - after,
            "channel": {"alternatives": [{"transcript": said.join(" "), "words": words}]},
        })
        .to_string(),
    )
}

/// Both of its doors, live and for a whole recording, as slow as the real ones.
fn knowing(made: &Made, runtime: &tokio::runtime::Runtime) -> crate::settings::Settings {
    let (made, sound) = (
        Arc::new(made.clone()),
        Arc::new(std::fs::read(&made.sound).unwrap()),
    );
    let bind = || runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let (lives, reads) = (bind(), bind());
    let (at, read_at) = (lives.local_addr().unwrap(), reads.local_addr().unwrap());
    let (one, its) = (made.clone(), sound.clone());
    runtime.spawn(async move {
        while let Ok((socket, _)) = lives.accept().await {
            let (made, sound) = (one.clone(), its.clone());
            tokio::spawn(async move {
                let Ok(mut socket) = tokio_tungstenite::accept_async(socket).await else {
                    return;
                };
                let (mut heard, mut told, mut settled) = (Vec::new(), 0, 0);
                let mut read_by = tokio::time::Instant::now();
                while let Some(Ok(frame)) = socket.next().await {
                    let Frame::Binary(more) = frame else { continue };
                    heard.extend_from_slice(&more);
                    read_by = in_a_room::reads_live(read_by, more.len()).await;
                    if heard.len() - told >= 16_000 {
                        told = heard.len();
                        // Every few seconds it is through with a piece, as the real one.
                        let piece = (settled, told - settled >= 3 * 32_000);
                        settled = if piece.1 { told } else { settled };
                        if let Some(said) = knows(&made, &sound, &heard, piece) {
                            let _ = socket.send(Frame::text(said)).await;
                        }
                    }
                }
            });
        }
    });
    runtime.spawn(async move {
        while let Ok((mut socket, _)) = reads.accept().await {
            let (made, sound) = (made.clone(), sound.clone());
            tokio::spawn(async move {
                let (mut got, mut piece) = (Vec::new(), vec![0; 65_536]);
                while let Ok(read @ 1..) = socket.read(&mut piece).await {
                    got.extend_from_slice(&piece[..read]);
                    let spoken = spoken_in(&got);
                    if spoken > 0
                        && got.len() >= spoken
                        && got.windows(4).take(2_000).any(|four| four == b"data")
                    {
                        let wanted = String::from_utf8_lossy(&got[..got.len().min(2_000)])
                            .split("content-length: ")
                            .nth(1)
                            .and_then(|rest| rest.lines().next()?.parse::<usize>().ok());
                        let head = got
                            .windows(4)
                            .position(|four| four == b"\r\n\r\n")
                            .unwrap_or(0)
                            + 4;
                        if wanted.is_some_and(|wanted| got.len() >= head + wanted) {
                            in_a_room::reads_whole(spoken).await;
                            let said = knows(&made, &sound, &got[head + 44..], (0, true))
                                .unwrap_or_default();
                            let _ = socket.write_all(read_whole(&said).as_bytes()).await;
                            break;
                        }
                    }
                }
            });
        }
    });
    let service = |address: String| Service {
        address,
        key: "the-key".into(),
        signs: "Bearer",
        language: "en".into(),
        terms: Vec::new(),
        path: "listen",
        near: Default::default(),
    };
    crate::settings::Settings {
        live: service(format!("ws://{at}/listen")),
        by: HeardBy::Parakeet,
        talk: Some(service(format!("ws://{at}/called"))),
        whole: service(format!("http://{read_at}/listen")),
        also: None,
    }
}

/// `EAR_WHOLE=played`: with settings too, a whole recording is read by the reader that knows, as fast as the real one was measured, so that
/// nothing goes to that address. By a live reader it would take 24 s for 30, and what is asked about here would come late for that alone.
/// `EAR_ROOMS`: the folder with `rooms.json`. `EAR_SETTINGS`: the voice's settings, and `EAR_KEY` the file with its key; without them the
/// reader that knows.
#[test]
#[ignore = "it wants recordings, and readers behind a key"]
fn made_voices_in_a_room() {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let folder = var("EAR_ROOMS").expect("EAR_ROOMS");
    let mut rooms: Vec<Made> =
        serde_json::from_slice(&std::fs::read(folder.join("rooms.json")).unwrap()).unwrap();
    // Made on another computer, they lie beside their list.
    for room in &mut rooms {
        let beside = folder.join(room.sound.file_name().expect("a file"));
        if beside.is_file() {
            room.sound = beside;
        }
    }
    let whole_is_played = std::env::var("EAR_WHOLE").is_ok_and(|whole| whole == "played");
    let rooms = Arc::new(Mutex::new(rooms.into_iter()));
    let plays = [(); 4].map(|()| {
        let (rooms, settings, key) = (rooms.clone(), var("EAR_SETTINGS"), var("EAR_KEY"));
        thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            loop {
                let Some(made) = rooms.lock().unwrap().next() else {
                    return;
                };
                let set = match &settings {
                    Some(file) => {
                        let key = key.as_deref().map(Path::new);
                        let mut set = crate::settings::read(file, key, None).unwrap();
                        if whole_is_played {
                            set.whole = knowing(&made, &runtime).whole;
                            assert!(set.whole.address.starts_with("http://127.0.0.1:"));
                        }
                        set
                    }
                    None => knowing(&made, &runtime),
                };
                println!("{}", play(&made, Readers::Set(Box::new(set))));
            }
        })
    });
    for play in plays {
        play.join().unwrap();
    }
}
