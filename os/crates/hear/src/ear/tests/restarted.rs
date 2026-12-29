//! eighth, 29 Dec: pai-sound or pai-gate begins anew beside a running ear (8179783257). Not for a branch.
use super::*;

fn say(room: &mut Room) -> Option<bool> {
    while room.lines.recv(Duration::ZERO).unwrap().is_some() {}
    room.hears(1_000, true);
    room.hears(700, false);
    let by = Instant::now() + Duration::from_secs(15);
    while Instant::now() < by {
        room.hears(20, false);
        while let Some(message) = room.lines.recv(Duration::from_millis(20)).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            if line.r#final {
                return Some(line.words.is_some());
            }
        }
    }
    None
}

/// The writer goes, is away for `away`, and another of the same name comes, its count from nought.
fn sound_anew(room: &mut Room, away: Duration) {
    let bus = Bus::new(&room.root).unwrap();
    let spare = bus.publisher_declared("spare/audio", &Audio::declaration(), "test").unwrap();
    drop(std::mem::replace(&mut room.sound, spare));
    thread::sleep(away);
    room.sound = bus.publisher_declared(SOUND, &Audio::declaration(), "test").unwrap();
    room.sequence = 0;
}

fn gate_anew(room: &mut Room, away: Duration) {
    let bus = Bus::new(&room.root).unwrap();
    let spare = bus.publisher_declared("spare/senses", &GateSenses::declaration(), "test").unwrap();
    let open = {
        let mut gate = room.senses.lock().unwrap();
        let open = gate.open.take();
        drop(std::mem::replace(&mut gate.says, spare));
        open
    };
    thread::sleep(away);
    let mut gate = room.senses.lock().unwrap();
    gate.says = bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "test").unwrap();
    gate.open = open;
}

fn after(name: &str, what: fn(&mut Room, Duration), away: Duration) {
    let mut room = Room::new(name);
    room.senses(true);
    assert_eq!(say(&mut room), Some(true), "{name}: words before");
    for turn in 1..=3 {
        what(&mut room, away);
        thread::sleep(Duration::from_secs(2));
        let had: Vec<_> = (0..3).map(|_| say(&mut room)).collect();
        println!("{name}: anew {turn}, away {} s: {had:?}", away.as_secs());
        assert!(had.contains(&Some(true)), "{name}: DEAF after the writer began anew");
    }
}

#[test]
fn anew_sound_at_once() {
    after("sa", sound_anew, Duration::ZERO);
}

#[test]
fn anew_sound_after_a_while() {
    after("sw", sound_anew, Duration::from_secs(8));
}

#[test]
fn anew_gate_at_once() {
    after("ga", gate_anew, Duration::ZERO);
}

#[test]
fn anew_gate_after_a_while() {
    after("gw", gate_anew, Duration::from_secs(8));
}

#[test]
fn anew_both_after_a_while() {
    fn both(room: &mut Room, away: Duration) {
        gate_anew(room, away);
        sound_anew(room, away);
    }
    after("bw", both, Duration::from_secs(8));
}
