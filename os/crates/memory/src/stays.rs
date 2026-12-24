//! When someone came to the lamp and when they were gone, kept by the day for the night's tidy
//! (the PM's 22:16 on #12831): the routines are found in what the lamp noted and in this. The
//! world alone says it (`world/events`' `arrived` and `left`); nothing here judges who it was or
//! whether they were there, and no name is known here.
use crate::ahead::Clock;
use crate::pages::Pages;
use pai_msgs::{WorldEvent, WorldEventKind, WorldState};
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

/// What a day's line says of `event`, and when it began to be so, on the bus's clock: a leaving
/// is told a minute and more after the last sign of anyone, and is kept as of that sign. None for
/// every other event.
fn told(event: &WorldEvent) -> Option<(bool, u64)> {
    let came = match event.kind {
        WorldEventKind::Arrived => true,
        WorldEventKind::Left => false,
        _ => return None,
    };
    Some((came, event.since_us.unwrap_or(event.at_us)))
}

/// Keep each coming and going the world says on the bus at `root`, on `clock`, until `stop`.
pub fn watch(
    root: &Path,
    pages: Arc<Pages>,
    stop: Arc<AtomicBool>,
    clock: Clock,
    log: fn(&str),
) -> io::Result<thread::JoinHandle<()>> {
    let mut events = clock
        .bus(root)?
        .subscribe_typed(WorldEvent::TOPIC, NAME, WorldEvent::TYPE)?;
    thread::Builder::new()
        .name("memory-stays".to_owned())
        .spawn(move || {
            let mut failed = false;
            while !stop.load(Ordering::Relaxed) {
                let message = match events.recv(LOOK) {
                    Ok(Some(message)) => message,
                    Ok(None) => continue,
                    Err(_) => {
                        thread::sleep(LOOK);
                        continue;
                    }
                };
                if message.header.source != WorldState::SOURCE {
                    continue;
                }
                let Some((came, at_us)) =
                    message.parse::<WorldEvent>().ok().as_ref().and_then(told)
                else {
                    continue;
                };
                match pages.stay(clock.wall_ms_of(at_us), came) {
                    Ok(_) => failed = false,
                    Err(_) if !failed => {
                        failed = true;
                        log("a coming or going could not be kept for the night");
                    }
                    Err(_) => {}
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Bus;
    use pai_local_time::LocalTime;
    use std::time::Instant;

    fn event(kind: WorldEventKind, at_us: u64, since_us: Option<u64>) -> WorldEvent {
        WorldEvent {
            kind,
            at_us,
            r#ref: None,
            since_us,
        }
    }

    #[test]
    fn a_leaving_is_kept_as_of_the_last_sign_and_nothing_else_is_told() {
        assert_eq!(
            told(&event(WorldEventKind::Arrived, 9, Some(9))),
            Some((true, 9))
        );
        assert_eq!(
            told(&event(WorldEventKind::Left, 90, Some(20))),
            Some((false, 20))
        );
        assert_eq!(
            told(&event(WorldEventKind::Left, 90, None)),
            Some((false, 90))
        );
        for kind in [
            WorldEventKind::FaceCame,
            WorldEventKind::FaceGone,
            WorldEventKind::Known,
            WorldEventKind::Touch,
        ] {
            assert_eq!(told(&event(kind, 9, None)), None);
        }
    }

    /// The world's word reaches the day it was, on the bus; another's is passed over.
    #[test]
    fn what_the_world_says_on_the_bus_is_kept() {
        let dir = std::env::temp_dir().join(format!("lms-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (bus_root, store) = (dir.join("bus"), dir.join("store"));
        std::fs::create_dir_all(&bus_root).unwrap();
        std::fs::create_dir_all(&store).unwrap();
        let pages = Arc::new(Pages::open(&store, LocalTime::zone("UTC").unwrap(), 30).unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let watching = watch(
            &bus_root,
            Arc::clone(&pages),
            Arc::clone(&stop),
            Clock::Host,
            |_| {},
        )
        .unwrap();
        let bus = Bus::new(&bus_root).unwrap();
        let say = |source: &str, kind| {
            let now = pai_ipc::monotonic_us();
            bus.publisher_declared(WorldEvent::TOPIC, &WorldEvent::declaration(), source)
                .unwrap()
                .publish_json(now, &event(kind, now, Some(now)))
                .unwrap();
        };
        say("another", WorldEventKind::Left);
        say(WorldState::SOURCE, WorldEventKind::Arrived);
        let kept = || {
            pages
                .tidy_read("owner", 2, crate::pages::now_unix_ms())
                .unwrap()
                .days
                .iter()
                .map(|day| day.text.clone())
                .collect::<String>()
        };
        let until = Instant::now() + Duration::from_secs(5);
        while kept().is_empty() && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
        let text = kept();
        assert_eq!(text.matches("someone came").count(), 1, "{text}");
        assert!(!text.contains("nobody there"), "{text}");
        stop.store(true, Ordering::Relaxed);
        watching.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
