//! The voices the lamp can speak in, the first that can: a sentence the first can't make is made by
//! the next, so that no sentence of an answer is lost and the lamp isn't silent.
//!
//! An answer keeps the voice it goes on in: once one couldn't make a sentence of it, the later ones
//! go to the next at once, and don't wait for the first again. The next answer begins with the first.
use crate::{
    keep::Keep,
    lift::{Lift, lifted},
    service::{Fault, Provider, Service, Sound, has_words},
};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};
use tokio::{
    runtime::{Builder, Handle},
    task::JoinSet,
    time::{Duration, Instant, timeout_at},
};

/// What became of a part of an ask's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Made {
    Sound(Vec<i16>),
    /// That was all of it.
    Whole,
    /// This voice couldn't begin it, and none of the ask is said in it from here on.
    Passed(Provider, Fault),
    /// No voice could make it, or the one that did broke off in its middle.
    Lost(Fault),
}

/// [`Made`], of part `nth` of the ask `ask`.
#[derive(Debug, PartialEq, Eq)]
pub struct News {
    pub ask: String,
    pub nth: usize,
    pub made: Made,
}

/// Where the services are asked: one thread, for as long as the program runs.
pub fn runtime() -> io::Result<Handle> {
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let on = runtime.handle().clone();
    std::thread::Builder::new()
        .name("speak-services".to_owned())
        .spawn(move || runtime.block_on(std::future::pending::<()>()))?;
    Ok(on)
}

/// The sound of one ask's words being made: with it gone, so are its requests.
pub struct Making {
    ask: String,
    voices: Arc<Vec<Arc<Service>>>,
    /// Which of them this ask is spoken in.
    speaks: Arc<AtomicUsize>,
    news: mpsc::Sender<News>,
    on: Handle,
    keep: Option<Keep>,
    parts: JoinSet<()>,
}

impl Making {
    pub fn new(
        ask: &str,
        voices: Arc<Vec<Arc<Service>>>,
        news: mpsc::Sender<News>,
        on: Handle,
    ) -> Self {
        Self {
            ask: ask.to_owned(),
            voices,
            speaks: Arc::default(),
            news,
            on,
            keep: None,
            parts: JoinSet::new(),
        }
    }

    /// Words whose sound is in `keep` are said from there: at once in the voice they were made in, and in
    /// any other's place once no voice can make them.
    pub fn keeping(self, keep: Option<Keep>) -> Self {
        Self { keep, ..self }
    }

    /// Make the sound of part `nth`. Parts are made at the same time, so that each is ready as the
    /// one before it ends.
    pub fn make(&mut self, nth: usize, words: String) {
        let (voices, speaks) = (self.voices.clone(), self.speaks.clone());
        let (ask, news, keep) = (self.ask.clone(), self.news.clone(), self.keep.clone());
        self.parts.spawn_on(
            async move {
                let tell = |made| {
                    let ask = ask.clone();
                    // Nobody listens any more: the program is ending.
                    let _ = news.send(News { ask, nth, made });
                };
                let kept = keep.as_ref().and_then(|keep| {
                    keep.sound(&words, voices.get(speaks.load(Ordering::Relaxed))?)
                });
                if let Some(sound) = kept {
                    tell(Made::Sound(lifted(&sound)));
                    return tell(Made::Whole);
                }
                let end = match begin(&voices, &speaks, &words, &tell).await {
                    Ok((voice, mut sound, mut next)) => {
                        let mut lift = Lift::default();
                        loop {
                            let loud = match &next {
                                Some(samples) => lift.more(samples),
                                None => lift.rest(),
                            };
                            if !loud.is_empty() {
                                tell(Made::Sound(loud));
                            }
                            if next.is_none() {
                                break Made::Whole;
                            }
                            next = match sound.next().await {
                                Ok(next) => next,
                                Err(fault) => {
                                    voice.failed(fault);
                                    // What had come of it is heard as before.
                                    let rest = lift.rest();
                                    if !rest.is_empty() {
                                        tell(Made::Sound(rest));
                                    }
                                    break Made::Lost(fault);
                                }
                            };
                        }
                    }
                    Err(fault) => match keep.and_then(|keep| keep.any(&words)) {
                        Some(sound) => {
                            tell(Made::Sound(lifted(&sound)));
                            Made::Whole
                        }
                        None => Made::Lost(fault),
                    },
                };
                tell(end);
            },
            &self.on,
        );
    }
}

