//! A line that is over, read whole in one request: for a line whose live reading broke, and for the second reading of
//! one that was called. The live way takes sound hardly faster than it was spoken; this one took 0.91 s for a line of
//! 12 s (hear-m2 on #12831, 25 Dec).
use crate::{
    address::Address,
    ear::log,
    net,
    reading::LAST_WORDS,
    stream::Service,
    words::{Alternative, Sure, Word},
};
use futures_util::stream;
use pai_msgs::OtherReading;
use reqwest::{Body, header::HeaderValue};
use std::{
    future::Future,
    io,
    pin::pin,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const CONNECT: Duration = Duration::from_secs(5);
/// How long the service may send nothing.
pub(crate) const STALL: Duration = Duration::from_secs(10);
/// How long one whole reading may be silent, at most, and then some: a connection's time at the nearer server, then
/// at the relay the answer's beginning and one wait between two parts of it.
pub(crate) const MOST: Duration =
    Duration::from_secs(CONNECT.as_secs() + CONNECT.as_secs() + STALL.as_secs() + STALL.as_secs());

/// One request goes out in pieces of so many bytes, half a second of sound.
const PIECE: usize = 16_000;

/// When each part of a request was over.
struct Took {
    began: Instant,
    /// A connection was there, and the sound began to go out.
    connected: OnceLock<Duration>,
    /// The last piece was handed to the connection. How much of it all still waits on the way out isn't known.
    sent: OnceLock<Duration>,
    /// The service began to answer.
    answered: OnceLock<Duration>,
    /// Its answer was read: words, or that there are none.
    read: OnceLock<Duration>,
}

impl Took {
    fn new() -> Self {
        Self {
            began: Instant::now(),
            connected: OnceLock::new(),
            sent: OnceLock::new(),
            answered: OnceLock::new(),
            read: OnceLock::new(),
        }
    }

    fn now(&self, part: &OnceLock<Duration>) {
        let _ = part.set(self.began.elapsed());
    }

    /// For the journal: how long each part took, one after the other. What was never over has no number.
    fn told(&self) -> String {
        let mut since = Duration::ZERO;
        let mut part = |name: &str, at: Option<Duration>| {
            let took = at.map(|at| at.saturating_sub(std::mem::replace(&mut since, at)));
            took.map_or_else(
                || format!("{name} never"),
                |took| format!("{name} {} ms", took.as_millis()),
            )
        };
        let parts = [
            part("connected", self.connected.get().copied()),
            part("sent", self.sent.get().copied()),
            part("answered", self.answered.get().copied()),
            part("read", self.read.get().copied()),
        ];
        let all = self.began.elapsed().as_millis();
        format!("{}; {all} ms in all", parts.join(", "))
    }
}

/// One request, told to the journal as it is over: also one that nobody waits for any longer, which are the slowest.
struct Attempt {
    took: Arc<Took>,
    lasts: Duration,
    /// How it ended, unless it was read.
    ended: &'static str,
}

impl Drop for Attempt {
    fn drop(&mut self) {
        let line = format!(
            "a whole line of {:.1} s{}: {}",
            self.lasts.as_secs_f64(),
            self.ended,
            self.took.told()
        );
        log(&line);
        #[cfg(test)]
        tests::JOURNAL.with(|journal| journal.borrow_mut().push(line));
    }
}

/// `bytes` in pieces, as the connection takes them: the first is asked for once there is one.
fn body(bytes: Vec<u8>, took: Arc<Took>) -> Body {
    Body::wrap_stream(stream::unfold(
        (bytes, 0, took),
        |(bytes, at, took)| async move {
            took.now(&took.connected);
            if at == bytes.len() {
                return None;
            }
            let to = bytes.len().min(at + PIECE);
            if to == bytes.len() {
                took.now(&took.sent);
            }
            let piece = Ok::<_, io::Error>(bytes[at..to].to_vec());
            Some((piece, (bytes, to, took)))
        },
    ))
}

/// In which of two languages a line was read, and what the other reading had of the same sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfTwo {
    pub language: String,
    pub other: Option<OtherReading>,
}

