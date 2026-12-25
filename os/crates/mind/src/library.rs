//! The acts the lamp can do, as both minds have them (contract 0.197): `pai-act`'s own list
//! (`act/library`), each name with the line that says what it shows. A file added on the lamp is
//! in the next thing either mind is told, with no restart. Before the list has come there is no
//! act to offer, and nothing is said of any.
use pai_bus::Bus;
use pai_msgs::ActLibrary;
use std::sync::{Arc, Mutex};

/// The newest list, kept by a thread of its own for as long as anyone holds this.
#[derive(Clone, Default)]
pub struct Library(Arc<Mutex<Arc<ActLibrary>>>);

/// `act/library`, from its one writer, checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(
        ActLibrary::TOPIC,
        name,
        ActLibrary::TYPE,
        ActLibrary::WRITERS,
    )
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-act.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(ActLibrary::TOPIC, name, ActLibrary::TYPE)
}

impl Library {
    /// Read from now on, under `name`.
    pub fn read(bus: &Bus, name: &str) -> Self {
        let library = Self::default();
        let held = Arc::downgrade(&library.0);
        let reading = subscribe(bus, name).and_then(|mut said| {
            std::thread::Builder::new()
                .name("mind-library".into())
                .spawn(move || {
                    while let Some(kept) = held.upgrade() {
                        match said.recv(pai_msgs::ActNow::EVERY) {
                            Ok(Some(message)) => {
                                if let Ok(now) = message.parse::<ActLibrary>()
                                    && now.check().is_ok()
                                {
                                    Self(kept).set(now);
                                }
                            }
                            Ok(None) => {}
                            Err(_) => std::thread::sleep(pai_msgs::ActNow::EVERY),
                        }
                    }
                })
        });
        if let Err(error) = reading {
            eprintln!("{name}: act/library is not read, and no act is offered: {error}");
        }
        library
    }

    fn set(&self, now: ActLibrary) {
        if let Ok(mut kept) = self.0.lock()
            && **kept != now
        {
            *kept = Arc::new(now);
        }
    }

    /// The list now: empty before one has come.
    pub fn now(&self) -> Arc<ActLibrary> {
        self.0.lock().map(|kept| kept.clone()).unwrap_or_default()
    }
}

/// The list as a model is told it, one line an act. None for none.
pub fn told(library: &ActLibrary) -> Option<String> {
    let line = |act: &pai_msgs::NamedAct| format!("{}: {}", act.name, act.line.trim());
    let lines: Vec<String> = library.acts.iter().map(line).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// [`told`] for the thinking, which asks other lamps by an act's name: each that they can do with it
/// says so (`docs/lamps.md`). The talker has those names in its own function.
pub fn told_with_lamps(library: &ActLibrary) -> Option<String> {
    let line = |act: &pai_msgs::NamedAct| {
        let open = if act.open {
            " Other lamps can do it with you."
        } else {
            ""
        };
        format!("{}: {}{open}", act.name, act.line.trim())
    };
    let lines: Vec<String> = library.acts.iter().map(line).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The names every body plays today, as a library, for the tests that aren't about the list.
#[cfg(test)]
pub(crate) fn todays() -> Arc<ActLibrary> {
    of(&pai_msgs::BodyMoveRequest::NAMED.map(|name| (name, "one of your moves")))
}

#[cfg(test)]
pub(crate) fn of(acts: &[(&str, &str)]) -> Arc<ActLibrary> {
    let acts = acts.iter().map(|(name, line)| pai_msgs::NamedAct {
        name: (*name).into(),
        line: (*line).into(),
        digest: "0".repeat(64),
        open: false,
    });
    let library = ActLibrary {
        acts: acts.collect(),
    };
    library.check().expect("a library");
    Arc::new(library)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_act_added_on_the_lamp_is_told_with_no_restart() {
        let library = Library::default();
        assert_eq!(told(&library.now()), None);
        library.set((*of(&[("nod", "Nods, for yes.")])).clone());
        assert_eq!(told(&library.now()).unwrap(), "nod: Nods, for yes.");
        library.set((*of(&[("nod", "Nods, for yes."), ("kf_07", "A moth at a window.")])).clone());
        assert_eq!(
            told(&library.now()).unwrap(),
            "nod: Nods, for yes.\nkf_07: A moth at a window."
        );
    }

    #[test]
    fn the_list_is_read_from_the_bus_as_it_changes() {
        let dir = std::path::PathBuf::from(format!("/tmp/bl-lib-{}", std::process::id()));
        let bus = Bus::new(&dir).unwrap();
        let library = Library::read(&bus, "test");
        let mut says = bus
            .publisher_declared(ActLibrary::TOPIC, &ActLibrary::declaration(), "act")
            .unwrap();
        for acts in [
            of(&[("nod", "Nods.")]),
            of(&[("kf_07", "A moth."), ("nod", "Nods.")]),
        ] {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while *library.now() != *acts && std::time::Instant::now() < until {
                let _ = says.publish_json(pai_bus::monotonic_us(), &*acts);
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(library.now(), acts);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
