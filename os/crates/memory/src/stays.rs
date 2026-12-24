//! When someone came to the lamp and when they were gone, kept by the day for the night's tidy
//! (the PM's 22:16 on #12831): the routines are found in what the lamp noted and in this. The
//! world alone says it, as `arrived` and `left` in `world/state`'s `happened`; nothing here judges
//! who it was or whether they were there, and no name is known here.
//!
//! At each set time of day ([`pai_msgs::routines::LOOK_EVERY_MIN`]) it is also kept whether someone
//! is there, as the world's `here` says at that moment: so the night can be told on how many days
//! someone was there at a time, and on how many nobody was. A time the world didn't say it at, as
//! while the lamp was off, is not kept as nobody.
//!
//! The list is kept and numbered, so a missed message loses nothing. One read twice, as after a
//! start of this program, is on its day's page already ([`Pages::stay`]).
use crate::ahead::Clock;
use crate::pages::Pages;
use pai_msgs::{WorldEventKind, WorldHappened, WorldHere, WorldState};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// The bus name the watcher reads under.
const NAME: &str = "memory";
/// How often a waiting read looks at whether the server is stopping.
const LOOK: Duration = Duration::from_millis(500);

/// What is read of `world/state`.
#[derive(serde::Deserialize)]
struct Seen {
    #[serde(default)]
    happened: Option<WorldHappened>,
    #[serde(default)]
    here: Option<WorldHere>,
}

/// The last word of the world that was taken: which set time it was in, and when it was said.
#[derive(Default)]
struct Looks(Option<(i64, u64)>);

impl Looks {
    /// Whether a word said at `at_us`, in the set time `time`, is the first in it and follows the
    /// one before without a gap: then it says how it was as that time came.
    fn came(&mut self, time: i64, at_us: u64) -> bool {
        let lasts = WorldState::LASTS.as_micros() as u64;
        self.0
            .replace((time, at_us))
            .is_some_and(|(before, said)| before != time && at_us.saturating_sub(said) <= lasts)
    }
}

/// Which of the world's numbers were taken.
#[derive(Default)]
struct Taken(u64);

impl Taken {
    /// The comings and goings on `list` that weren't taken yet, each whether someone came and when
    /// it began to be so, on the bus's clock: a leaving is told a minute and more after the last
    /// sign of anyone, and is kept as of that sign.
    fn new_on(&mut self, list: &WorldHappened) -> Vec<(bool, u64)> {
        // The lamp started again, and the numbers with it.
        if list.n < self.0 {
            self.0 = 0;
        }
        let new = list
            .entries
            .iter()
            .filter(|entry| entry.n > self.0)
            .filter_map(|entry| match entry.kind {
                WorldEventKind::Arrived => Some((true, entry.since_us)),
                WorldEventKind::Left => Some((false, entry.since_us)),
                _ => None,
            })
            .collect();
        self.0 = list.n;
        new
    }
}

