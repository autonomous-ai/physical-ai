//! One line's way from sound to words: live while it is said, and whole in one request when the live reading broke or
//! doesn't answer. Every line that is over gets exactly one [`Told::Read`], so nobody waits for a time.
use crate::{
    line::Read,
    stream::{Said, Stream},
    whole::Whole,
    words::Words,
};
use std::time::Duration;
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{Instant, sleep_until, timeout_at},
};

/// How long the live reading may take for its last words, the same as `pai-voice` gives it. Then the line is read
/// whole. At a pause nobody waits longer either.
const LAST_WORDS: Duration = Duration::from_secs(1);

/// What the line brings. The sender gone without [`Sound::Over`] is a line nobody may read: the senses shut.
#[derive(Debug)]
pub enum Sound {
    Heard(Vec<i16>),
    /// The person pauses since `since_us`: what has been said so far is asked for. A line that was `called` will be
    /// read again whole, and that begins here: if nobody speaks after the pause, this is all of it.
    Pause {
        since_us: u64,
        called: bool,
    },
    /// They went on.
    Speaks,
    Over,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The settled words so far.
    Grew(String),
    /// All that was said by the pause since then; none when there are no words, or speech to text didn't tell in time.
    Paused(u64, Option<String>),
    /// The line is over and this is how its reading went. The last.
    Read(Read),
    /// As [`Told::Read`], of a line that was read whole in one request.
    Whole(Read),
    /// For the journal: why it wasn't read live to its end.
    Broke(String),
}

/// A second reading begun at a pause; empty when there is none. Let go of, it ends.
pub type Ahead = JoinSet<(Read, Option<String>)>;

/// A pause whose words are asked for.
#[derive(Clone, Copy)]
struct Pause {
    since_us: u64,
    /// The sound sent by then, in seconds.
    sent: f64,
    by: Instant,
}

/// Reads one line, and gives its sound back: it may be read again, and that may have begun. None when the senses shut. `live` is a connection opened before it began; none when there was none in time.
pub async fn read(
    mut live: Option<Stream>,
    whole: &Whole,
    mut sounds: mpsc::UnboundedReceiver<Sound>,
    mut told: impl FnMut(Told),
) -> Option<(Vec<i16>, Ahead)> {
    let (mut sound, mut words) = (Vec::new(), Words::default());
    let mut ahead = Ahead::new();
    if live.is_none() {
        told(Told::Broke("no live connection as it began".into()));
    }
    let mut pause = None;
    // They are quiet since a pause all of whose words are here: these are the line's words.
    let mut said_all = false;
    loop {
        // What it was asked at a pause is here, or won't come.
        if let Some(Pause { since_us, sent, by }) = pause {
            let here = live.is_some() && words.covers(sent);
            if here || live.is_none() || by <= Instant::now() {
                let words = words.settled().filter(|_| here);
                told(Told::Paused(since_us, words.map(str::to_owned)));
                (pause, said_all) = (None, here);
            }
        }
        let by = pause
            .as_ref()
            .map_or_else(Instant::now, |pause: &Pause| pause.by);
        tokio::select! {
            () = sleep_until(by), if pause.is_some() => {}
            next = sounds.recv() => {
                let taken = match next {
                    None => return None,
                    Some(Sound::Over) => break,
                    Some(Sound::Speaks) => {
                        (pause, said_all) = (None, false);
                        ahead = Ahead::new();
                        true
                    }
                    Some(Sound::Pause { since_us, called }) => {
                        if called {
                            let (whole, sound) = (whole.clone(), sound.clone());
                            ahead.spawn(async move { whole_read(&whole, &sound).await });
                        }
                        let asked = live.as_mut().is_none_or(Stream::ask);
                        let sent = live.as_ref().map_or(0.0, Stream::sent);
                        let by = Instant::now() + LAST_WORDS;
                        pause = Some(Pause { since_us, sent, by });
                        asked
                    }
                    Some(Sound::Heard(samples)) => {
                        sound.extend_from_slice(&samples);
                        live.as_mut().is_none_or(|live| live.hear(&samples))
                    }
                };
                if !taken {
                    told(broke(&mut live, "speech to text takes no more sound".into()));
                }
            }
            said = next(&mut live) => match said {
                Ok(heard) => {
                    if words.add(heard) && let Some(words) = words.settled() {
                        told(Told::Grew(words.to_owned()));
                    }
                }
                Err(why) => told(broke(&mut live, why)),
            }
        }
    }
    if let Some(mut stream) = live.take() {
        let by = Instant::now() + LAST_WORDS;
        // What it heard already may be all there is; else it is asked for the rest.
        let said_all = said_all && words.is_settled();
        let mut why = (!said_all && !words.covers(stream.sent()) && !stream.ask())
            .then(|| "speech to text takes no more sound".to_owned());
        while !said_all && why.is_none() && !words.covers(stream.sent()) {
            match timeout_at(by, stream.said()).await {
                Ok(Some(Said::Heard(heard))) => {
                    words.add(heard);
                }
                Ok(Some(Said::Gone(gone))) => why = Some(gone),
                Ok(None) => why = Some("speech to text is gone".into()),
                Err(_) => why = Some("no last words in time".into()),
            }
        }
        match why {
            None => {
                stream.close();
                let words = words.settled().map(str::to_owned);
                told(Told::Read(words.map_or(Read::Nothing, Read::Words)));
                return Some((sound, ahead));
            }
            Some(why) => told(broke(&mut Some(stream), why)),
        }
    }
    let (read, why) = whole_read(whole, &sound).await;
    if let Some(why) = why {
        told(Told::Broke(why));
    }
    told(Told::Whole(read));
    Some((sound, ahead))
}