/// What one reading had.
struct One {
    language: String,
    words: String,
    each: Vec<Word>,
    sure: Option<f64>,
}

/// The connection, kept between lines.
#[derive(Clone)]
pub struct Whole {
    pub(crate) address: Address,
    client: reqwest::Client,
    service: Service,
    /// Nobody has spoken to the sleeping lamp yet: no sound goes to the better reader from any of its clones.
    stays_here: Arc<AtomicBool>,
    /// Set, by any of its clones, as a part of an answer comes; whoever asks takes it back ([`Self::came`]).
    came: Arc<AtomicBool>,
    /// A second language spoken in this home: each line is read in both, and the surer reading is the line.
    also: Option<String>,
}

impl Whole {
    /// `service`'s address is the one that takes a whole recording, `https://…`.
    pub fn new(service: &Service) -> io::Result<Self> {
        url(service)?;
        signed(service)?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(net::tls()?)
            // No answer sends the sound anywhere else.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT)
            .read_timeout(STALL)
            .build()
            .map_err(|_| io::Error::other("speech to text: no web client"))?;
        Ok(Self {
            address: Address::default(),
            client,
            service: service.clone(),
            also: None,
            stays_here: Arc::default(),
            came: Arc::default(),
        })
    }

    /// Whether a part of an answer came since this was asked last: a slow reading is not a stuck one.
    pub fn came(&self) -> bool {
        self.came.swap(false, Ordering::Relaxed)
    }

    /// Whether sound is kept from the better reader for now. Asked at the one place where it would go there.
    pub fn stays_here(&self, stays: bool) {
        self.stays_here.store(stays, Ordering::Relaxed);
    }

    /// The same, for a home in which `also` is spoken too.
    pub fn and_in(mut self, also: Option<&str>) -> Self {
        self.also = also
            .filter(|also| *also != self.service.language)
            .map(str::to_owned);
        self
    }

    /// The first language, and the second where there is one.
    pub fn languages(&self) -> (&str, Option<&str>) {
        (&self.service.language, self.also.as_deref())
    }

    /// The words of `sound`, 16 kHz mono: none when it was read and there were none in it.
    pub async fn read(&self, sound: &[i16]) -> io::Result<Option<(String, Option<OfTwo>)>> {
        let first = self.read_in(&self.service, sound);
        let Some(also) = &self.also else {
            return Ok(first.await?.map(|one| (self.written(&one), None)));
        };
        let service = Service {
            language: also.clone(),
            ..self.service.clone()
        };
        // A reader told one language writes whatever it hears down as that, and how sure it is says only that something is wrong. The
        // two against each other say which it was: no number stands between them (hear-m2 on #13038, 28 Dec).
        let (first, second) = both(first, self.read_in(&service, sound)).await;
        let (one, other) = match (first, second) {
            (Ok(Some(first)), Ok(Some(second))) => {
                let surer = first.sure.zip(second.sure);
                if surer.is_some_and(|(first, second)| second > first) {
                    (second, Some(first))
                } else {
                    (first, Some(second))
                }
            }
            (Ok(Some(one)), Ok(None)) | (Ok(None), Ok(Some(one))) => (one, None),
            // Nothing was compared, so nobody says which language it is.
            (Ok(Some(one)), Err(_)) | (Err(_), Ok(Some(one))) => {
                return Ok(Some((self.written(&one), None)));
            }
            (Ok(None), Ok(None)) => return Ok(None),
            // The one that found none can't say so for the other.
            (Err(error), _) | (_, Err(error)) => return Err(error),
        };
        let words = self.written(&one);
        let other = other.and_then(|other| {
            Some(OtherReading {
                words: crate::line::kept(&other.words)?,
                language: other.language,
            })
        });
        let language = one.language;
        Ok(Some((words, Some(OfTwo { language, other }))))
    }

