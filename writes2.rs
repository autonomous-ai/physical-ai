
fn zz_every(minutes: u32, window: Option<(&str, &str)>) -> When {
    When::Every { minutes: Some(minutes), hours: None, from: window.map(|w| w.0.into()), to: window.map(|w| w.1.into()), zone: None }
}

/// What today's line stores, for the build in homes to open.
#[test]
fn zz_writes() {
    let Ok(to) = std::env::var("WAY_BACK") else { return };
    for (n, every) in [zz_every(1, None), zz_every(5, None), zz_every(14, None), zz_every(5, Some(("07:00", "18:00"))),
        zz_every(60, Some(("06:30", "08:30"))), zz_every(60, Some(("22:30", "08:30")))].into_iter().enumerate() {
        for last in [false, true] {
            let disk = Memory::default();
            let mut engine = Engine::open(disk.clone(), "Etc/UTC", &now(0), STORE).unwrap();
            engine.allow_every(true);
            let mut all = vec![When::After { seconds: 600 }, When::Daily { time: "08:20".into(), zone: None }, When::Weekdays { time: "08:20".into(), zone: None }];
            all.insert(if last { 3 } else { 0 }, every.clone());
            for when in all {
                let request = set(&engine, when);
                engine.answer(request, &now(0)).unwrap();
            }
            let bytes = disk.load().unwrap().unwrap();
            assert!(String::from_utf8(bytes.clone()).unwrap().contains("\"kind\":\"every\""));
            fs::write(format!("{to}/{n}-{last}.json"), &bytes).unwrap();
        }
    }
}

#[test]
fn zz_reads_back() {
    let Ok(to) = std::env::var("CAME_BACK") else { return };
    let mut n = 0;
    for file in fs::read_dir(to).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "back") {
            let disk = Memory::default();
            *disk.0.borrow_mut() = Some(fs::read(&path).unwrap());
            let engine = Engine::open(disk, "Etc/UTC", &now(1_200_000), FRESH).unwrap();
            assert_eq!((engine.store_id(), engine.counts(&now(1_200_000)).0), (STORE, 4), "{path:?}");
            n += 1;
        }
    }
    assert_eq!(n, 12);
}
