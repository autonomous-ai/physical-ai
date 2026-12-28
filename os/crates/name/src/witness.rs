//! The second witness of a sleeping lamp's name (contract 0.536). The sound of a name can be in talk that nobody meant for the
//! lamp, and asleep nobody else hears it. So the very sound a sure score is made of ([`WINDOW`]), and as much behind it as the
//! word needs to be over ([`AFTER`]), goes to `pai-hear`, which reads whether the name stands in it. It is given once for each hearing and kept nowhere.
use crate::hear::WINDOW;
use pai_bus::{Bus, service::Client};
use pai_msgs::{HearingItsName, NameHeard};
use std::{
    collections::VecDeque,
    io,
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread,
    time::Duration,
};

/// How much of the sound behind the first sure score goes along, in samples: 0.5 s. The score can be sure before "Lamp" is said to
/// its end, and a reader makes another word of the rest: of 46 calls it had the name in 18 without this, and in 36 with it (hear-m2
/// on #13038, 28 Dec).
pub const AFTER: usize = 8_000;

/// `pai-hear` answers as it takes the sound, before it reads it.
const TAKES: Duration = Duration::from_secs(1);

struct Piece {
    hearing: u64,
    sound: Vec<u8>,
}

/// The newest sound of a sleeping lamp, and who is given it.
pub struct Witness {
    newest: VecDeque<i16>,
    /// The newest hearing whose sound is given, and how much of it is still to come.
    given: u64,
    to_come: Option<usize>,
    gives: SyncSender<Piece>,
}

impl Witness {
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
            .name("witness".into())
            .spawn(move || give(asks, takes, log))?;
        Ok(Self {
            newest: VecDeque::with_capacity(WINDOW + AFTER),
            given: 0,
            to_come: None,
            gives,
        })
    }

    /// What the microphone heard while the lamp sleeps.
    pub fn hears(&mut self, block: &[i16]) {
        // Of the last block no more than it needs.
        let block = &block[..self
            .to_come
            .map_or(block.len(), |to_come| to_come.min(block.len()))];
        self.newest.extend(block);
        let keeps = WINDOW + self.to_come.map_or(0, |_| AFTER);
        let over = self.newest.len().saturating_sub(keeps);
        self.newest.drain(..over);
        self.to_come = self.to_come.map(|to_come| to_come - block.len());
        self.gives();
    }

    /// Awake, or the sound broke off: nothing of it is kept.
    pub fn forget(&mut self) {
        self.newest.clear();
        self.to_come = None;
    }

    /// `name` was heard. As sure as a call has to be, its sound is given, the first time it is. Its last report says again how sure
    /// it was: the sound here can be of a sleep that began since.
    pub fn heard(&mut self, name: &NameHeard) {
        let sure = name.rising && name.score >= NameHeard::ITS_NAME && name.hearing != 0;
        if !sure || self.newest.is_empty() || self.given == name.hearing {
            return;
        }
        (self.given, self.to_come) = (name.hearing, Some(AFTER));
        self.gives();
    }

    /// The sound of a sure name goes out once all of it is here.
    fn gives(&mut self) {
        if self.to_come != Some(0) {
            return;
        }
        self.to_come = None;
        let sound = self.newest.iter().flat_map(|sample| sample.to_le_bytes());
        // Nobody there to take it: the lamp sleeps on, and a hand wakes it.
        let _ = self.gives.try_send(Piece {
            hearing: self.given,
            sound: sound.collect(),
        });
    }
}

fn give(mut asks: Client, takes: Receiver<Piece>, log: fn(&str)) {
    for Piece { hearing, mut sound } in takes {
        let body = serde_json::json!(HearingItsName { hearing });
        let id = hearing.to_string();
        if let Err(error) = asks.call_attached(&id, &body, Some(&sound), 0, TAKES) {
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

    fn name(hearing: u64, score: f32) -> NameHeard {
        NameHeard {
            hearing,
            score,
            ago_ms: 0,
            rising: true,
        }
    }

    /// The sound of a sure name is given once, and it is what the score is made of: no more before it, and what was heard awake
    /// or before a gap is not in it.
    #[test]
    fn the_sound_of_a_sure_name_is_given_once_and_nothing_else() {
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
        let mut witness = Witness::new(&bus, "name", |_| ()).unwrap();
        let mut given = || {
            let by = Instant::now() + Duration::from_millis(500);
            while Instant::now() < by {
                if let Some(mut request) = hear.recv(Duration::from_millis(20)).unwrap() {
                    let sound = request.attachment(1 << 20).unwrap().unwrap();
                    let asked: HearingItsName =
                        serde_json::from_value(request.body.clone()).unwrap();
                    hear.reply(request, Ok(serde_json::json!({}))).unwrap();
                    return Some((asked.hearing, sound));
                }
            }
            None
        };
        witness.heard(&name(5, 0.95));
        assert!(given().is_none(), "there is no sound of it");
        witness.hears(&[1; 1_000]);
        witness.forget();
        witness.hears(&[2; 1_280]);
        witness.heard(&name(7, 0.89));
        assert!(given().is_none(), "it isn't sure");
        witness.heard(&NameHeard {
            rising: false,
            ..name(6, 0.95)
        });
        witness.hears(&[2; AFTER]);
        assert!(given().is_none(), "its last report, of a name heard awake");
        witness.forget();
        witness.hears(&[2; 1_280]);
        witness.heard(&name(7, 0.90));
        witness.heard(&name(7, 0.97));
        witness.hears(&[3; AFTER - 100]);
        assert!(given().is_none(), "the word isn't over");
        witness.hears(&[3; 1_280]);
        let sound = [[2, 0].repeat(1_280), [3, 0].repeat(AFTER)].concat();
        assert!(given() == Some((7, sound)), "all of it, and no more");
        assert!(given().is_none(), "once");
        // Woken by a hand, or the sound broke off, before it was whole.
        witness.heard(&name(8, 0.95));
        witness.forget();
        witness.hears(&[4; AFTER]);
        assert!(given().is_none(), "half a word");
        for block in 0..40 {
            witness.hears(&[block; 1_280]);
        }
        witness.heard(&name(9, 0.95));
        witness.hears(&[40; AFTER]);
        let (hearing, sound) = given().unwrap();
        assert_eq!((hearing, sound.len()), (9, 2 * (WINDOW + AFTER)));
        assert_eq!(sound.last_chunk(), Some(&[40, 0]));
        assert_eq!(sound[2 * WINDOW - 2], 39);
    }
}
