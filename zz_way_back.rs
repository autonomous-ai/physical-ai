//! The build in homes over a store Brain v3 wrote.
use pai_schedule::{engine::{Engine, Persistence}, time::ClockSample};
use std::{cell::RefCell, fs, io, rc::Rc};
const WALL: i64 = 1_791_964_800_000;
#[derive(Clone, Default)]
struct Memory(Rc<RefCell<Option<Vec<u8>>>>);
impl Persistence for Memory {
    fn load(&self) -> io::Result<Option<Vec<u8>>> { Ok(self.0.borrow().clone()) }
    fn commit(&mut self, bytes: &[u8]) -> io::Result<()> { *self.0.borrow_mut() = Some(bytes.to_owned()); Ok(()) }
}
fn now(ms: u64) -> ClockSample {
    ClockSample { unix_ms: WALL + ms as i64, boot_ms: ms, boot_id: "schedule-forward-test".into(), wall_trusted: true }
}
fn store(name: &str) -> Memory {
    let to = std::env::var("WAY_BACK").unwrap();
    Memory(Rc::new(RefCell::new(Some(fs::read(format!("{to}/{name}.json")).unwrap()))))
}
#[test]
fn today_it_refuses_the_whole_store() {
    assert!(Engine::open(store("today"), "Etc/UTC", &now(0), "fedcba9876543210fedcba9876543210").is_err());
}
#[test]
fn mended_the_timer_and_the_daily_one_ring() {
    let disk = store("mended");
    let mut engine = Engine::open(disk.clone(), "Etc/UTC", &now(0), "fedcba9876543210fedcba9876543210").unwrap();
    assert_eq!(engine.store_id(), "0123456789abcdef0123456789abcdef");
    assert_eq!(engine.counts(&now(0)), (2, 0, 0), "the timer and the daily one");
    engine.tick(&now(600_000)).unwrap();
    assert_eq!(engine.counts(&now(600_000)).1, 1, "the timer is due");
    engine.tick(&now(1_200_000)).unwrap();
    assert_eq!(engine.counts(&now(1_200_000)).1, 2, "the daily one is due");
    fs::write(format!("{}/back.json", std::env::var("WAY_BACK").unwrap()), disk.load().unwrap().unwrap()).unwrap();
}