    /// Its words, with the lamp's name where the sound has it.
    fn written(&self, one: &One) -> String {
        self.address.timed(&one.each);
        self.address.write(&one.words, &one.each)
    }

    /// The words as they stand, in the first language, and each with its time in `sound`; none from a service that says no times.
    pub async fn heard(&self, sound: &[i16]) -> io::Result<(String, Vec<Word>)> {
        let one = self.read_in(&self.service, sound).await?;
        Ok(one.map_or_else(Default::default, |one| (one.words, one.each)))
    }

    /// The nearer server, while there is one, has as long for them as a connection has to open; then the relay's
    /// own address is asked.
    async fn read_in(&self, service: &Service, sound: &[i16]) -> io::Result<Option<One>> {
        if let Some((there, nearer)) = service.nearer() {
            let why = match tokio::time::timeout(CONNECT, self.read_at(&there, sound)).await {
                Ok(Ok(words)) => return Ok(words),
                // The lamp kept it here, so nobody was asked, and no server has failed.
                Ok(Err(error)) if error.kind() == io::ErrorKind::PermissionDenied => {
                    return Err(error);
                }
                Ok(Err(error)) => error.to_string(),
                Err(_) => "no whole line in time".to_owned(),
            };
            nearer.failed(&why);
        }
        self.read_at(service, sound).await
    }

    async fn read_at(&self, service: &Service, sound: &[i16]) -> io::Result<Option<One>> {
        let mut attempt = Attempt {
            took: Arc::new(Took::new()),
            lasts: Duration::from_micros(sound.len() as u64 * 1_000 / 16),
            ended: ", given up",
        };
        let read = self.asked(service, sound, &attempt.took).await;
        if read.is_ok() {
            attempt.took.now(&attempt.took.read);
        }
        attempt.ended = if read.is_ok() { "" } else { ", not read" };
        read
    }

    async fn asked(
        &self,
        service: &Service,
        sound: &[i16],
        took: &Arc<Took>,
    ) -> io::Result<Option<One>> {
        let failed = |why: &str| io::Error::other(format!("speech to text, a whole line: {why}"));
        if self.stays_here.load(Ordering::Relaxed) {
            let why = failed("asleep, only the room's own reader hears");
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, why));
        }
        let sound = wav(sound)?;
        let asked = (self.client.post(url(service)?))
            .header("authorization", signed(service)?)
            .header("content-type", "audio/wav")
            // With its length, as the service takes it, and not in chunks.
            .header("content-length", sound.len())
            .body(body(sound, took.clone()))
            .send();
        let answer = tokio::time::timeout(CONNECT + STALL, asked)
            .await
            .map_err(|_| failed("no answer in time"))?
            .map_err(|_| failed("no connection"))?;
        took.now(&took.answered);
        if !answer.status().is_success() {
            return Err(failed(&format!("HTTP {}", answer.status().as_u16())));
        }
        // Each part that comes is told (`came`): one that comes a byte at a time is slow, and not stuck.
        let (mut answer, mut body) = (answer, Vec::new());
        self.came.store(true, Ordering::Relaxed);
        while let Some(part) = answer
            .chunk()
            .await
            .map_err(|_| failed("the answer broke off"))?
        {
            self.came.store(true, Ordering::Relaxed);
            body.extend_from_slice(&part);
        }
        let mut answer: serde_json::Value =
            serde_json::from_slice(&body).map_err(|_| failed("no answer it can read"))?;
        let best: Alternative = serde_json::from_value(
            answer
                .pointer_mut("/results/channels/0/alternatives/0")
                .ok_or_else(|| failed("no answer it can read"))?
                .take(),
        )
        .map_err(|_| failed("no answer it can read"))?;
        let sure = best.sure().map(Sure::mean);
        let (words, each) = best.line();
        Ok((!words.is_empty()).then(|| One {
            language: service.language.clone(),
            words,
            each,
            sure,
        }))
    }
}

