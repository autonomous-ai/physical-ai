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

    /// The reflexes aren't theirs to choose.
    fn set(&self, mut now: ActLibrary) {
        now.acts.retain(|act| !act.reflex);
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

/// The list as a model is told it for what it does by its own idea, one line an act. None for none. One the lamp stays
/// as ([`standing`]) isn't on it: how tall it stands is asked for by somebody, and is then theirs.
pub fn told(library: &ActLibrary) -> Option<String> {
    lines(library.acts.iter().filter(|act| !act.stays))
}

/// The same of the acts the lamp stays as (contract 0.526), which the talk calls for whoever asks.
pub fn standing(library: &ActLibrary) -> Option<String> {
    lines(library.acts.iter().filter(|act| act.stays))
}

fn lines<'a>(acts: impl Iterator<Item = &'a pai_msgs::NamedAct>) -> Option<String> {
    let line = |act: &pai_msgs::NamedAct| format!("{}: {}", act.name, act.line.trim());
    let lines: Vec<String> = acts.map(line).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Whether `call` asks for an act that the lamp stays as.
pub fn stays(library: &ActLibrary, call: &crate::Call) -> bool {
    call.name == crate::acts::ACT
        && (library.acts.iter()).any(|act| act.stays && call.args["name"] == act.name.as_str())
}

/// The acts there are today, as a library, for the tests that aren't about the list.
#[cfg(test)]
pub(crate) fn todays() -> Arc<ActLibrary> {
    let acts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../acts/acts");
    let files = std::fs::read_dir(acts).unwrap();
    let mut names: Vec<String> = files
        .filter_map(|file| {
            Some(
                file.unwrap()
                    .file_name()
                    .to_str()?
                    .strip_suffix(".py")?
                    .into(),
            )
        })
        .collect();
    names.sort();
    let there: Vec<(&str, &str)> = (names.iter())
        .map(|name| (name.as_str(), "one of your moves"))
        .collect();
    let mut library = (*of(&there)).clone();
    for act in &mut library.acts {
        let file = std::fs::read_to_string(format!("{acts}/{}.py", act.name)).unwrap();
        act.stays = file.contains("STAYS = True\n");
    }
    Arc::new(library)
}

#[cfg(test)]
pub(crate) fn of(acts: &[(&str, &str)]) -> Arc<ActLibrary> {
    let acts = acts.iter().map(|(name, line)| pai_msgs::NamedAct {
        name: (*name).into(),
        line: (*line).into(),
        digest: "0".repeat(64),
        open: false,
        voice: None,
        voice_only: false,
        says: Vec::new(),
        reflex: false,
        stays: false,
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

    /// How tall it stands is told apart from what it does by its own idea.
    #[test]
    fn an_act_it_stays_as_is_for_whoever_asks() {
        let acts = todays();
        let named = |told: Option<String>| -> Vec<String> {
            let told = told.unwrap();
            let names = told.lines().filter_map(|line| line.split_once(": "));
            names.map(|(name, _)| name.to_owned()).collect()
        };
        assert_eq!(named(standing(&acts)), ["crouch", "sit", "stand_tall"]);
        let own = named(told(&acts));
        assert!(own.iter().any(|name| name == "nod") && !own.iter().any(|name| name == "sit"));
        let call = |name: &str, args| crate::Call {
            id: String::new(),
            name: name.into(),
            args,
        };
        let act = |name: &str| call(crate::acts::ACT, serde_json::json!({"name": name}));
        assert!(stays(&acts, &act("sit")) && !stays(&acts, &act("nod")));
        assert!(!stays(
            &acts,
            &call("look", serde_json::json!({"name": "sit"}))
        ));
    }

    #[test]
    fn an_act_added_on_the_lamp_is_told_with_no_restart() {
        let library = Library::default();
        assert_eq!(told(&library.now()), None);
        library.set((*of(&[("nod", "Nods, for yes.")])).clone());
        assert_eq!(told(&library.now()).unwrap(), "nod: Nods, for yes.");
        let mut more = (*of(&[
            ("nod", "Nods, for yes."),
            ("hm", "Hm?"),
            ("kf_07", "A moth at a window."),
        ]))
        .clone();
        // What it does by itself is nobody's to choose.
        more.acts[1].reflex = true;
        library.set(more);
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
