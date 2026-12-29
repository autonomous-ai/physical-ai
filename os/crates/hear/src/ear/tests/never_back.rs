use super::*;

/// The one thread that reads is held, as a call that blocks would hold it.
fn holds(room: &Room) {
    room.reads.as_ref().unwrap().spawn(async {
        thread::sleep(Duration::from_secs(3_600));
    });
}

fn says_a_line(room: &mut Room) {
    room.hears(500, false);
    room.hears(1_000, true);
    room.hears(1_500, false);
}

/// How the ear ended, if it did within `secs`. No sound is sent meanwhile: one that has ended takes none, and
/// `Room::hears` would wait for it for good.
fn ends_within(room: &mut Room, secs: u64) -> Option<io::Result<()>> {
    let by = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < by {
        if room.ear.as_ref().unwrap().is_finished() {
            let ended = room.ear.replace(thread::spawn(|| Ok(()))).unwrap();
            return Some(ended.join().unwrap());
        }
        thread::sleep(Duration::from_millis(200));
    }
    None
}

#[test]
fn a_reading_whose_thread_is_blocked_ends_it_while_the_service_answers() {
    let mut room = Room::new("blocked");
    room.senses(true);
    holds(&room);
    says_a_line(&mut room);
    let ended = ends_within(&mut room, crate::stuck::LIMIT.as_secs() + 20).expect("it ends");
    let why = ended.unwrap_err().to_string();
    assert!(why.contains("has not come back"), "{why}");
}

/// A mute, a closed slide and sleep are the gate's word, which the next start reads: none of them ends it, and one
/// begun while the gate says shut hears nothing.
#[test]
fn a_mute_drops_what_waits_and_ends_nothing() {
    let mut room = Room::new("muted-stuck");
    room.senses(true);
    holds(&room);
    says_a_line(&mut room);
    room.senses(false);
    assert!(ends_within(&mut room, crate::stuck::LIMIT.as_secs() + 8).is_none());
}

#[test]
fn begun_while_shut_it_hears_nothing() {
    let mut room = Room::new("begun-shut");
    room.senses(false);
    says_a_line(&mut room);
    assert!(room.line().is_none());
}

#[test]
fn lines_that_are_read_end_nothing() {
    let mut room = Room::new("read-fine");
    room.senses(true);
    says_a_line(&mut room);
    assert!(room.over().words.is_some());
    assert!(ends_within(&mut room, crate::stuck::LIMIT.as_secs() + 8).is_none());
}