/// What `first` and `second` had. Once one of them has words, the other gets as long as a reader gets for its last words: whoever
/// called waits for the better words, and not for one that hangs. With none, there is nothing yet that anybody could go on with.
async fn both<T>(
    first: impl Future<Output = io::Result<Option<T>>>,
    second: impl Future<Output = io::Result<Option<T>>>,
) -> (io::Result<Option<T>>, io::Result<Option<T>>) {
    let words = |had: &io::Result<Option<T>>| had.as_ref().is_ok_and(Option::is_some);
    async fn rest<T>(read: bool, other: impl Future<Output = io::Result<T>>) -> io::Result<T> {
        if !read {
            return other.await;
        }
        let late = |_| io::Error::other("speech to text: the other language didn't come in time");
        tokio::time::timeout(LAST_WORDS, other)
            .await
            .map_err(late)?
    }
    let (mut first, mut second) = (pin!(first), pin!(second));
    tokio::select! {
        had = &mut first => {
            let other = rest(words(&had), second).await;
            (had, other)
        }
        had = &mut second => (rest(words(&had), first).await, had),
    }
}

/// The key as `service` wants it, kept out of every journal.
fn signed(service: &Service) -> io::Result<HeaderValue> {
    let mut key = HeaderValue::from_str(&format!("{} {}", service.signs, service.key))
        .map_err(|_| io::Error::other("speech to text: the key can't be sent"))?;
    key.set_sensitive(true);
    Ok(key)
}

/// Where `service` takes a whole recording, with what it is asked.
fn url(service: &Service) -> io::Result<String> {
    let asked = [
        ("model", "nova-3-general"),
        ("language", service.language.as_str()),
        ("smart_format", "true"),
    ];
    let terms = service.terms.iter().map(|term| ("keyterm", term.as_str()));
    let query = net::query(asked.into_iter().chain(terms));
    Ok(net::address(&service.address, &query, "https", "http")?.to_string())
}