/// `words` in the first voice that can say them, from the first of their sound on.
pub(crate) async fn begin(
    voices: &[Arc<Service>],
    speaks: &AtomicUsize,
    words: &str,
    tell: &(impl Fn(Made) + Sync),
) -> Result<(Arc<Service>, Sound, Option<Vec<i16>>), Fault> {
    let mut why = Fault::Setting;
    let first = speaks.load(Ordering::Relaxed);
    for (at, voice) in voices.iter().enumerate().skip(first) {
        if voice.is_left() {
            continue;
        }
        let mut turn = voice.turn().await;
        // By when it is to sound here, if it has to wait: as long as any sentence may take.
        let by = Instant::now() + voice.first_sound();
        let mut again = None;
        let mut busy = false;
        // Asked again on a connection of its own: a broken one isn't a voice that can't.
        for anew in [false, true] {
            let makes = voice.makes();
            let most = if busy {
                by
            } else {
                Instant::now() + voice.first_sound()
            };
            let begun = timeout_at(most, async {
                let mut sound = if anew {
                    voice.say_anew(words).await?
                } else {
                    voice.say(words).await?
                };
                let next = sound.next().await?;
                // Whatever it calls its answer, there was nothing in it.
                if next.is_none() && has_words(words) {
                    return Err(Fault::NoSound);
                }
                Ok((sound, next))
            });
            match begun.await.unwrap_or(Err(Fault::Slow)) {
                Ok((mut sound, next)) => {
                    sound.holds(turn.take(), makes);
                    // The next that was too much may ask now: a service that hangs in its middle holds nobody up.
                    drop(again.take());
                    return Ok((voice.clone(), sound, next));
                }
                Err(fault) => why = fault,
            }
            drop(makes);
            // Asked too much at once, it can say it a little later, if that is no longer than a first sound may take.
            if let Fault::Busy(after_s) = why
                && !anew
                && !voice.is_nearer()
            {
                busy = true;
                if after_s.is_some_and(|s| Instant::now() + Duration::from_secs(s) > by) {
                    break;
                }
                again = timeout_at(by, voice.free(after_s)).await.ok();
                if again.is_none() {
                    break;
                }
            }
            // It said no: asked again it says the same.
            if matches!(why, Fault::Refused(401..=404) | Fault::Setting) {
                break;
            }
            // Only a connection that broke is worth a second time at the nearer server: the relay's
            // own address is there to be asked.
            if voice.is_nearer() && why != Fault::Lost {
                break;
            }
        }
        voice.failed(why);
        // This sentence was too much for it now. The next one may not be, and is asked of it again.
        if busy {
            continue;
        }
        // Two parts may both have tried it: the first to give it up tells. After the nearer server the
        // same voice goes on at the relay's own address, so no voice was given up.
        if speaks.fetch_max(at + 1, Ordering::Relaxed) <= at && !voice.is_nearer() {
            tell(Made::Passed(voice.provider(), why));
        }
    }
    Err(why)
}