/// Keep each coming and going the world says on the bus at `root`, on `clock`, until `stop`.
pub fn watch(
    root: &Path,
    pages: Arc<Pages>,
    stop: Arc<AtomicBool>,
    clock: Clock,
    log: fn(&str),
) -> io::Result<thread::JoinHandle<()>> {
    let mut world = clock
        .bus(root)?
        .subscribe_typed(WorldState::TOPIC, NAME, WorldState::TYPE)?;
    thread::Builder::new()
        .name("memory-stays".to_owned())
        .spawn(move || {
            let mut taken = Taken::default();
            let mut looks = Looks::default();
            let mut failed = false;
            // One failing disk is told once, not at each word.
            let mut kept = |done: io::Result<bool>| match done {
                Ok(_) => failed = false,
                Err(_) if !failed => {
                    failed = true;
                    log("a coming or going could not be kept for the night");
                }
                Err(_) => {}
            };
            while !stop.load(Ordering::Relaxed) {
                let mut newest = match world.recv(LOOK) {
                    Ok(Some(message)) => message,
                    Ok(None) => continue,
                    Err(_) => {
                        thread::sleep(LOOK);
                        continue;
                    }
                };
                // Each holds the whole list, so the newest is enough. The one the bus keeps can come
                // after a newer one, as its file is replaced just after the message is sent.
                while let Ok(Some(message)) = world.recv(Duration::ZERO) {
                    if message.header.at_us >= newest.header.at_us {
                        newest = message;
                    }
                }
                if newest.header.source != WorldState::SOURCE {
                    continue;
                }
                let Ok(seen) = newest.parse::<Seen>() else {
                    continue;
                };
                if let Some(here) = seen.here {
                    let at_us = newest.header.at_us;
                    let at_unix_ms = clock.wall_ms_of(at_us);
                    if looks.came(pages.look_time(at_unix_ms), at_us) {
                        kept(pages.looked(at_unix_ms, here.someone));
                    }
                }
                for (came, at_us) in seen.happened.iter().flat_map(|list| taken.new_on(list)) {
                    kept(pages.stay(clock.wall_ms_of(at_us), came));
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Bus;
    use pai_local_time::LocalTime;
    use pai_msgs::Happened;
    use std::time::Instant;

    fn entry(n: u64, kind: WorldEventKind, at_us: u64, since_us: u64) -> Happened {
        Happened {
            n,
            kind,
            at_us,
            since_us,
            r#ref: None,
            heard: None,
            judged: None,
            said: None,
            went: None,
        }
    }

    fn list(entries: Vec<Happened>) -> WorldHappened {
        WorldHappened {
            picture: None,
            n: entries.last().map_or(0, |entry| entry.n),
            entries,
        }
    }

    #[test]
    fn each_is_taken_once_a_leaving_as_of_the_last_sign() {
        let mut taken = Taken::default();
        let first = list(vec![
            entry(7, WorldEventKind::Arrived, 10, 10),
            entry(8, WorldEventKind::FaceCame, 11, 11),
        ]);
        assert_eq!(taken.new_on(&first), [(true, 10)]);
        assert_eq!(taken.new_on(&first), []);
        let mut next = first.clone();
        next.entries.push(entry(9, WorldEventKind::Left, 90, 20));
        next.n = 9;
        assert_eq!(taken.new_on(&next), [(false, 20)]);
        // The lamp started again.
        let again = list(vec![entry(2, WorldEventKind::Arrived, 5, 5)]);
        assert_eq!(taken.new_on(&again), [(true, 5)]);
    }

    #[test]
    fn a_look_is_the_first_word_in_a_set_time_after_one_just_before() {
        let second = 1_000_000;
        let mut looks = Looks::default();
        assert!(!looks.came(7, 100 * second), "the program just began");
        assert!(!looks.came(7, 101 * second));
        assert!(looks.came(8, 102 * second));
        assert!(!looks.came(8, 103 * second), "once in it");
        assert!(
            !looks.came(9, 500 * second),
            "nothing was said as the time came"
        );
    }

    /// The world's word reaches its day's page through the bus, once, also when the list is read
    /// again from its beginning, as after a start; another's is passed over.
    #[test]
    fn what_the_world_says_on_the_bus_is_kept_once() {
        let dir = std::env::temp_dir().join(format!("lms-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (bus_root, store) = (dir.join("bus"), dir.join("store"));
        std::fs::create_dir_all(&bus_root).unwrap();
        std::fs::create_dir_all(&store).unwrap();
        let pages = Arc::new(Pages::open(&store, LocalTime::zone("UTC").unwrap(), 30).unwrap());
        let bus = Bus::new(&bus_root).unwrap();
        let say = |source: &str, list: &WorldHappened| {
            bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), source)
                .unwrap()
                .publish_json(
                    pai_ipc::monotonic_us(),
                    &serde_json::json!({"happened": list}),
                )
                .unwrap();
        };
        let kept = || {
            pages
                .tidy_read("owner", 2, crate::pages::now_unix_ms())
                .unwrap()
                .days
                .iter()
                .map(|day| day.text.clone())
                .collect::<String>()
        };
        let until = |done: &dyn Fn(&str) -> bool| {
            let end = Instant::now() + Duration::from_secs(5);
            while !done(&kept()) && Instant::now() < end {
                thread::sleep(Duration::from_millis(10));
            }
            kept()
        };
        // Nothing from before the pages were made is kept.
        thread::sleep(Duration::from_millis(20));
        let now = pai_ipc::monotonic_us();
        let came = entry(1, WorldEventKind::Arrived, now, now);
        let left = entry(2, WorldEventKind::Left, now, now);
        for lists in [
            vec![
                ("another", list(vec![left.clone()])),
                (WorldState::SOURCE, list(vec![came.clone()])),
            ],
            vec![(WorldState::SOURCE, list(vec![came, left]))],
        ] {
            let stop = Arc::new(AtomicBool::new(false));
            let watching = watch(
                &bus_root,
                Arc::clone(&pages),
                Arc::clone(&stop),
                Clock::Host,
                |_| {},
            )
            .unwrap();
            let both = lists.len() == 1;
            for (source, list) in &lists {
                say(source, list);
            }
            let text = until(&|text| text.contains(if both { "nobody there" } else { "came" }));
            assert_eq!(text.matches("someone came").count(), 1, "{text}");
            assert_eq!(text.contains("nobody there"), both, "{text}");
            stop.store(true, Ordering::Relaxed);
            watching.join().unwrap();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
