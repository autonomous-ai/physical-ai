//! What other programs know of a line's sound: whether a person speaks in it, as `pai-ears` has the model that knows one
//! from a motor (`ears/somebody`, contract 0.306), and whose voice it is among those heard lately, by `pai-same-voice`
//! (`voices/whose`, contract 0.327). What they say goes with the line and changes nothing here.
use pai_bus::{Bus, Writer, service::Client};
use pai_msgs::{GoesOn, Somebody, VoiceOf, WhoseVoice};
use serde::de::DeserializeOwned;
use std::{
    io,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

/// A line, up to its pause since `since_us` where it is about that, and its sound from the cleaned microphone.
pub struct Asked {
    pub line: String,
    pub since_us: u64,
    pub sound: Vec<i16>,
    /// What is asked of it beside that.
    pub body: serde_json::Value,
}

/// What waits to be asked, one for each line.
#[derive(Default)]
struct Waits {
    asked: Vec<Asked>,
    over: bool,
}

type Shared = Arc<(Mutex<Waits>, Condvar)>;

fn open(shared: &Shared) -> MutexGuard<'_, Waits> {
    shared.0.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks on a thread of its own, so that nothing waits for it. Dropped, it asks no more.
pub struct Asker(Shared);

/// A private service that is handed sound.
struct Service {
    name: &'static str,
    of: &'static str,
    server: &'static [Writer],
}

impl Asker {
    /// Asks the ears. `told` gets each answer there is: the line, since when it paused, and how sure they are that a person
    /// speaks, in hundredths. An answer is of no use after `within`: the line has its words by then.
    pub fn of_somebody(
        bus: &Bus,
        within: Duration,
        told: impl Fn(String, u64, u8) + Send + 'static,
    ) -> io::Result<Self> {
        let service = Service {
            name: Somebody::SERVICE,
            of: Somebody::TYPE,
            server: Somebody::SERVER,
        };
        Self::new(
            bus,
            service,
            within,
            move |asked, somebody: Option<Somebody>| {
                let somebody = somebody.filter(|somebody| somebody.check().is_ok());
                if let Some(sure) = somebody.and_then(|somebody| somebody.sure) {
                    told(asked.line, asked.since_us, (sure * 100.0).round() as u8);
                }
            },
        )
    }

    /// Asks whose voice it is. `told` gets the line and the voice's number.
    pub fn of_whose(
        bus: &Bus,
        within: Duration,
        told: impl Fn(String, u64) + Send + 'static,
    ) -> io::Result<Self> {
        let service = Service {
            name: WhoseVoice::SERVICE,
            of: WhoseVoice::TYPE,
            server: WhoseVoice::SERVER,
        };
        Self::new(
            bus,
            service,
            within,
            move |asked, whose: Option<WhoseVoice>| {
                if let Some(voice) = whose.unwrap_or_default().voice {
                    told(asked.line, voice);
                }
            },
        )
    }

    /// Asks whose voice goes on in a line. `told` gets the line and the answer, with none when nobody could say: the next
    /// piece is asked about after it.
    pub fn of_goes_on(
        bus: &Bus,
        within: Duration,
        told: impl Fn(String, Option<VoiceOf>) + Send + 'static,
    ) -> io::Result<Self> {
        let service = Service {
            name: GoesOn::SERVICE,
            of: GoesOn::TYPE,
            server: GoesOn::SERVER,
        };
        Self::new(
            bus,
            service,
            within,
            move |asked, goes_on: Option<GoesOn>| {
                told(asked.line, goes_on.and_then(|goes_on| goes_on.voice));
            },
        )
    }

    fn new<T: DeserializeOwned>(
        bus: &Bus,
        Service { name, of, server }: Service,
        within: Duration,
        told: impl Fn(Asked, Option<T>) + Send + 'static,
    ) -> io::Result<Self> {
        // Off Linux no kernel names a server, and a test is no service.
        let mut asks = if cfg!(all(target_os = "linux", not(test))) {
            Client::new_private_from(bus, name, of, crate::ear::NAME, server)?
        } else {
            Client::new_private(bus, name, of, crate::ear::NAME)?
        };
        let shared = Shared::default();
        let waits = Arc::clone(&shared);
        thread::spawn(move || {
            let mut count = 0_u64;
            while let Some(asked) = next(&waits) {
                count += 1;
                let id = format!("{}-{count}", asked.line);
                let sound: Vec<u8> = asked.sound.iter().flat_map(|s| s.to_le_bytes()).collect();
                let answer = asks.call_attached(&id, &asked.body, Some(&sound), 0, within);
                // None if nobody is there, or too late: the line goes without.
                let answer = answer.ok();
                told(
                    asked,
                    answer.and_then(|(answer, _)| serde_json::from_value(answer).ok()),
                );
            }
        });
        Ok(Self(shared))
    }

    /// In place of one that still waits for the same line: that had less of it.
    pub fn ask(&self, asked: Asked) {
        let mut waits = open(&self.0);
        waits.asked.retain(|waits| waits.line != asked.line);
        waits.asked.push(asked);
        self.0.1.notify_one();
    }

    /// The senses shut: no sound from before it is asked about.
    pub fn forget(&self) {
        open(&self.0).asked.clear();
    }
}

impl Drop for Asker {
    fn drop(&mut self) {
        *open(&self.0) = Waits {
            asked: Vec::new(),
            over: true,
        };
        self.0.1.notify_one();
    }
}

/// The one that has waited longest; none once nobody asks any more.
fn next(shared: &Shared) -> Option<Asked> {
    let empty = |waits: &mut Waits| waits.asked.is_empty() && !waits.over;
    let waits = shared.1.wait_while(open(shared), empty);
    let mut waits = waits.unwrap_or_else(PoisonError::into_inner);
    (!waits.over).then(|| waits.asked.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{Writer, caller::Caller, service::Server};

    #[test]
    fn of_one_line_the_newer_is_asked_and_after_a_mute_neither() {
        let short = Some(std::env::temp_dir()).filter(|at| at.as_os_str().len() < 32);
        let root = short.unwrap_or("/tmp".into());
        let root = root.join(format!("hear-somebody-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-hear.service".into()),
        };
        let allowed = &[Writer::new("pai-hear.service", "root")];
        let (service, of) = (Somebody::SERVICE, Somebody::TYPE);
        let ears = Server::bind_private_for_test(&bus, service, of, "test", allowed, caller);
        let mut ears = ears.unwrap();
        let asker = Asker::of_somebody(&bus, Duration::from_secs(20), |_, _, _| ()).unwrap();
        let ask = |line: &str, samples: usize| {
            let (line, sound) = (line.to_owned(), vec![1; samples]);
            asker.ask(Asked {
                line,
                since_us: 1,
                sound,
                body: serde_json::json!({}),
            });
        };
        // How much is sent with the next one. While it is being asked, those of `then` wait.
        let mut asked = |then: &dyn Fn()| {
            let mut request = loop {
                if let Some(request) = ears.recv(Duration::from_secs(20)).unwrap() {
                    break request;
                }
            };
            then();
            let sound = request.attachment(1 << 20).unwrap().unwrap();
            ears.reply(request, Ok(serde_json::json!({}))).unwrap();
            sound.len() / 2
        };
        ask("a", 1);
        let first = asked(&|| {
            ask("b", 2);
            ask("b", 3);
            ask("c", 4);
        });
        let second = asked(&|| ());
        let third = asked(&|| {
            ask("d", 5);
            asker.forget();
            ask("e", 6);
        });
        let of = [first, second, third, asked(&|| ())];
        assert_eq!(of, [1, 3, 4, 6]);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
