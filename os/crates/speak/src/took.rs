//! What one request for a sentence's sound took, part by part, for the journal: never its words, nor where it was asked.
use crate::service::{Fault, Provider};
use futures_util::stream;
use reqwest::Body;
use std::{
    fmt, io,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

/// When each part was over.
#[derive(Debug)]
struct Times {
    began: Instant,
    /// A connection took the words: at once if it was kept, and a new one once it is open.
    connected: OnceLock<Duration>,
    /// The service began to answer.
    answered: OnceLock<Duration>,
    /// The first of its sound was here.
    first: OnceLock<Duration>,
    /// So was the last.
    whole: OnceLock<Duration>,
}

/// One request, told to the journal as it is over, also when nobody waits for it any longer.
#[derive(Debug)]
pub struct Took {
    times: Arc<Times>,
    letters: usize,
    asked: Asked,
    ended: Option<Fault>,
}

/// Who was asked, and how.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    pub provider: Provider,
    pub nearer: bool,
    /// For the second time, on a connection of its own.
    pub again: bool,
}

impl Took {
    pub fn new(asked: Asked, letters: usize) -> Self {
        Self {
            times: Arc::new(Times {
                began: Instant::now(),
                connected: OnceLock::new(),
                answered: OnceLock::new(),
                first: OnceLock::new(),
                whole: OnceLock::new(),
            }),
            letters,
            asked,
            ended: None,
        }
    }

    /// `text` as a request's body, which is asked for once there is a connection.
    pub fn body(&self, text: String) -> Body {
        let times = self.times.clone();
        Body::wrap_stream(stream::once(async move {
            times.now(&times.connected);
            Ok::<_, io::Error>(text)
        }))
    }

    pub fn answered(&self) {
        self.times.now(&self.times.answered);
    }

    /// Some of its sound came.
    pub fn sounds(&self) {
        self.times.now(&self.times.first);
    }

    pub fn whole(&self) {
        self.times.now(&self.times.whole);
    }

    pub fn failed(&mut self, why: Fault) {
        self.ended = Some(why);
    }
}

impl Times {
    fn now(&self, part: &OnceLock<Duration>) {
        let _ = part.set(self.began.elapsed());
    }
}

/// Each part's own time, one after the other: `never` for one that was never over.
impl fmt::Display for Took {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Asked {
            provider,
            nearer,
            again,
        } = self.asked;
        let provider = format!("{provider:?}").to_lowercase();
        let (nearer, again) = (
            if nearer { ", nearer" } else { "" },
            if again { ", again" } else { "" },
        );
        write!(f, "{} letters from {provider}{nearer}{again}", self.letters)?;
        match self.ended {
            Some(why) => write!(f, ", {why:?}")?,
            None if self.times.whole.get().is_none() => f.write_str(", given up")?,
            None => {}
        }
        let mut since = Duration::ZERO;
        for (at, (name, part)) in [
            ("connected", &self.times.connected),
            ("answered", &self.times.answered),
            ("first sound", &self.times.first),
            ("whole", &self.times.whole),
        ]
        .into_iter()
        .enumerate()
        {
            f.write_str(if at == 0 { ": " } else { ", " })?;
            match part.get() {
                None => write!(f, "{name} never")?,
                Some(&over) => {
                    let took = over.saturating_sub(std::mem::replace(&mut since, over));
                    write!(f, "{name} {} ms", took.as_millis())?;
                }
            }
        }
        write!(f, "; {} ms in all", self.times.began.elapsed().as_millis())
    }
}

impl Drop for Took {
    fn drop(&mut self) {
        eprintln!("pai-speak: {self}");
        #[cfg(test)]
        tests::JOURNAL.with(|journal| journal.borrow_mut().push(self.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::{Service, Setting};
    use std::cell::RefCell;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    thread_local! {
        /// What went to the journal of one test.
        pub static JOURNAL: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// A service that takes each request whole, thinks for 100 ms and says `answer`; with none it says nothing.
    async fn service(answer: Option<&'static str>) -> Service {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let (mut got, mut some) = (Vec::new(), [0; 4_096]);
                    while !got.ends_with(b"}}") {
                        let read = socket.read(&mut some).await.unwrap();
                        got.extend(&some[..read]);
                    }
                    let head = String::from_utf8(got).unwrap().to_lowercase();
                    assert!(head.contains("content-length: ") && !head.contains("chunked"));
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    match answer {
                        Some(answer) => socket.write_all(answer.as_bytes()).await.unwrap(),
                        None => std::future::pending().await,
                    }
                });
            }
        });
        Service::new(Setting {
            provider: Provider::ElevenLabs,
            base_url,
            key: "the-key".into(),
            voice: "Rachel".into(),
            model: "a-model".into(),
            speed: 1.0,
        })
        .unwrap()
    }

    /// How long `part` took by the journal's `line`, in milliseconds.
    fn ms(line: &str, part: &str) -> u64 {
        let from = line.split(&format!("{part} ")).nth(1).unwrap();
        from.split(' ').next().unwrap().parse().unwrap()
    }

    #[tokio::test]
    async fn the_journal_tells_what_each_request_took_and_how_it_ended() {
        let whole =
            "HTTP/1.1 200 OK\r\ncontent-type: audio/pcm\r\ncontent-length: 4\r\n\r\n\x01\0\x02\0";
        let voice = service(Some(whole)).await;
        let mut sound = voice.say("Tea is ready.").await.unwrap();
        while sound.next().await.unwrap().is_some() {}
        let refused = "HTTP/1.1 429 Too Many Requests\r\ncontent-length: 0\r\n\r\n";
        let busy = service(Some(refused)).await;
        assert!(busy.say_anew("Tea.").await.is_err());
        let silent = service(None).await;
        let waits = tokio::time::timeout(Duration::from_millis(200), silent.say("Tea."));
        assert!(waits.await.is_err());

        let journal = JOURNAL.with(RefCell::take);
        let [said, refused, silent] = &journal[..] else {
            panic!("{journal:?}");
        };
        assert!(said.starts_with("13 letters from elevenlabs: connected "));
        assert!(
            ms(said, "answered") >= 90 && ms(said, "whole") < 90,
            "{said}"
        );
        assert!(refused.starts_with("4 letters from elevenlabs, again, Refused(429): connected "));
        assert!(refused.contains(", first sound never, whole never; "));
        assert!(silent.starts_with("4 letters from elevenlabs, given up: connected "));
        assert!(silent.contains(", answered never, "), "{silent}");
        for line in &journal {
            assert!(!line.contains("Tea") && !line.contains("key") && !line.contains("127."));
        }
    }
}