/// All the sound of a part that has begun.
pub(crate) async fn whole(
    (mut sound, mut next): (Sound, Option<Vec<i16>>),
) -> Result<Vec<i16>, Fault> {
    let mut all = Vec::new();
    while let Some(samples) = next {
        all.extend(samples);
        next = sound.next().await?;
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::Setting;
    use pai_ipc::near::Near;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::Mutex,
        thread,
        time::Duration,
    };

    /// A service that answers with `status`, and as sound one sample for each it was asked: how
    /// often it was asked so far. With none, it never answers.
    fn service(status: Option<u16>) -> (Service, Arc<AtomicUsize>) {
        service_of(status, "")
    }

    /// It answers so, with `more` in the answer's head.
    fn service_that(status: u16, more: &'static str) -> (Service, Arc<AtomicUsize>) {
        service_of(Some(status), more)
    }

    fn service_of(status: Option<u16>, more: &'static str) -> (Service, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::<AtomicUsize>::default();
        let counted = asked.clone();
        thread::spawn(move || {
            let mut open = Vec::new();
            for mut stream in listener.incoming().flatten() {
                let mut got = Vec::new();
                while !got.ends_with(b"}}") {
                    let mut some = [0; 1_024];
                    let n = stream.read(&mut some).unwrap();
                    got.extend(&some[..n]);
                }
                counted.fetch_add(1, Ordering::Relaxed);
                if let Some(status) = status {
                    let head = "content-length: 2\r\nconnection: close\r\n\r\n";
                    write!(stream, "HTTP/1.1 {status} x\r\n{more}{head}").unwrap();
                    stream.write_all(&[7, 0]).unwrap();
                }
                open.push(stream);
            }
        });
        let setting = Setting {
            provider: Provider::ElevenLabs,
            base_url,
            key: "k".to_owned(),
            voice: "Piper".to_owned(),
            model: "m".to_owned(),
            speed: 1.0,
        };
        (Service::new(setting).unwrap(), asked)
    }

    fn made(voices: Vec<Service>, words: &[&str]) -> Vec<(usize, Made)> {
        let (news, told) = mpsc::channel();
        let mut making = Making::new(
            "a",
            Arc::new(voices.into_iter().map(Arc::new).collect()),
            news,
            runtime().unwrap(),
        );
        let mut all = Vec::new();
        for (nth, words) in words.iter().enumerate() {
            making.make(nth, (*words).to_owned());
            loop {
                let one = told.recv_timeout(Duration::from_secs(20)).unwrap();
                let more = matches!(one.made, Made::Sound(_) | Made::Passed(..));
                all.push((one.nth, one.made));
                if !more {
                    break;
                }
            }
        }
        all
    }

    #[test]
    fn the_next_voice_speaks_when_the_first_cannot_and_keeps_the_answer() {
        for (status, times) in [(Some(401), 1), (Some(503), 2)] {
            let (broken, asked) = service(status);
            let (good, answered) = service(Some(200));
            let all = made(vec![broken, good], &["One. ", "Two."]);
            let sound = || Made::Sound(vec![14]);
            let passed = Made::Passed(Provider::ElevenLabs, Fault::Refused(status.unwrap()));
            assert_eq!(
                all,
                [
                    (0, passed),
                    (0, sound()),
                    (0, Made::Whole),
                    (1, sound()),
                    (1, Made::Whole)
                ]
            );
            // The second sentence didn't ask it again.
            assert_eq!(asked.load(Ordering::Relaxed), times, "{status:?}");
            assert_eq!(answered.load(Ordering::Relaxed), 2);
        }
    }

    /// A service that makes one sentence at a time, each in 300 ms, and refuses another meanwhile, with `after` in what it
    /// says. How often it was asked, and how often it refused.
    fn narrow(after: &'static str) -> (Service, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        narrow_for(after, Duration::from_millis(300))
    }

    fn narrow_for(
        after: &'static str,
        long: Duration,
    ) -> (Service, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let (one, asked) = service(Some(200));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let (refused, busy) = (Arc::<AtomicUsize>::default(), Arc::new(Mutex::new(())));
        let (counted, no) = (asked.clone(), refused.clone());
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (busy, counted, no) = (busy.clone(), counted.clone(), no.clone());
                thread::spawn(move || {
                    let mut got = Vec::new();
                    while !got.ends_with(b"}}") {
                        let mut some = [0; 1_024];
                        let n = stream.read(&mut some).unwrap();
                        got.extend(&some[..n]);
                    }
                    counted.fetch_add(1, Ordering::Relaxed);
                    let end = "content-length: 2\r\nconnection: close\r\n\r\n";
                    let Ok(_makes) = busy.try_lock() else {
                        no.fetch_add(1, Ordering::Relaxed);
                        return write!(stream, "HTTP/1.1 429 x\r\n{after}{end}no").unwrap();
                    };
                    thread::sleep(long);
                    write!(stream, "HTTP/1.1 200 x\r\n{end}").unwrap();
                    stream.write_all(&[7, 0]).unwrap();
                });
            }
        });
        let setting = Setting {
            base_url,
            ..one.setting().clone()
        };
        (Service::new(setting).unwrap(), asked, refused)
    }

    /// Two sentences are made at the same time. The one that is too much for the service waits, until the other is made or
    /// as long as it is told to, and both are said in the same voice.
    #[test]
    fn a_sentence_too_much_at_once_waits_and_keeps_its_voice() {
        for (after, asks) in [("", 3), ("retry-after: 1\r\n", 3)] {
            let (narrow, asked, refused) = narrow(after);
            let (next, stood_in) = service(Some(200));
            let (news, told) = mpsc::channel();
            let voices = Arc::new(vec![Arc::new(narrow), Arc::new(next)]);
            let mut making = Making::new("a", voices, news, runtime().unwrap());
            making.make(0, "One. ".to_owned());
            making.make(1, "Two.".to_owned());
            let mut whole = Vec::new();
            while whole.len() < 2 {
                let one = told.recv_timeout(Duration::from_secs(5)).unwrap();
                match one.made {
                    Made::Sound(_) => {}
                    Made::Whole => whole.push(one.nth),
                    other => panic!("{other:?}"),
                }
            }
            assert_eq!(asked.load(Ordering::Relaxed), asks, "{after}");
            assert_eq!(refused.load(Ordering::Relaxed), 1, "{after}");
            assert_eq!(stood_in.load(Ordering::Relaxed), 0, "{after}");
        }
    }

    /// While a story's sentence waits for its second try, a timer comes. It waits behind nobody, and sounds within the time a
    /// first sound may take, in whichever voice.
    #[test]
    fn whoever_comes_meanwhile_waits_behind_nobody() {
        let (narrow, ..) = narrow_for("", Duration::from_millis(3_500));
        let (next, _) = service(Some(200));
        let voices = Arc::new(vec![Arc::new(narrow), Arc::new(next)]);
        let (on, (news, told)) = (runtime().unwrap(), mpsc::channel());
        let mut story = Making::new("story", voices.clone(), news.clone(), on.clone());
        story.make(0, "One. ".to_owned());
        story.make(1, "Two.".to_owned());
        thread::sleep(Duration::from_millis(300));
        let mut timer = Making::new("timer", voices, news, on);
        timer.make(0, "Tea!".to_owned());
        let came = std::time::Instant::now();
        while told.recv_timeout(Duration::from_secs(9)).unwrap().ask != "timer" {}
        assert!(
            came.elapsed() < Duration::from_millis(4_500),
            "{:?}",
            came.elapsed()
        );
    }

    /// Told to wait longer than anybody would for a first sound, the next voice says that sentence at once, and the one after
    /// it is asked of the first again.
    #[test]
    fn a_long_wait_costs_one_sentence_its_voice_and_not_the_answer() {
        let (busy, asked) = service_that(429, "retry-after: 60\r\n");
        let (next, stood_in) = service(Some(200));
        let began = std::time::Instant::now();
        let said = [(0, Made::Sound(vec![14])), (0, Made::Whole)];
        let two = [(1, Made::Sound(vec![14])), (1, Made::Whole)];
        let all = made(vec![busy, next], &["One. ", "Two."]);
        assert_eq!(all, [&said[..], &two].concat());
        assert!(began.elapsed() < Duration::from_secs(1));
        assert_eq!(asked.load(Ordering::Relaxed), 2);
        assert_eq!(stood_in.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn words_no_voice_can_say_are_lost_and_nothing_to_say_is_whole() {
        let (broken, _) = service(Some(500));
        assert_eq!(
            made(vec![broken], &["One."]),
            [
                (0, Made::Passed(Provider::ElevenLabs, Fault::Refused(500))),
                (0, Made::Lost(Fault::Refused(500)))
            ]
        );
        let (good, asked) = service(Some(200));
        assert_eq!(made(vec![good], &["[sighs]"]), [(0, Made::Whole)]);
        assert_eq!(asked.load(Ordering::Relaxed), 0);
        assert_eq!(
            made(Vec::new(), &["One."]),
            [(0, Made::Lost(Fault::Setting))]
        );
    }

    /// It says that it is sound, and there is none in it (Sounds on #12992, 26 Dec): the next voice says the sentence, and
    /// without one it is lost. "…" alone may have none.
    #[test]
    fn a_sentence_with_no_sound_in_it_was_not_said() {
        let silent = || {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base_url = format!("http://{}", listener.local_addr().unwrap());
            thread::spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let mut got = Vec::new();
                    while !got.ends_with(b"}}") {
                        let mut some = [0; 1_024];
                        let n = stream.read(&mut some).unwrap();
                        got.extend(&some[..n]);
                    }
                    let head = "HTTP/1.1 200 OK\r\ncontent-type: audio/pcm\r\n";
                    let sent = format!("{head}content-length: 0\r\nconnection: close\r\n\r\n");
                    stream.write_all(sent.as_bytes()).unwrap();
                }
            });
            let (good, asked) = service(Some(200));
            let setting = Setting {
                base_url,
                ..good.setting().clone()
            };
            (Service::new(setting).unwrap(), good, asked)
        };
        let (none, good, _) = silent();
        assert_eq!(
            made(vec![none, good], &["One."]),
            [
                (0, Made::Passed(Provider::ElevenLabs, Fault::NoSound)),
                (0, Made::Sound(vec![14])),
                (0, Made::Whole)
            ]
        );
        let (none, _, _) = silent();
        let lost = made(vec![none], &["One."]);
        assert_eq!(lost.last(), Some(&(0, Made::Lost(Fault::NoSound))));
        let (none, good, asked) = silent();
        assert_eq!(made(vec![none, good], &["…"]), [(0, Made::Whole)]);
        assert_eq!(asked.load(Ordering::Relaxed), 0);
    }

    /// A connection that was kept and says nothing any more: the sentence is asked on a new one, and
    /// the voice stays the same.
    #[test]
    fn a_kept_connection_gone_silent_costs_no_voice() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let connections = Arc::<AtomicUsize>::default();
        let counted = connections.clone();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                counted.fetch_add(1, Ordering::Relaxed);
                // Each answers once, and stays open.
                thread::spawn(move || {
                    let mut got = Vec::new();
                    let mut some = [0; 1_024];
                    while let Ok(n @ 1..) = stream.read(&mut some) {
                        let answered = got.ends_with(b"}}");
                        got.extend(&some[..n]);
                        if !answered && got.ends_with(b"}}") {
                            let head = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n";
                            stream.write_all(head.as_bytes()).unwrap();
                            stream.write_all(&[7, 0]).unwrap();
                        }
                    }
                });
            }
        });
        let voice = Service::new(Setting {
            provider: Provider::ElevenLabs,
            base_url,
            key: "k".to_owned(),
            voice: "Piper".to_owned(),
            model: "m".to_owned(),
            speed: 1.0,
        });
        let (news, told) = mpsc::channel();
        let voices = Arc::new(vec![Arc::new(voice.unwrap())]);
        let mut making = Making::new("a", voices, news, runtime().unwrap());
        let mut ends = |parts: &[usize]| {
            parts
                .iter()
                .for_each(|nth| making.make(*nth, "One.".to_owned()));
            let mut ends = Vec::new();
            while ends.len() < parts.len() {
                match told.recv_timeout(Duration::from_secs(20)).unwrap().made {
                    Made::Sound(_) => {}
                    end => ends.push(end),
                }
            }
            ends
        };
        // Two at a time leave two that are kept, and both are silent by the next one.
        assert_eq!(ends(&[0, 1]), [Made::Whole, Made::Whole]);
        assert_eq!(connections.load(Ordering::Relaxed), 2);
        assert_eq!(ends(&[2]), [Made::Whole]);
        assert_eq!(connections.load(Ordering::Relaxed), 3);
    }

    /// The voice on the lamp makes one sentence at a time: the second waits its turn, however long the
    /// first takes, and is said in the same voice. Not there, the next voice speaks.
    #[test]
    fn the_voice_on_the_lamp_makes_one_sentence_at_a_time() {
        use pai_msgs::phonon::{END, frame, parse_request};
        use std::os::unix::net::UnixListener;
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("phonon.sock");
        let phonon = || {
            let setting = Setting {
                provider: Provider::Phonon,
                base_url: socket.to_str().unwrap().to_owned(),
                key: String::new(),
                voice: "Freya".to_owned(),
                model: String::new(),
                speed: 1.0,
            };
            Service::new(setting).unwrap()
        };
        let (lamps, asked) = service(Some(200));
        let one = made(vec![phonon(), lamps], &["One."]);
        assert_eq!(one[0].1, Made::Passed(Provider::Phonon, Fault::Lost));
        assert_eq!(one[1..], [(0, Made::Sound(vec![14])), (0, Made::Whole)]);
        assert_eq!(asked.load(Ordering::Relaxed), 1);

        let listener = UnixListener::bind(&socket).unwrap();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = Vec::new();
                while !line.ends_with(b"\n") {
                    let mut byte = [0];
                    stream.read_exact(&mut byte).unwrap();
                    line.push(byte[0]);
                }
                let (text, voice) = parse_request(std::str::from_utf8(&line).unwrap()).unwrap();
                assert_eq!(voice.name, "Freya");
                // Longer than the second has for its first sound.
                for _ in 0..4 {
                    stream.write_all(&frame(&[text.len() as i16])).unwrap();
                    thread::sleep(Duration::from_millis(500));
                }
                stream.write_all(&END).unwrap();
            }
        });
        let (lamps, asked) = service(Some(200));
        let (news, told) = mpsc::channel();
        let voices = Arc::new(vec![Arc::new(phonon()), Arc::new(lamps)]);
        let mut making = Making::new("a", voices, news, runtime().unwrap());
        making.make(0, "[softly] One.".to_owned());
        making.make(1, "Second.".to_owned());
        let mut heard = Vec::new();
        for _ in 0..4 {
            let one = told.recv_timeout(Duration::from_secs(20)).unwrap();
            heard.push((one.nth, one.made));
        }
        let mut is = Vec::new();
        for (nth, value) in [(0, 4), (1, 7)] {
            // So little is given on as it ends.
            is.push((nth, Made::Sound(vec![value; 4])));
            is.push((nth, Made::Whole));
        }
        assert_eq!(heard, is);
        assert_eq!(asked.load(Ordering::Relaxed), 0);
    }

    /// A service that never answers doesn't hold the lamp's words longer than its time.
    #[test]
    fn a_silent_service_is_left_after_its_time() {
        let (silent, asked) = service(None);
        let (good, _) = service(Some(200));
        let began = std::time::Instant::now();
        let all = made(vec![silent, good], &["One."]);
        assert_eq!(all[0].1, Made::Passed(Provider::ElevenLabs, Fault::Slow));
        assert_eq!(all[2], (0, Made::Whole));
        assert!(began.elapsed() < Duration::from_secs(12));
        assert_eq!(asked.load(Ordering::Relaxed), 2);
    }

    /// `service` as the nearer server that `near` names, first read at `read_us`.
    fn nearer(service: &Service, near: &Near, read_us: u64) -> Service {
        let setting = service.setting().clone();
        let now = pai_msgs::RelayNear {
            read_us,
            speech: Some(setting.base_url.clone()),
            ..Default::default()
        };
        near.told(pai_ipc::near::Service::Speech, &now);
        Service::nearer(setting, near.clone()).unwrap()
    }

    /// The nearer server speaks while it can. One that can't is asked once, the sentence is made at the
    /// relay's own address, and nobody is told that a voice was given up; it is left alone from then on.
    #[test]
    fn the_relays_own_address_stands_behind_the_nearer_server() {
        let (there, asked) = service(Some(200));
        let (own, behind) = service(Some(200));
        let near = Near::default();
        let said = [(0, Made::Sound(vec![14])), (0, Made::Whole)];
        assert_eq!(made(vec![nearer(&there, &near, 1), own], &["One."]), said);
        assert_eq!(
            (asked.load(Ordering::Relaxed), near.now().is_some()),
            (1, true)
        );
        assert_eq!(behind.load(Ordering::Relaxed), 0);

        // 429 is the service's word on the ask: the nearer server isn't at fault.
        for (status, times, stays) in [(503, 1, false), (404, 1, false), (429, 1, true)] {
            let (there, asked) = service(Some(status));
            let (own, behind) = service(Some(200));
            let near = Near::default();
            let all = made(vec![nearer(&there, &near, 1), own], &["One.", "Two."]);
            let two = [(1, Made::Sound(vec![14])), (1, Made::Whole)];
            assert_eq!(all, [&said[..], &two].concat(), "{status}");
            assert_eq!(asked.load(Ordering::Relaxed), times, "{status}");
            assert_eq!(behind.load(Ordering::Relaxed), 2, "{status}");
            assert_eq!(near.now().is_some(), stays, "{status}");
        }
    }

    /// It broke in the middle of a sentence: that one is lost as it is at any address, and the same
    /// answer's next one is made at the relay's own.
    #[test]
    fn a_nearer_server_that_breaks_off_makes_no_more_of_the_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::<AtomicUsize>::default();
        let counted = asked.clone();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut got = Vec::new();
                while !got.ends_with(b"}}") {
                    let mut some = [0; 1_024];
                    let n = stream.read(&mut some).unwrap();
                    got.extend(&some[..n]);
                }
                counted.fetch_add(1, Ordering::Relaxed);
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\n\x07\0")
                    .unwrap();
            }
        });
        let (own, behind) = service(Some(200));
        let there = Service::new(Setting {
            base_url,
            ..own.setting().clone()
        });
        let near = Near::default();
        let there = nearer(&there.unwrap(), &near, 1);
        assert_eq!(
            made(vec![there, own], &["One.", "Two."]),
            [
                (0, Made::Sound(vec![14])),
                (0, Made::Lost(Fault::Lost)),
                (1, Made::Sound(vec![14])),
                (1, Made::Whole)
            ]
        );
        assert_eq!(asked.load(Ordering::Relaxed), 1);
        assert_eq!(behind.load(Ordering::Relaxed), 1);
    }

    /// The first ask is too much. Asked again it begins, and the service says nothing more. Another answer's sentence is made
    /// meanwhile.
    #[test]
    fn a_sentence_that_had_to_wait_holds_nobody_up_once_it_has_begun() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            let mut open = Vec::new();
            for (nth, mut stream) in listener.incoming().flatten().enumerate() {
                let mut got = Vec::new();
                while !got.ends_with(b"}}") {
                    let mut some = [0; 1_024];
                    let n = stream.read(&mut some).unwrap();
                    got.extend(&some[..n]);
                }
                let (status, length) = [(429, 2), (200, 40_000), (200, 2)][nth];
                let head = format!("content-length: {length}\r\nconnection: close\r\n\r\n");
                write!(stream, "HTTP/1.1 {status} x\r\n{head}").unwrap();
                // The one that hangs has given half a second.
                let gives = if length > 2 { 12_000 } else { 1 };
                stream.write_all(&[7, 0].repeat(gives)).unwrap();
                open.push(stream);
            }
        });
        let service = Service::new(Setting {
            provider: Provider::ElevenLabs,
            base_url,
            key: "k".to_owned(),
            voice: "Piper".to_owned(),
            model: "m".to_owned(),
            speed: 1.0,
        });
        let voices = Arc::new(vec![Arc::new(service.unwrap())]);
        let (on, (news, told)) = (runtime().unwrap(), mpsc::channel());
        let next = || told.recv_timeout(Duration::from_secs(10)).unwrap();
        let mut hangs = Making::new("a", voices.clone(), news.clone(), on.clone());
        hangs.make(0, "One.".to_owned());
        assert_eq!(next().ask, "a");
        while told.recv_timeout(Duration::from_millis(300)).is_ok() {}
        let mut other = Making::new("b", voices, news, on);
        other.make(0, "Two.".to_owned());
        assert_eq!((next().ask, next().made), ("b".to_owned(), Made::Whole));
    }
}
