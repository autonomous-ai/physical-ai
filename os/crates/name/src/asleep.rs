//! What a sleeping lamp heard before its ears opened. Asleep `pai-name` alone has the sound. At something like its name the gate opens
//! the ears (`gate/senses`, `like_its_name`), and what was said until then is given to `pai-hear`: "Hey Lamp, what time is it?" would
//! begin at "time" without it. Given once, as the ears open, and kept nowhere.
use pai_bus::{Bus, service::Client};
use pai_msgs::{HearingItsName, NameHeard};
use std::{
    collections::VecDeque,
    io,
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread,
    time::Duration,
};

/// The most that is kept, in samples: 6 s. A name said slowly, what comes before it ([`NameHeard::BEFORE_US`]), and the time until the
/// ears are open.
const MOST: usize = 96_000;

/// `pai-hear` answers as it takes the sound.
const TAKES: Duration = Duration::from_secs(1);

struct Piece {
    asks: HearingItsName,
    sound: Vec<u8>,
}

/// The newest sound of a sleeping lamp, and who is given it.
pub struct Asleep {
    newest: VecDeque<i16>,
    /// When the last of it was heard.
    until_us: u64,
    /// The newest hearing in it, and when its first sign was.
    name: Option<(u64, u64)>,
    gives: SyncSender<Piece>,
}

impl Asleep {
    /// As `source`; `log` is told when a sound wasn't taken.
    pub fn new(bus: &Bus, source: &'static str, log: fn(&str)) -> io::Result<Self> {
        let (name, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        // Off Linux no kernel names a server, and a test is no service.
        let asks = if cfg!(all(target_os = "linux", not(test))) {
            Client::new_private_from(bus, name, of, source, HearingItsName::SERVER)?
        } else {
            Client::new_private(bus, name, of, source)?
        };
        // One waits at the most: the name goes on being listened for meanwhile.
        let (gives, takes) = sync_channel(1);
        thread::Builder::new()
            .name("asleep".into())
            .spawn(move || give(asks, &takes, log))?;
        Ok(Self {
            newest: VecDeque::with_capacity(MOST),
            until_us: 0,
            name: None,
            gives,
        })
    }

    /// What the microphone heard while the lamp sleeps, until `until_us`.
    pub fn hears(&mut self, block: &[i16], until_us: u64) {
        self.newest.extend(block);
        let over = self.newest.len().saturating_sub(MOST);
        self.newest.drain(..over);
        self.until_us = until_us;
    }

    /// Something like the name was heard in it, told at `sent_us`.
    pub fn heard(&mut self, name: &NameHeard, sent_us: u64) {
        self.name = Some((name.hearing, name.first_us(sent_us)));
    }

    /// The ears are open: what was heard from just before the name on is theirs. Without a name in it, a hand woke the lamp, and nobody
    /// is told what it slept through.
    pub fn opens(&mut self) {
        if let Some((hearing, first_us)) = self.name
            && !self.newest.is_empty()
        {
            let lasts_us =
                (self.until_us).saturating_sub(first_us.saturating_sub(NameHeard::BEFORE_US));
            let many = usize::try_from(lasts_us * 16 / 1_000).unwrap_or(usize::MAX);
            let from = self.newest.len().saturating_sub(many);
            let sound = self
                .newest
                .range(from..)
                .flat_map(|sample| sample.to_le_bytes());
            // Nobody there to take it: the ears go on without.
            let _ = self.gives.try_send(Piece {
                asks: HearingItsName {
                    hearing,
                    until_us: self.until_us,
                },
                sound: sound.collect(),
            });
        }
        self.forget();
    }

    /// The sound broke off, or was given: nothing of it is kept.
    pub fn forget(&mut self) {
        self.newest.clear();
        self.name = None;
    }
}

fn give(mut asks: Client, takes: &Receiver<Piece>, log: fn(&str)) {
    while let Ok(Piece {
        asks: body,
        mut sound,
    }) = takes.recv()
    {
        let id = body.hearing.to_string();
        if let Err(error) =
            asks.call_attached(&id, &serde_json::json!(body), Some(&sound), 0, TAKES)
        {
            log(&format!("{}: {error}", HearingItsName::SERVICE));
        }
        sound.fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{Writer, caller::Caller, service::Server};
    use std::time::Instant;

    /// As the ears open, what was heard from 1.5 s before the name's first sign on is given, once. Without a name, or once the sound broke
    /// off, nothing is.
    #[test]
    fn what_was_said_from_just_before_the_name_on_is_given_as_the_ears_open() {
        let root = tempfile::tempdir().unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-name.service".into()),
        };
        let (service, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        // As root here: a Mac has no user of the lamp's.
        let allowed = &[Writer::new("pai-name.service", "root")];
        let hear = Server::bind_private_for_test(&bus, service, of, "hear", allowed, caller);
        let mut hear = hear.unwrap();
        let mut asleep = Asleep::new(&bus, "name", |_| ()).unwrap();
        let mut given = || {
            let by = Instant::now() + Duration::from_millis(400);
            while Instant::now() < by {
                if let Some(mut request) = hear.recv(Duration::from_millis(20)).unwrap() {
                    let sound = request.attachment(1 << 20).unwrap().unwrap();
                    let asked: HearingItsName =
                        serde_json::from_value(request.body.clone()).unwrap();
                    hear.reply(request, Ok(serde_json::json!({}))).unwrap();
                    return Some((asked, sound));
                }
            }
            None
        };
        let second = |asleep: &mut Asleep, value: i16, until_us: u64| {
            asleep.hears(&[value; 16_000], until_us);
        };
        let name = |hearing: u64| NameHeard {
            hearing,
            score: 0.6,
            ago_ms: 0,
            rising: false,
            greeted: None,
        };
        for n in 1..=8 {
            second(&mut asleep, n, u64::from(n.unsigned_abs()) * 1_000_000);
        }
        asleep.opens();
        assert!(given().is_none(), "a hand woke it");
        for n in 1..=8 {
            second(&mut asleep, n, u64::from(n.unsigned_abs()) * 1_000_000);
        }
        asleep.heard(&name(7_000_000), 7_600_000);
        asleep.opens();
        let (asked, sound) = given().unwrap();
        assert_eq!((asked.hearing, asked.until_us), (7_000_000, 8_000_000));
        // From 5.5 s on: half of the sixth second, and the seventh and eighth.
        let second = |value: u8, samples: usize| [value, 0].repeat(samples);
        assert!(sound == [second(6, 8_000), second(7, 16_000), second(8, 16_000)].concat());
        asleep.opens();
        assert!(given().is_none(), "once");
        asleep.hears(&[1; 16_000], 1_000_000);
        asleep.heard(&name(900_000), 1_000_000);
        asleep.forget();
        asleep.opens();
        assert!(given().is_none(), "it broke off");
    }
}
