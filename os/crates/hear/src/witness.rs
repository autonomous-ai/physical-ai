//! The second witness of a sleeping lamp's name (`hearing/its_name`, contract 0.536). Asleep the ear hears nothing. `pai-name`
//! alone has the sound, and gives the two seconds in which it surely heard the name. They are read once, by themselves, and
//! `hearing/named` says whether the name stands in them. Nothing of the sound is kept, and its words are told to nobody.
use crate::{
    address::Address,
    ear::{NAME, log},
    line::Read,
    reading::whole_read,
    stream::Service,
    whole::Whole,
};
use pai_bus::{
    Bus, Publisher, Writer, monotonic_us,
    service::{Request, Server},
};
use pai_msgs::{HearingItsName, HearingNamed, address::has_name};
use std::{
    io,
    time::{Duration, Instant},
};
use tokio::{runtime::Handle, task::JoinHandle};

pub struct Witness {
    asks: Server,
    says: Publisher,
    whole: Whole,
    service: Service,
    reads: Vec<Reads>,
}

struct Reads {
    hearing: u64,
    since: Instant,
    task: JoinHandle<(Read, Option<String>)>,
}

impl Witness {
    pub fn bind(bus: &Bus, service: &Service) -> io::Result<Self> {
        let allowed: &[Writer] = HearingItsName::CALLERS;
        let (name, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        Self::new(
            bus,
            Server::bind_private(bus, name, of, NAME, allowed)?,
            service,
        )
    }

    /// `service` reads a whole recording, and is told the lamp's name beforehand as for a line. Without that it had the name in
    /// 1 of 141 calls streamed to it, and with it in 86 (hear-m2 on #13038, 28 Dec); how often it then writes it where nobody called is counted.
    pub fn new(bus: &Bus, asks: Server, service: &Service) -> io::Result<Self> {
        let declared = HearingNamed::declaration();
        Ok(Self {
            asks,
            says: bus.publisher_declared(HearingNamed::TOPIC, &declared, NAME)?,
            whole: Whole::new(service)?,
            service: service.clone(),
            reads: Vec::new(),
        })
    }

    /// The language the lamp is spoken to in.
    pub fn speaks(&mut self, language: &str) -> io::Result<()> {
        language.clone_into(&mut self.service.language);
        self.whole = Whole::new(&self.service)?;
        Ok(())
    }

    /// Takes a sound that is given now, and says what was read. `may_hear`: the gate lets the lamp's name be heard. Gives the
    /// hearing in which it was called, if one is known now.
    pub fn look(&mut self, may_hear: bool, runtime: &Handle) -> Option<u64> {
        let mut called = None;
        loop {
            match self.asks.recv(Duration::ZERO) {
                Ok(Some(request)) => self.takes(request, may_hear, runtime),
                Ok(None) => break,
                // Of one caller: the next look takes the next.
                Err(error) => break said(&error),
            }
        }
        if !may_hear {
            for reads in self.reads.drain(..) {
                reads.task.abort();
            }
        }
        while let Some(at) = (self.reads.iter()).position(|reads| reads.task.is_finished()) {
            let Reads {
                hearing,
                since,
                task,
            } = self.reads.remove(at);
            let (read, why) = (runtime.block_on(task)).unwrap_or((Read::Failed, None));
            // Other words and none at all are two things. How many, never which.
            let many = match &read {
                Read::Words(words) => words.split_whitespace().count(),
                _ => 0,
            };
            let named = match read {
                Read::Words(words) => Some(has_name(&words)),
                Read::Early(_) | Read::Nothing => Some(false),
                Read::Failed => None,
            };
            let took = since.elapsed().as_millis();
            log(&format!(
                "asleep: its name is {} the {many} words of what sounded like it, {took} ms{}",
                match named {
                    Some(true) => "in",
                    Some(false) => "not in",
                    None => "not known to be in",
                },
                why.map(|why| format!(": {why}")).unwrap_or_default()
            ));
            called = called.max((named == Some(true)).then_some(hearing));
            let named = HearingNamed { hearing, named };
            if let Err(error) = self.says.publish_json(monotonic_us(), &named) {
                said(&error);
            }
        }
        let _ = self.says.alive();
        called
    }

    fn takes(&mut self, mut request: Request, may_hear: bool, runtime: &Handle) {
        let asked = serde_json::from_value::<HearingItsName>(request.body.clone());
        let sound = request.attachment(pai_bus::attach::MOST_BYTES);
        let answer = match (may_hear, asked, sound) {
            (false, ..) => Err("shut".to_owned()),
            (true, Ok(HearingItsName { hearing }), Ok(Some(sound)))
                if hearing != 0 && !sound.is_empty() && sound.len().is_multiple_of(2) =>
            {
                let pairs = sound.as_chunks::<2>().0.iter();
                let sound: Vec<i16> = pairs.map(|pair| i16::from_le_bytes(*pair)).collect();
                // With an address of its own, which goes with the reading: it keeps the words, for a line that is told with them.
                let mut whole = self.whole.clone();
                whole.address = Address::default();
                self.reads.push(Reads {
                    hearing,
                    since: Instant::now(),
                    task: runtime.spawn(async move { whole_read(&whole, &sound).await }),
                });
                Ok(serde_json::json!({}))
            }
            _ => Err("invalid".to_owned()),
        };
        if let Err(error) = self.asks.reply(request, answer) {
            said(&error);
        }
    }
}

fn said(error: &io::Error) {
    log(&format!("{}: {error}", HearingItsName::SERVICE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{caller::Caller, service::Client};
    use std::{
        io::{Read as _, Write as _},
        net::TcpListener,
        sync::mpsc,
        thread,
    };

    /// Reads each recording as the next of `words`; none is a service that is broken. Gives what each was asked with.
    fn reads(words: Vec<Option<&'static str>>) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/listen", listener.local_addr().unwrap());
        let (asked, asks) = mpsc::channel();
        thread::spawn(move || {
            for words in words {
                let (mut stream, _) = listener.accept().unwrap();
                let (mut got, mut some) = (Vec::new(), [0; 4_096]);
                let whole = |got: &[u8]| {
                    let text = String::from_utf8_lossy(got).into_owned();
                    let (head, _) = text.split_once("\r\n\r\n")?;
                    let length = head.split("content-length: ").nth(1)?.lines().next()?;
                    Some(head.len() + 4 + length.parse::<usize>().ok()?)
                };
                while whole(&got).is_none_or(|whole| got.len() < whole) {
                    let many = stream.read(&mut some).unwrap();
                    assert!(many > 0);
                    got.extend_from_slice(&some[..many]);
                }
                let first = String::from_utf8_lossy(&got);
                asked.send(first.lines().next().unwrap().into()).unwrap();
                let (status, body) = match words {
                    Some(words) => (
                        "200 OK",
                        serde_json::json!({"results": {"channels": [{"alternatives": [{"transcript": words,
                            "words": [{"word": "damp", "start": 0.1, "end": 0.4}]}]}]}})
                            .to_string(),
                    ),
                    None => ("500 Broken", String::new()),
                };
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        (at, asks)
    }

    /// Asleep, the piece in which its name was heard is read, and whether the name is in it is told; the words aren't. The
    /// reader is told the name beforehand. While nothing may be heard, no piece is taken.
    #[test]
    fn whether_the_name_stands_in_what_sounded_like_it_is_told() {
        let root = tempfile::tempdir().unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let words = [
            Some("Hey, Lamp."),
            Some("So the damp got in."),
            Some(""),
            None,
        ];
        let (address, asked) = reads(words.to_vec());
        let service = Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: vec!["Lamp".into(), "Hey Lamp".into()],
            path: "listen",
            near: Default::default(),
        };
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-name.service".into()),
        };
        let (name, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        let allowed = &[Writer::new("pai-name.service", "root")];
        let asks = Server::bind_private_for_test(&bus, name, of, "hear", allowed, caller);
        let mut witness = Witness::new(&bus, asks.unwrap(), &service).unwrap();
        let mut told = bus.subscribe(HearingNamed::TOPIC, "test").unwrap();
        let gives = |hearing: u64| {
            let bus = bus.clone();
            thread::spawn(move || {
                let mut gives = Client::new_private(&bus, name, of, "name").unwrap();
                let (id, body) = (hearing.to_string(), serde_json::json!({"hearing": hearing}));
                let within = Duration::from_secs(5);
                let taken = gives.call_attached(&id, &body, Some(&[1; 64_000]), 0, within);
                taken.map(|_| ()).map_err(|error| error.to_string())
            })
        };
        for (hearing, named) in [
            (1, Some(true)),
            (2, Some(false)),
            (3, Some(false)),
            (4, None),
        ] {
            let given = gives(hearing);
            let by = Instant::now() + Duration::from_secs(10);
            let said = loop {
                assert!(Instant::now() < by, "nothing said of {hearing}");
                witness.look(true, runtime.handle());
                if let Some(said) = told.recv(Duration::from_millis(10)).unwrap() {
                    break said.parse::<HearingNamed>().unwrap();
                }
            };
            given.join().unwrap().unwrap();
            assert_eq!(said, HearingNamed { hearing, named });
            assert!(!witness.whole.address.keeps_words(), "no word stays");
            assert!(asked.recv().unwrap().contains("keyterm=Hey%20Lamp"));
        }
        let given = gives(5);
        while !given.is_finished() {
            witness.look(false, runtime.handle());
            thread::sleep(Duration::from_millis(5));
        }
        assert!(given.join().unwrap().unwrap_err().contains("shut"));
        assert!(asked.recv_timeout(Duration::from_millis(100)).is_err());
    }
}