/// The live reading is over before its line is, and `why`: a nearer server isn't asked for the next one.
fn broke(live: &mut Option<Stream>, why: String) -> Told {
    if let Some(stream) = live.take() {
        stream.failed(&why);
    }
    Told::Broke(why)
}

/// Reads a whole line in one request, and says why when it couldn't.
pub async fn whole_read(whole: &Whole, sound: &[i16]) -> (Read, Option<String>) {
    match whole.read(sound).await {
        Ok(Some(words)) => (Read::Words(words), None),
        Ok(None) => (Read::Nothing, None),
        Err(error) => (Read::Failed, Some(error.to_string())),
    }
}

/// The live reading's next result, or why there is none any more. With no live reading, never.
async fn next(live: &mut Option<Stream>) -> Result<crate::words::Heard, String> {
    match live {
        None => std::future::pending().await,
        Some(stream) => match stream.said().await {
            Some(Said::Heard(heard)) => Ok(heard),
            Some(Said::Gone(why)) => Err(why),
            None => Err("speech to text is gone".into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::Service;
    use futures_util::{SinkExt, StreamExt};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use tokio_tungstenite::tungstenite::Message;

    fn service(address: String) -> Service {
        Service {
            address,
            key: "the-key".into(),
            language: "en".into(),
            terms: Vec::new(),
            path: "listen",
            near: Default::default(),
        }
    }

    /// How the live service behaves: it gives these words at each `Finalize`, in turn, and after the last does this.
    #[derive(Clone, Copy, PartialEq)]
    enum Then {
        Stays,
        Closes,
        Hangs,
    }

    async fn live(answers: &'static [&'static str], then: Then) -> Stream {
        let address = live_at(answers, then).await;
        Stream::open(&service(address)).await.unwrap()
    }

    async fn live_at(answers: &'static [&'static str], then: Then) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/listen", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            let (mut samples, mut from, mut answers) = (0, 0.0, answers.iter());
            while let Some(Ok(message)) = socket.next().await {
                match message {
                    Message::Binary(sound) => samples += sound.len() / 2,
                    Message::Text(text) if text.contains("Finalize") => {
                        let Some(words) = answers.next() else {
                            match then {
                                Then::Closes => return,
                                Then::Stays | Then::Hangs => continue,
                            }
                        };
                        let to = samples as f64 / 16_000.0;
                        let result = serde_json::json!({
                            "type": "Results", "is_final": true, "from_finalize": true,
                            "start": from, "duration": to - from,
                            "channel": {"alternatives": [{"transcript": words}]},
                        });
                        from = to;
                        let result = Message::text(result.to_string());
                        socket.send(result).await.unwrap();
                    }
                    _ => {}
                }
            }
        });
        address
    }

    /// The service for whole lines: it answers each request with `status` and `words`.
    async fn whole(status: &'static str, words: &'static str) -> Whole {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/whole", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (mut got, mut piece) = (0, [0; 65_536]);
                // A second of sound and more.
                while got < 32_000 {
                    got += socket.read(&mut piece).await.unwrap();
                }
                let body = serde_json::json!({"results": {"channels": [{"alternatives": [{"transcript": words}]}]}})
                    .to_string();
                let length = body.len();
                let answer = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
                );
                let _ = socket.write_all(answer.as_bytes()).await;
            }
        });
        Whole::new(&service(address)).unwrap()
    }

    /// A line of two seconds with a pause after the first.
    async fn line(live: Option<Stream>, whole: &Whole) -> Vec<Told> {
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        let mut all = Vec::new();
        let speaks = async {
            for part in 0..2 {
                if part == 1 {
                    says.send(Sound::Speaks).unwrap();
                }
                for _ in 0..50 {
                    says.send(Sound::Heard(vec![9; 320])).unwrap();
                }
                if part == 0 {
                    says.send(Sound::Pause {
                        since_us: 7,
                        called: false,
                    })
                    .unwrap();
                    // They go on once the words by the pause are told.
                    while !matches!(all.last(), Some(Told::Paused(..))) {
                        all.push(told.recv().await.unwrap());
                    }
                }
            }
            says.send(Sound::Over).unwrap();
        };
        let reads = read(live, whole, sounds, |one| tells.send(one).unwrap());
        tokio::join!(speaks, reads);
        drop(tells);
        while let Some(one) = told.recv().await {
            all.push(one);
        }
        all
    }

    fn words(words: &str) -> Told {
        Told::Read(Read::Words(words.into()))
    }

    #[tokio::test]
    async fn a_line_grows_at_its_pause_and_is_read_live_to_its_end() {
        let whole = whole("500 Not asked", "").await;
        let live = live(&["Hey Lamp,", "what time is it?"], Then::Stays).await;
        assert_eq!(
            line(Some(live), &whole).await,
            [
                Told::Grew("Hey Lamp,".into()),
                Told::Paused(7, Some("Hey Lamp,".into())),
                words("Hey Lamp, what time is it?")
            ]
        );
    }

    /// They said nothing since the pause, so its words are the line's, and nobody is asked again: this service would
    /// give more.
    #[tokio::test]
    async fn a_line_over_in_its_pause_has_the_words_it_had_there() {
        let whole = whole("500 Not asked", "").await;
        let live = live(&["Hey Lamp.", "not asked for"], Then::Stays).await;
        let (says, sounds) = mpsc::unbounded_channel();
        let (tells, mut told) = mpsc::unbounded_channel();
        says.send(Sound::Heard(vec![9; 16_000])).unwrap();
        says.send(Sound::Pause {
            since_us: 7,
            called: false,
        })
        .unwrap();
        let reads = read(Some(live), &whole, sounds, |one| tells.send(one).unwrap());
        let ends = async {
            while !matches!(told.recv().await, Some(Told::Paused(7, Some(_)))) {}
            says.send(Sound::Heard(vec![0; 6_400])).unwrap();
            says.send(Sound::Over).unwrap();
            told.recv().await
        };
        let (last, _) = tokio::join!(ends, reads);
        assert_eq!(last, Some(words("Hey Lamp.")));
    }

    #[tokio::test]
    async fn a_sound_with_no_words_is_read_and_has_none() {
        let whole = whole("500 Not asked", "").await;
        let live = live(&["", ""], Then::Stays).await;
        assert_eq!(
            line(Some(live), &whole).await,
            [Told::Paused(7, None), Told::Read(Read::Nothing)]
        );
    }

    #[tokio::test]
    async fn a_live_reading_that_breaks_or_hangs_is_read_whole() {
        let whole = whole("200 OK", "Hey Lamp, what time is it?").await;
        let all = "Hey Lamp, what time is it?";
        for (then, why) in [
            (Then::Closes, "speech to text"),
            (Then::Hangs, "no last words in time"),
        ] {
            let told = line(Some(live(&["Hey Lamp,"], then).await), &whole).await;
            let [Told::Grew(_), Told::Paused(..), Told::Broke(broke), last] = &told[..] else {
                panic!("{told:?}")
            };
            assert!(broke.starts_with(why), "{broke}");
            assert_eq!(last, &Told::Whole(Read::Words(all.into())));
        }
        let told = line(None, &whole).await;
        assert!(
            matches!(&told[..], [Told::Broke(_), Told::Paused(7, None), Told::Whole(Read::Words(last))] if last == all)
        );
    }

    #[tokio::test]
    async fn a_line_nobody_could_read_says_so() {
        let whole = whole("503 Busy", "").await;
        let told = line(None, &whole).await;
        assert_eq!(told.last(), Some(&Told::Whole(Read::Failed)));
        assert_eq!(told.len(), 4);
    }

    #[tokio::test]
    async fn a_line_the_senses_shut_on_is_told_nothing_of() {
        let whole = whole("200 OK", "My secret").await;
        let (says, sounds) = mpsc::unbounded_channel();
        says.send(Sound::Heard(vec![9; 320])).unwrap();
        drop(says);
        let live = live(&["My secret"], Then::Stays).await;
        read(Some(live), &whole, sounds, |told| panic!("{told:?}")).await;
    }

    /// A nearer server that breaks off, or never tells a line's last words, isn't given the next line.
    #[tokio::test]
    async fn a_nearer_server_that_breaks_in_a_line_is_left() {
        let whole = whole("200 OK", "Hey Lamp.").await;
        for (then, answers, left) in [
            (Then::Closes, &["Hey Lamp,"][..], true),
            (Then::Hangs, &["Hey Lamp,"], true),
            (Then::Stays, &["Hey Lamp,", "hello."], false),
        ] {
            let there = live_at(answers, then).await;
            let service = service("ws://127.0.0.1:1/listen".into());
            let base = there.strip_suffix("/listen").unwrap();
            let now = pai_msgs::RelayNear {
                read_us: 1,
                listening: Some(base.replacen("ws", "http", 1)),
                ..Default::default()
            };
            let listening = pai_ipc::near::Service::Listening;
            service.near.told(listening, &now);
            let live = Stream::open(&service).await.unwrap();
            let told = line(Some(live), &whole).await;
            assert!(matches!(told.last(), Some(Told::Read(_) | Told::Whole(_))));
            assert_eq!(service.nearer().is_none(), left);
        }
    }
}
