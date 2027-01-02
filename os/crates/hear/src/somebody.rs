//! What other programs know of a line's sound: whether a person speaks in it, as `pai-ears` has the model that knows one
//! from a motor (`ears/somebody`, contract 0.306), and whose voice it is among those heard lately, by `pai-same-voice`
//! (`voices/whose`, contract 0.332). What they say goes with the line and changes nothing here.
use pai_bus::{Bus, Writer, service::Client};
use pai_msgs::{Somebody, WhoseVoice};
use serde::de::DeserializeOwned;
use std::{
    io,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

/// Which of a line's sound it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// The line's own.
    Line,
    /// Of whoever called the lamp in the middle of it, from the name on.
    Caller,
    /// Of whoever speaks in it now, after that.
    Now,
}

/// A line, up to its pause since `since_us` where it is about that (0 where it isn't), and its sound from the cleaned microphone.
pub struct Asked {
    pub line: String,
    pub of: Of,
    pub since_us: u64,
    pub sound: Vec<i16>,
}

impl Asked {
    /// What `pai-same-voice` calls its sound by: a line by its own id, a piece of one by that and since when it sounds.
    fn called(&self) -> String {
        match self.of {
            Of::Line => self.line.clone(),
            Of::Caller | Of::Now => format!("{}/{}", self.line, self.since_us),
        }
    }
}

/// What the ears say of whether a person speaks, or that they said nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Person {
    Sure(u8),
    /// They answered and can't say.
    Unsure,
    /// No answer: they aren't there, or are silent.
    Silent,
}

/// Whether the number for a person is still on its way: what was asked last, and whether the ears answered then.
pub struct Awaited {
    asked: Option<(String, u64)>,
    answers: bool,
}

impl Default for Awaited {
    fn default() -> Self {
        Self {
            asked: None,
            answers: true,
        }
    }
}

impl Awaited {
    pub fn asked(&mut self, line: &str, since_us: u64) {
        self.asked = Some((line.to_owned(), since_us));
    }

    pub fn said(&mut self, line: &str, since_us: u64, said: Person) {
        let of_it = |(of, since): &mut (String, u64)| of == line && *since == since_us;
        self.asked.take_if(of_it);
        self.answers = said != Person::Silent;
    }

    /// Nothing of what was asked is waited for any more. Whether the ears answer stays known.
    pub fn forget(&mut self) {
        self.asked = None;
    }

    /// Silent, nobody waits for them until they answer again.
    pub fn to_come(&self, line: &str, since_us: u64) -> bool {
        self.answers
            && (self.asked.as_ref()).is_some_and(|(of, since)| of == line && *since == since_us)
    }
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
    /// What goes with the sound.
    body: fn(&Asked) -> serde_json::Value,
}

impl Asker {
    /// Asks the ears. `told` gets what came of each asking: the line, since when it paused, and how sure they are that a
    /// person speaks, in hundredths, or why there is no number. An answer is of no use after `within`.
    pub fn of_somebody(
        bus: &Bus,
        within: Duration,
        told: impl Fn(String, u64, Person) + Send + 'static,
    ) -> io::Result<Self> {
        let service = Service {
            name: Somebody::SERVICE,
            of: Somebody::TYPE,
            server: Somebody::SERVER,
            body: |_| serde_json::json!({}),
        };
        Self::new(
            bus,
            service,
            within,
            move |asked, somebody: Option<Somebody>| {
                let said = somebody.map_or(Person::Silent, |somebody| {
                    let sure = somebody.sure.filter(|_| somebody.check().is_ok());
                    sure.map_or(Person::Unsure, |sure| {
                        Person::Sure((sure * 100.0).round() as u8)
                    })
                });
                told(asked.line, asked.since_us, said);
            },
        )
    }

    /// Asks whose voice it is. `told` gets the line, which of its sound that was and since when, and the voice's number, if it
    /// can be told, with those of what was asked before that are known better now.
    pub fn of_whose(
        bus: &Bus,
        within: Duration,
        told: impl Fn(String, Of, u64, WhoseVoice) + Send + 'static,
    ) -> io::Result<Self> {
        let service = Service {
            name: WhoseVoice::SERVICE,
            of: WhoseVoice::TYPE,
            server: WhoseVoice::SERVER,
            body: |asked| serde_json::json!({"of": asked.called()}),
        };
        Self::new(
            bus,
            service,
            within,
            move |asked, whose: Option<WhoseVoice>| {
                if let Some(whose) = whose {
                    told(asked.line, asked.of, asked.since_us, whose);
                }
            },
        )
    }

    fn new<T: DeserializeOwned>(
        bus: &Bus,
        Service {
            name,
            of,
            server,
            body,
        }: Service,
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
                let answer = asks.call_attached(&id, &body(&asked), Some(&sound), 0, within);
                // Nobody there, or too late: the line goes without.
                let answer = answer.ok();
                told(
                    asked,
                    answer.and_then(|(answer, _)| serde_json::from_value(answer).ok()),
                );
            }
        });
        Ok(Self(shared))
    }

    /// In place of one that still waits for the same of a line: that had less of it.
    pub fn ask(&self, asked: Asked) {
        let mut waits = open(&self.0);
        (waits.asked).retain(|waits| (&waits.line, waits.of) != (&asked.line, asked.of));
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
    fn ears_that_were_silent_are_not_waited_for_until_they_answer() {
        let mut person = Awaited::default();
        person.asked("run-line-1", 10);
        assert!(person.to_come("run-line-1", 10));
        assert!(!person.to_come("run-line-1", 20), "of another pause");
        person.said("run-line-1", 10, Person::Silent);
        assert!(!person.to_come("run-line-1", 10), "there is none");
        person.asked("run-line-1", 20);
        assert!(!person.to_come("run-line-1", 20), "they were silent");
        // An answer that says nothing is one too.
        person.said("run-line-1", 20, Person::Unsure);
        person.asked("run-line-2", 30);
        assert!(person.to_come("run-line-2", 30));
        person.forget();
        assert!(!person.to_come("run-line-2", 30));
    }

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
                of: Of::Line,
                since_us: 1,
                sound,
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