/// `sound` as a WAV file.
fn wav(sound: &[i16]) -> io::Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut file = io::Cursor::new(Vec::with_capacity(44 + sound.len() * 2));
    let written = hound::WavWriter::new(&mut file, spec).and_then(|mut writer| {
        for sample in sound {
            writer.write_sample(*sample)?;
        }
        writer.finalize()
    });
    written.map_err(io::Error::other)?;
    Ok(file.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    thread_local! {
        /// What went to the journal of one test.
        pub static JOURNAL: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// Answers one request with `answer`; what it was sent comes back.
    async fn service(answer: String) -> (Service, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/listen", listener.local_addr().unwrap());
        let sent = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (mut got, mut piece) = (Vec::new(), [0; 4_096]);
            loop {
                let read = socket.read(&mut piece).await.unwrap();
                got.extend_from_slice(&piece[..read]);
                let head = got.windows(4).position(|four| four == b"\r\n\r\n");
                // The header, then a WAV file of ten samples.
                if read == 0 || head.is_some_and(|head| got.len() >= head + 4 + 44 + 20) {
                    break;
                }
            }
            socket.write_all(answer.as_bytes()).await.unwrap();
            got
        });
        let service = Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: vec!["Hey Lamp".into()],
            path: "listen",
            near: Default::default(),
        };
        (service, sent)
    }

    fn answer(status: &str, body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}")
    }

    async fn read(status: &str, body: &str) -> io::Result<Option<String>> {
        let (service, _sent) = service(answer(status, body)).await;
        let read = Whole::new(&service).unwrap().read(&[5; 10]).await;
        read.map(|read| read.map(|(words, _)| words))
    }

    /// A home with two languages: `answers` by the language asked, each a status and what that reader has with how sure it is.
    async fn in_two(
        answers: [(&'static str, &'static str, &'static str, f64); 2],
    ) -> io::Result<Option<(String, Option<OfTwo>)>> {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/listen", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (mut got, mut piece) = (Vec::new(), [0; 4_096]);
                while !got.ends_with(&[5, 0].repeat(10)) {
                    let read = socket.read(&mut piece).await.unwrap();
                    got.extend_from_slice(&piece[..read]);
                }
                let asked = String::from_utf8_lossy(&got).into_owned();
                let of = |one: &&(&str, &str, &str, f64)| {
                    asked.contains(&format!("&language={}&", one.0))
                };
                let (_, status, words, sure) = answers.iter().find(of).unwrap();
                let each: Vec<_> = (words.split_whitespace())
                    .map(|word| serde_json::json!({"word": word, "start": 0.1, "end": 0.2, "confidence": sure}))
                    .collect();
                let best = serde_json::json!({"transcript": words, "words": each});
                let body = serde_json::json!({"results": {"channels": [{"alternatives": [best]}]}});
                socket
                    .write_all(answer(status, &body.to_string()).as_bytes())
                    .await
                    .unwrap();
            }
        });
        let (mut asks, _) = service(String::new()).await;
        asks.address = address;
        Whole::new(&asks)
            .unwrap()
            .and_in(Some("vi"))
            .read(&[5; 10])
            .await
    }

    /// Beside words the other is waited for as long as for last words, whichever hangs; beside none, or one that broke, to its end.
    #[tokio::test]
    async fn a_reading_that_hangs_holds_back_none_that_came() {
        // None for one that broke, 0 for one that found no word.
        async fn after(ms: u64, read: Option<u8>) -> io::Result<Option<u8>> {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            let read = read.ok_or_else(|| io::Error::other("broke"))?;
            Ok((read != 0).then_some(read))
        }
        let case = |first: (u64, Option<u8>), second: (u64, Option<u8>), had, waited_ms| async move {
            let since = Instant::now();
            let (one, two) = both(after(first.0, first.1), after(second.0, second.1)).await;
            let of = |read: io::Result<Option<u8>>| read.ok().map(Option::unwrap_or_default);
            assert_eq!((of(one), of(two)), had);
            let waited = since.elapsed().as_millis();
            assert!(
                (waited_ms..waited_ms + 500).contains(&waited),
                "{waited} ms, not {waited_ms}"
            );
        };
        tokio::join!(
            case((100, Some(1)), (600, Some(2)), (Some(1), Some(2)), 600),
            case((100, Some(1)), (9_000, Some(2)), (Some(1), None), 1_100),
            case((9_000, Some(1)), (100, Some(2)), (None, Some(2)), 1_100),
            case((100, None), (2_000, Some(2)), (None, Some(2)), 2_000),
            case((100, Some(0)), (2_000, Some(2)), (Some(0), Some(2)), 2_000),
            case((2_000, Some(1)), (100, Some(0)), (Some(1), Some(0)), 2_000),
        );
    }

    /// In a home with two languages both readers have the line, and the surer one's words are the line's. At a tie it is the
    /// lamp's own language. One that broke off or has no word leaves it to the other, and where only one could say that there is none,
    /// nobody knows.
    #[tokio::test]
    async fn the_surer_of_two_languages_is_the_line() {
        const OK: &str = "200 OK";
        const BUSY: &str = "503 Busy";
        let other = |language: &str, words: &str| {
            Some(OtherReading {
                language: language.into(),
                words: words.into(),
            })
        };
        for (en, vi, line) in [
            (
                (OK, "Hey Lamp, may you roy", 0.6),
                (OK, "Mấy giờ rồi?", 0.97),
                Some(("Mấy giờ rồi?", "vi", other("en", "Hey Lamp, may you roy"))),
            ),
            (
                (OK, "Set a timer.", 1.0),
                (OK, "Xét ơ thai mơ.", 1.0),
                Some(("Set a timer.", "en", other("vi", "Xét ơ thai mơ."))),
            ),
            (
                (OK, "", 0.0),
                (OK, "Tắt đèn đi.", 0.4),
                Some(("Tắt đèn đi.", "vi", None)),
            ),
            (
                (OK, "Stop.", 0.5),
                (BUSY, "", 0.0),
                Some(("Stop.", "en", None)),
            ),
            (
                (BUSY, "", 0.0),
                (OK, "Dừng lại.", 0.5),
                Some(("Dừng lại.", "vi", None)),
            ),
            ((OK, "", 0.0), (OK, "", 0.0), None),
        ] {
            let read = in_two([("en", en.0, en.1, en.2), ("vi", vi.0, vi.1, vi.2)])
                .await
                .unwrap();
            let compared = en.0 == OK && vi.0 == OK;
            let line = line.map(|(words, language, other)| {
                let language = language.to_owned();
                (
                    words.to_owned(),
                    compared.then_some(OfTwo { language, other }),
                )
            });
            assert_eq!(read, line);
        }
        for (en, vi) in [((OK, ""), (BUSY, "")), ((BUSY, ""), (OK, ""))] {
            assert!(
                in_two([("en", en.0, en.1, 0.0), ("vi", vi.0, vi.1, 0.0)])
                    .await
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn the_whole_line_goes_as_one_recording_and_its_words_come_back() {
        let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":" Hey Lamp. "}]}]}}"#;
        let (service, sent) = service(answer("200 OK", body)).await;
        let whole = Whole::new(&service).unwrap();
        let words = whole.read(&[5; 10]).await.unwrap();
        assert_eq!(words, Some(("Hey Lamp.".to_owned(), None)));
        let sent = sent.await.unwrap();
        let text = String::from_utf8_lossy(&sent);
        let first = "POST /listen?model=nova-3-general&language=en&smart_format=true&keyterm=Hey%20Lamp HTTP/1.1";
        assert!(text.starts_with(first), "{text}");
        assert!(text.contains("authorization: Bearer the-key"));
        // 44 bytes before the ten samples. In chunks the service would have to do without its length.
        assert!(text.contains("content-length: 64"), "{text}");
        assert!(!text.contains("transfer-encoding"), "{text}");
        assert!(sent.ends_with(&[5, 0].repeat(10)));
    }

    /// Each part by itself, whatever the first one took; a part that was never over has none.
    #[tokio::test]
    async fn the_journal_tells_what_a_whole_line_took() {
        let took = Took::new();
        let ms = Duration::from_millis;
        took.connected.set(ms(400)).unwrap();
        took.sent.set(ms(430)).unwrap();
        let told = took.told();
        assert!(
            told.starts_with("connected 400 ms, sent 30 ms, answered never, read never; "),
            "{told}"
        );

        // A service that takes the line and thinks for a while.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (mut service, _) = service(String::new()).await;
        service.address = format!("http://{}/listen", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (mut got, mut piece) = (0, vec![0; 65_536]);
            while got < 96_044 {
                got += socket.read(&mut piece).await.unwrap();
            }
            tokio::time::sleep(ms(200)).await;
            let answer = answer(
                "200 OK",
                r#"{"results":{"channels":[{"alternatives":[{"transcript":"a"}]}]}}"#,
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
        });
        let whole = Whole::new(&service).unwrap();
        let read = whole.read(&[5; 48_000]).await;
        assert_eq!(read.unwrap().unwrap().0, "a");
        let journal = JOURNAL.with(RefCell::take);
        let [line] = &journal[..] else {
            panic!("{journal:?}");
        };
        assert!(
            line.starts_with("a whole line of 3.0 s: connected "),
            "{line}"
        );
        assert!(!line.contains("never"), "{line}");
        let answered = line.split("answered ").nth(1).unwrap();
        let answered: u64 = answered.split(' ').next().unwrap().parse().unwrap();
        assert!(answered >= 150, "{line}");

        // One that takes the line and says nothing: whoever waited goes on without it, and it has its line all the same.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        service.address = format!("http://{}/listen", listener.local_addr().unwrap());
        let waits = tokio::time::timeout(ms(300), whole.read_at(&service, &[5; 48_000]));
        assert!(waits.await.is_err());
        let journal = JOURNAL.with(RefCell::take);
        let [line] = &journal[..] else {
            panic!("{journal:?}");
        };
        assert!(
            line.starts_with("a whole line of 3.0 s, given up: connected "),
            "{line}"
        );
        assert!(line.contains(", answered never, read never; "), "{line}");
    }

    #[tokio::test]
    async fn no_words_in_it_and_no_reading_of_it_are_two_answers() {
        let none = r#"{"results":{"channels":[{"alternatives":[{"transcript":""}]}]}}"#;
        assert_eq!(read("200 OK", none).await.unwrap(), None);
        for (status, body, why) in [
            ("503 Busy", none, "HTTP 503"),
            ("307 Elsewhere", none, "HTTP 307"),
            ("200 OK", "{}", "no answer it can read"),
            ("200 OK", "not json", "no answer it can read"),
        ] {
            let error = read(status, body).await.unwrap_err().to_string();
            assert_eq!(error, format!("speech to text, a whole line: {why}"));
        }
    }

    /// A nearer server reads the line while it can; one that can't costs the line nothing but time.
    #[tokio::test]
    async fn the_relays_own_address_stands_behind_the_nearer_server() {
        let body = |words: &str| {
            format!(
                r#"{{"results":{{"channels":[{{"alternatives":[{{"transcript":"{words}"}}]}}]}}}}"#
            )
        };
        for (status, words) in [
            ("200 OK", "there"),
            ("503 Busy", "own"),
            ("404 None", "own"),
        ] {
            let (own, _sent) = service(answer("200 OK", &body("own"))).await;
            let (there, asked) = service(answer(status, &body("there"))).await;
            let now = pai_msgs::RelayNear {
                read_us: 1,
                listening: there.address.strip_suffix("/listen").map(str::to_owned),
                ..Default::default()
            };
            own.near.told(pai_ipc::near::Service::Listening, &now);
            let read = Whole::new(&own).unwrap().read(&[5; 10]).await;
            assert_eq!(read.unwrap().unwrap().0, words, "{status}");
            assert_eq!(own.nearer().is_some(), words == "there", "{status}");
            let asked = String::from_utf8_lossy(&asked.await.unwrap()).into_owned();
            assert!(asked.starts_with("POST /listen?model="), "{asked}");
        }
    }

    /// What a sleeping lamp keeps from the better reader is no failure of the nearer server's: it was, and from its second waking on the test
    /// lamp's own reader was asked at the far address too, too late for a short "Hey Lamp." (#13080, 29 Dec).
    #[tokio::test]
    async fn a_line_kept_in_the_lamp_leaves_the_nearer_server_named() {
        let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"there"}]}]}}"#;
        let (own, _own) = service(answer("200 OK", body)).await;
        let (there, asked) = service(answer("200 OK", body)).await;
        let now = pai_msgs::RelayNear {
            read_us: 1,
            listening: there.address.strip_suffix("/listen").map(str::to_owned),
            ..Default::default()
        };
        own.near.told(pai_ipc::near::Service::Listening, &now);
        let whole = Whole::new(&own).unwrap();
        whole.stays_here(true);
        let error = whole.read(&[5; 10]).await.unwrap_err().to_string();
        assert_eq!(
            error,
            "speech to text, a whole line: asleep, only the room's own reader hears"
        );
        assert!(!asked.is_finished(), "nobody was asked");
        assert!(own.nearer().is_some());
        whole.stays_here(false);
        assert_eq!(whole.read(&[5; 10]).await.unwrap().unwrap().0, "there");
    }
}
