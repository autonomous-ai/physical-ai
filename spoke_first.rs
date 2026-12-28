
/// Somebody has spoken for three seconds, and then something sounds a little like the lamp's name.
#[test]
fn awake_a_weak_name_behind_other_words_is_told_as_such() {
    let mut told = Vec::new();
    for (name, score) in [("behind-weak", 0.6), ("behind-sure", 0.95)] {
        let (mut room, _says) = asleep(name);
        room.senses(true);
        let begins_us = room.clock.unwrap();
        room.voice = called_beside::RADIO;
        room.hears(3_000, true);
        room.voice = ITS_NAME;
        room.hears(2_000, true);
        room.voice = called_beside::RADIO;
        room.hears(300, true);
        let bus = Bus::new(&room.root).unwrap();
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let now_us = room.clock.unwrap();
        let heard = NameHeard {
            hearing: begins_us + 4_600_000,
            score,
            ago_ms: u32::try_from((now_us - begins_us - 4_800_000) / 1_000).unwrap(),
            rising: false,
        };
        thread::sleep(Duration::from_millis(300));
        names.publish_json(now_us, &heard).unwrap();
        thread::sleep(Duration::from_millis(300));
        room.hears(600, true);
        let line = room.over_in_quiet();
        let named = line.sound.unwrap().named;
        eprintln!("SPOKE-FIRST {name}: named {named}, words_before_name {}", line.words_before_name);
        told.push((name, named, line.words_before_name));
    }
    assert!(told.iter().all(|(_, named, before)| !named || *before), "{told:?}");
}
