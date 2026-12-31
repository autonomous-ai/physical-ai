//! Something like its name has opened the ears of a sleeping lamp (`like_its_name`, contract 0.543).
use super::called_beside::{CALLER, RADIO, WithRadio, count};
use super::*;

impl Room {
    /// Put to sleep, and then something like its name, as sure as `score`, opens its ears. Gives when that was told.
    fn pricks_up(&mut self, score: f32) -> u64 {
        self.senses.lock().unwrap().asleep = true;
        self.senses(false);
        thread::sleep(Duration::from_millis(100));
        let bus = Bus::new(&self.root).unwrap();
        let declared = NameHeard::declaration();
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &declared, "name")
            .unwrap();
        let now_us = self.clock.unwrap();
        // Told as it is over, 0.6 s behind its first sign.
        let name = NameHeard {
            hearing: now_us - 600_000,
            score,
            ago_ms: 200,
            rising: false,
            greeted: None,
        };
        names.publish_json(now_us, &name).unwrap();
        self.senses.lock().unwrap().by_its_name = true;
        self.senses(true);
        now_us
    }

    /// `pai-name` gives what it heard until `until_us`: each stretch, who spoke, none is quiet, and for how many ms.
    fn slept_through(&self, until_us: u64, said: &[(Option<u8>, usize)]) -> std::io::Result<()> {
        let bus = Bus::new(&self.root)?;
        let (service, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        let mut gives = Client::new_private(&bus, service, of, "name")?;
        let asks = HearingItsName {
            hearing: until_us - 600_000,
            until_us,
        };
        let sound: Vec<u8> = (said.iter())
            .flat_map(|(voice, ms)| vec![voice.unwrap_or(0); ms * 32])
            .collect();
        let within = Duration::from_secs(5);
        gives.call_attached(
            &until_us.to_string(),
            &serde_json::json!(asks),
            Some(&sound),
            0,
            within,
        )?;
        Ok(())
    }

    /// The mind says for good that `line` was said to somebody else.
    fn for_somebody_else(&mut self, line: &str) {
        let verdict = serde_json::json!({"line": line, "called": {"open": false},
            "waited_ms": 1, "at_us": 1, "settled": true});
        self.verdicts
            .publish_json(monotonic_us(), &verdict)
            .unwrap();
    }

    /// What the ear says of how far it has listened, the newest.
    fn listened(&self, says: &mut Subscriber) -> HearingHeard {
        thread::sleep(Duration::from_millis(250));
        let mut newest = None;
        while let Some(message) = says.recv(Duration::ZERO).unwrap() {
            newest = Some(message.parse().unwrap());
        }
        // On a busy machine the next one may still be on its way.
        newest.unwrap_or_else(|| {
            let next = says.recv(Duration::from_secs(5)).unwrap();
            next.expect("it is there").parse().unwrap()
        })
    }
}

fn asleep(name: &str) -> (Room, Subscriber) {
    let mut room = Room::new(name);
    room.clock = Some(monotonic_us());
    let bus = Bus::new(&room.root).unwrap();
    let says = bus.subscribe_typed(HearingHeard::TOPIC, "test", HearingHeard::TYPE);
    (room, says.unwrap())
}

/// "Hey Lamp, what time is it?" to a sleeping lamp is one line, from the "Hey" on, though its ears opened in the middle. Until it is known
/// that it was for the lamp the room's own reader alone has it; then it is read again as any line that was called.
#[test]
fn what_was_said_before_its_ears_opened_begins_the_line_and_stays_here() {
    let (mut room, mut says) = asleep("name-line");
    let until_us = room.pricks_up(0.95);
    // They speak on while the piece is on its way, and the ear says nothing of that sound.
    room.hears(300, true);
    let listened = room.listened(&mut says);
    assert!(
        listened.line.is_none() && listened.until_us < until_us - 600_000,
        "{listened:?}"
    );
    room.slept_through(
        until_us,
        &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
    )
    .unwrap();
    room.hears(700, true);
    let begun = room.line().unwrap();
    assert!(
        begun.start_us.abs_diff(until_us - 1_100_000) <= 400_000,
        "{} of {until_us}",
        begun.start_us
    );
    let line = room.over_in_quiet();
    assert_eq!(line.line, begun.line);
    assert!(line.words.is_some_and(|words| words.contains("words")));
}

/// Nor in a language that only the better reader can: asleep it is given nothing, and the room's own finds the name. Once the line was for
/// the lamp, it is read by who can.
#[test]
fn a_sleeping_lamp_in_another_language_hears_its_name_and_gives_the_better_reader_nothing() {
    for awake_first in [false, true] {
        let (mut room, _says) = asleep(if awake_first {
            "name-vi-awake"
        } else {
            "name-vi"
        });
        let bus = Bus::new(&room.root).unwrap();
        let mut setup = bus
            .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
            .unwrap();
        let set = SetupLanguage::of_text(Some("vi"));
        setup.publish_json(monotonic_us(), &set).unwrap();
        if awake_first {
            // As a home goes: the better reader has heard a line, its connections stand ready, and then the lamp falls asleep.
            room.senses.lock().unwrap().open = Some(true);
            gate(&room.senses);
            thread::sleep(Duration::from_millis(300));
            room.hears(1_000, true);
            assert_eq!(
                room.over_in_quiet().sound.unwrap().heard_by,
                Some(HeardBy::Nova)
            );
            room.senses(false);
            thread::sleep(Duration::from_millis(300));
        }
        let until_us = room.pricks_up(0.6);
        while room.better.try_recv().is_ok() {}
        room.slept_through(
            until_us,
            &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
        )
        .unwrap();
        room.hears(700, true);
        let line = room.over_in_quiet();
        // Asleep no word is told of a line without the name.
        assert!(line.words.is_some(), "its name wasn't found: {line:?}");
        assert_eq!(line.sound.unwrap().heard_by, Some(HeardBy::Parakeet));
        thread::sleep(Duration::from_millis(400));
        assert!(room.better.try_recv().is_err(), "heard outside");
        assert!(room.asked.try_recv().is_err(), "read outside");
        room.called(&line.line);
        let again = room.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), room.asked.recv()).await
        });
        assert_eq!(again.unwrap().unwrap().1, "vi");
    }
}

/// The same line, and nobody has said yet whom it was for: no sound of it was sent to be read whole, also where the room's own reader
/// breaks off. Once it was for the lamp, it is.
#[test]
fn nothing_of_a_sleeping_lamp_is_read_outside_before_it_was_spoken_to() {
    let (mut room, _says) = asleep("name-stays");
    let until_us = room.pricks_up(0.6);
    room.slept_through(until_us, &[(None, 900), (Some(1), 1_100)])
        .unwrap();
    room.hears(500, true);
    // Its name is told once more in the middle of the line: awake, the better reading begins by that at the next pause.
    let bus = Bus::new(&room.root).unwrap();
    let declared = NameHeard::declaration();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &declared, "name")
        .unwrap();
    let name = serde_json::json!({"score": 0.95, "ago_ms": 0});
    names.publish_json(room.clock.unwrap(), &name).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(500, true);
    let line = room.over_in_quiet();
    thread::sleep(Duration::from_millis(400));
    assert!(
        room.asked.try_recv().is_err(),
        "read outside before anybody knew"
    );
    room.called(&line.line);
    let by = Instant::now() + Duration::from_secs(3);
    while room.asked.try_recv().is_err() {
        assert!(
            Instant::now() < by,
            "it was for the lamp, and isn't read again"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

/// A call that wakes the lamp has its better words too. The mind says "called" by the name's sound while they still speak, and for good only
/// once the line is over. The lamp asked for the better words at the first, while it still kept the line to itself, and its own "no" was the
/// last word on it: "coming", and in the same moment "not read".
#[test]
fn what_woke_a_sleeping_lamp_is_read_again_by_the_better_reader() {
    let mut room = Room::new("woke-better");
    room.clock = Some(monotonic_us());
    let until_us = room.pricks_up(0.95);
    room.slept_through(
        until_us,
        &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
    )
    .unwrap();
    room.hears(900, true);
    let line = room.line().unwrap().line;
    let called = serde_json::json!({"line": line, "called": {"open": true, "why": "name"}, "waited_ms": 1,
        "at_us": monotonic_us(), "settled": false});
    room.verdicts.publish_json(monotonic_us(), &called).unwrap();
    thread::sleep(Duration::from_millis(100));
    let first = room.over_in_quiet();
    assert_eq!(first.again, None, "nobody knows yet whom it was for");
    assert!(room.asked.try_recv().is_err(), "it stays here until then");
    room.called(&first.line);
    assert_eq!(room.over().again, Some(ReadAgain::Coming));
    let better = room.over();
    assert_eq!(
        (better.line == first.line, better.again),
        (true, Some(ReadAgain::Better))
    );
    assert!(better.words.unwrap().starts_with("better words"));
}

/// The quick reader never says what was said behind a sure name, and nobody else has the line, as the lamp sleeps. It is told that nobody
/// knows, by that reader. Once it was for the lamp the better one has it, and its words are the line's.
#[test]
fn what_woke_a_sleeping_lamp_unread_is_read_by_the_better_reader() {
    let mut room = Room::new("woke-unread");
    room.clock = Some(monotonic_us());
    let until_us = room.pricks_up(0.95);
    room.slept_through(until_us, &[(None, 900), (Some(1), 1_100)])
        .unwrap();
    room.voice = NEVER_READ;
    room.hears(900, true);
    let first = room.over_in_quiet();
    let by = |line: &HearingLine| line.sound.unwrap().heard_by;
    assert!(first.words_unknown && first.again.is_none(), "{first:?}");
    assert_eq!(by(&first), Some(HeardBy::Parakeet));
    assert!(room.asked.try_recv().is_err(), "it stays here until then");
    room.called(&first.line);
    let coming = room.over();
    assert_eq!(coming.again, Some(ReadAgain::Coming));
    let better = room.over();
    assert_eq!(better.again, Some(ReadAgain::Better), "{better:?}");
    assert_eq!(by(&better), Some(HeardBy::Nova));
    assert!(!better.words_unknown && better.words.unwrap().starts_with("better words"));
}

/// Something like "stop" is heard over the lamp's last words as it falls asleep: nobody reads that piece, neither quickly nor well, and
/// that it's unknown is all that is told.
#[test]
fn a_stop_word_of_a_sleeping_lamp_has_no_words() {
    let mut room = Room::with_readers("name-stop", FOR_THE_LAMP, true);
    room.clock = Some(monotonic_us());
    let bus = Bus::new(&room.root).unwrap();
    let says =
        |topic: &str, of: &pai_bus::Declaration| bus.publisher_declared(topic, of, "test").unwrap();
    let mut over = says(Audio::OVER_VOICE_TOPIC, &Audio::declaration());
    let mut stops = says(StopHeard::TOPIC, &StopHeard::declaration());
    let mut read = (bus.subscribe_typed(HearingWord::TOPIC, "test", HearingWord::TYPE)).unwrap();
    room.pricks_up(0.6);
    for sequence in 0..150 {
        room.hears_of(20, true, Some(true));
        let head = Audio {
            sample_rate: 16_000,
            channels: 1,
            sample_format: Audio::S16LE.to_owned(),
            sequence,
        };
        let block = head.block(&[1; 640]).unwrap();
        over.publish_bytes(room.clock.unwrap(), Audio::ENCODING, &block)
            .unwrap();
    }
    thread::sleep(Duration::from_millis(50));
    let word_us = room.clock.unwrap() - 100_000;
    let heard = serde_json::json!({"score": 0.8, "ago_ms": 100, "word_us": word_us,
        "over": {"words": true, "move": false}});
    stops.publish_json(monotonic_us(), &heard).unwrap();
    let word = (read.recv(Duration::from_secs(3)).unwrap()).expect("that it's unknown");
    let word: HearingWord = word.parse().unwrap();
    assert_eq!((word.word_us, word.first), (word_us, false));
    assert_eq!((word.words, word.words_unknown), (None, true));
    assert!(read.recv(Duration::from_millis(500)).unwrap().is_none());
    assert!(room.asked.try_recv().is_err(), "read outside");
}

/// Something sounded like its name and nobody spoke: no line, and the ear is soon past it, so that the gate shuts it again.
#[test]
fn a_noise_like_its_name_is_no_line() {
    let (mut room, mut says) = asleep("name-noise");
    let until_us = room.pricks_up(0.7);
    room.slept_through(until_us, &[(None, 2_000)]).unwrap();
    room.hears(1_000, false);
    let by = Instant::now() + Duration::from_secs(5);
    loop {
        let listened = room.listened(&mut says);
        assert!(listened.line.is_none(), "{listened:?}");
        if listened.until_us > until_us {
            break;
        }
        assert!(Instant::now() < by, "{listened:?}");
    }
    assert!(room.lines.recv(Duration::ZERO).unwrap().is_none());
}

/// What was said before never comes. The ear waits no longer for it than it may be silent itself, and hears what there is.
#[test]
fn an_ear_that_is_given_nothing_hears_what_there_is() {
    let (mut room, mut says) = asleep("name-alone");
    let until_us = room.pricks_up(0.95);
    room.hears(800, true);
    assert!(room.listened(&mut says).until_us < until_us);
    thread::sleep(HearingHeard::LASTS);
    let line = room.over_in_quiet();
    assert!(line.start_us > until_us - 400_000);
    // Its "Hey Lamp" never came, so whether the name was in it nobody knows: that is told, and no word.
    assert!(line.words_unknown && line.words.is_none(), "{line:?}");
    let journal = room.journal(&line.line);
    let [one] = &journal[..] else {
        panic!("{journal:?}");
    };
    assert!(one.ends_with("; piece never came"), "{one}");
    // The line was read: what isn't known is whether the name was in it, and nothing is wrong with the reader.
    assert!(
        one.starts_with("read live, its name not known, kept by the sleeping lamp"),
        "{one}"
    );
    // Awake by a hand, nobody is to give it anything.
    room.senses.lock().unwrap().by_its_name = false;
    room.senses(true);
    thread::sleep(Duration::from_millis(100));
    let refused = room
        .slept_through(until_us, &[(Some(1), 1_000)])
        .unwrap_err();
    assert!(refused.to_string().contains("shut"), "{refused}");
}

/// Something near a sleeping lamp sounded surely like its name. Where the name isn't written, neither in the line nor in the piece up to it,
/// no word is told to anybody: not at a pause, not at the end. That it had words is said, as the gate wakes for "Lamp?" that no reader could
/// write. Where the name is written in either, the line is told whole.
#[test]
fn asleep_no_word_is_told_unless_its_name_was_in_it() {
    // The first is what was said up to the name, by itself.
    for (name, first, voice, told) in [
        (
            "name-none",
            called_beside::RADIO,
            called_beside::RADIO,
            false,
        ),
        ("name-first", ITS_NAME, called_beside::RADIO, true),
        ("name-read", ITS_NAME, ITS_NAME, true),
    ] {
        let (mut room, _says) = asleep(name);
        room.voice = voice;
        let until_us = room.pricks_up(0.95);
        room.slept_through(
            until_us,
            &[(None, 900), (Some(first), 1_050), (Some(voice), 50)],
        )
        .unwrap();
        room.hears(900, true);
        room.hears(300, false);
        thread::sleep(Duration::from_millis(100));
        room.hears(900, true);
        room.hears(1_000, false);
        let mut words = 0;
        loop {
            let line = room.line().expect("it is over");
            words += usize::from(line.words.is_some());
            assert!(told || !line.words_unknown || !line.r#final, "{line:?}");
            if line.r#final {
                assert_eq!(line.words.is_some(), told, "{name}: {line:?}");
                // A call in the piece goes with the line: nearly heard, that is what makes it one.
                assert_eq!(line.sound.unwrap().named, first == ITS_NAME, "{name}");
                break;
            }
        }
        assert_eq!(words > 0, told, "{name}");
        let journal = room.journal("run-line-1");
        let [one] = &journal[..] else {
            panic!("{name}: {journal:?}");
        };
        // Of what a sleeping lamp keeps to itself, not even how many words.
        assert_eq!(
            !told,
            one.contains("kept by the sleeping lamp"),
            "{name}: {one}"
        );
        if !told {
            // The name's sound opened the ears for this line: lengths, counts and the greeting, of it and of the piece.
            let (_, at_its_name) = one.split_once("; at its name: line ").expect(one);
            assert!(at_its_name.contains(" the name, "), "{one}");
            assert!(at_its_name.contains("; piece "), "{one}");
            assert!(at_its_name.contains(", read in time"), "{one}");
        }
        let mut last = None;
        while let Some(message) = room.turns.recv(Duration::from_millis(200)).unwrap() {
            let turn: HearingTurn = message.parse().unwrap();
            let over = turn.state == TurnState::Ended;
            assert!(told || over || turn.words != Some(true), "{name}: {turn:?}");
            last = Some(turn);
        }
        let last = last.expect("a turn");
        assert_eq!(
            (last.state, last.words),
            (TurnState::Ended, Some(true)),
            "{name}"
        );
    }
}

/// Its name was in one line, written or surely heard, and that line was for somebody else. The next one hasn't got it, and is told to
/// nobody, neither while the first is judged nor after.
#[test]
fn each_line_of_a_sleeping_lamp_needs_the_name_itself() {
    for (name, voice, score) in [
        ("next-read", ITS_NAME, 0.7),
        ("next-sure", called_beside::CALLER, 0.95),
    ] {
        let (mut room, _says) = asleep(name);
        room.voice = voice;
        let until_us = room.pricks_up(score);
        room.slept_through(
            until_us,
            &[(None, 900), (Some(ITS_NAME), 1_050), (Some(voice), 50)],
        )
        .unwrap();
        room.hears(900, true);
        room.hears(1_000, false);
        let over = |room: &mut Room| loop {
            let line = room.line().expect("it is over");
            if line.r#final {
                break line;
            }
        };
        let first = over(&mut room);
        assert!(first.words.is_some(), "{name}");
        room.voice = called_beside::RADIO;
        room.hears(1_500, true);
        room.hears(1_000, false);
        // Nothing of it while it isn't known whom the first was for, and then no word.
        thread::sleep(Duration::from_millis(600));
        while let Some(message) = room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            assert!(!line.r#final && line.words.is_none(), "{name}: {line:?}");
        }
        room.for_somebody_else(&first.line);
        let second = loop {
            let line = room.line().expect("it is over");
            assert_eq!(line.words, None, "{name}");
            if line.r#final {
                break line;
            }
        };
        // Other talk: the name's sound did not open the ears for it, and the journal has no number of it.
        assert_eq!(
            room.journal(&second.line),
            ["read live, kept by the sleeping lamp"],
            "{name}"
        );
    }
}

/// Surely called, and something a little like its name right behind it: "Hey Lamp, how bright is the lamp?" It was surely called all the
/// same.
#[test]
fn a_weaker_sound_behind_a_sure_name_takes_nothing_back() {
    let (mut room, _says) = asleep("name-twice");
    room.voice = called_beside::RADIO;
    let until_us = room.pricks_up(0.95);
    let bus = Bus::new(&room.root).unwrap();
    let declared = NameHeard::declaration();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &declared, "name")
        .unwrap();
    let weaker = NameHeard {
        hearing: until_us + 100_000,
        score: 0.55,
        ago_ms: 0,
        rising: false,
        greeted: None,
    };
    names.publish_json(until_us + 100_000, &weaker).unwrap();
    thread::sleep(Duration::from_millis(100));
    room.slept_through(
        until_us,
        &[
            (None, 900),
            (Some(ITS_NAME), 1_050),
            (Some(called_beside::RADIO), 50),
        ],
    )
    .unwrap();
    room.hears(900, true);
    let line = room.over_in_quiet();
    assert!(line.words.is_some(), "{line:?}");
}

/// Somebody calls once more while the first line is still being judged: that one has the name as well, and waits for nobody.
#[test]
fn a_second_name_is_the_second_lines() {
    let (mut room, _says) = asleep("name-again");
    room.voice = called_beside::RADIO;
    let until_us = room.pricks_up(0.97);
    room.slept_through(
        until_us,
        &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
    )
    .unwrap();
    room.hears(900, true);
    room.hears(1_000, false);
    let over = |room: &mut Room| loop {
        let line = room.line().expect("it is over");
        if line.r#final {
            break line;
        }
    };
    assert!(over(&mut room).words.is_some());
    room.voice = ITS_NAME;
    room.hears(500, true);
    let bus = Bus::new(&room.root).unwrap();
    let declared = NameHeard::declaration();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &declared, "name")
        .unwrap();
    let now_us = room.clock.unwrap();
    let again = NameHeard {
        hearing: now_us - 200_000,
        score: 0.92,
        ago_ms: 0,
        rising: false,
        greeted: None,
    };
    names.publish_json(now_us, &again).unwrap();
    thread::sleep(Duration::from_millis(50));
    room.hears(1_000, true);
    room.hears(1_000, false);
    assert!(over(&mut room).words.is_some());
}

/// Its name opened the ears once. However that ended, that is over with it: awake, by its name or by a hand, every line is told with its
/// words again, and asleep once more its name opens them as the first time, with what was said before.
#[test]
fn ears_its_name_opened_once_hear_everybody_when_it_is_awake() {
    for by_name in [true, false] {
        let (mut room, _says) = asleep(if by_name { "after-name" } else { "after-hand" });
        let until_us = room.pricks_up(0.95);
        room.slept_through(
            until_us,
            &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
        )
        .unwrap();
        room.hears(300, true);
        room.hears(1_000, false);
        let first = room.over();
        assert!(first.words.is_some(), "{first:?}");
        room.senses.lock().unwrap().by_its_name = false;
        if by_name {
            room.called(&first.line);
        } else {
            // It was for somebody else, and the lamp slept on until a hand woke it.
            room.senses.lock().unwrap().open = Some(false);
            gate(&room.senses);
            thread::sleep(Duration::from_millis(100));
            room.senses.lock().unwrap().open = Some(true);
        }
        gate(&room.senses);
        thread::sleep(Duration::from_millis(100));
        // No name in it.
        room.hears(1_200, true);
        room.hears(1_000, false);
        let next = loop {
            let line = room.over();
            if line.line != first.line {
                break line;
            }
        };
        assert!(next.words.is_some(), "by its name {by_name}: {next:?}");
        let until_us = room.pricks_up(0.95);
        (room.slept_through(
            until_us,
            &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
        ))
        .expect("what was said before its ears opened is taken again");
    }
}

/// "Hey Lamp." and a breath later "What time is it?", and the mind has to think about the first. Once that one was for the lamp the second
/// is told whole, as a lamp that is awake has it; if it wasn't, no word of it.
#[test]
fn what_follows_the_name_after_a_breath_waits_for_whom_the_name_was_for() {
    for (name, for_the_lamp) in [("breath-lamp", true), ("breath-others", false)] {
        let (mut room, _says) = asleep(name);
        room.voice = called_beside::RADIO;
        let until_us = room.pricks_up(0.95);
        room.slept_through(
            until_us,
            &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
        )
        .unwrap();
        room.hears(300, true);
        room.hears(1_000, false);
        let first = room.over();
        assert!(first.words.is_some(), "{name}: {first:?}");
        room.hears(1_200, true);
        room.hears(1_000, false);
        // It is over and read, and nobody has said yet whom the first was for.
        thread::sleep(Duration::from_millis(600));
        while let Some(message) = room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            assert!(!line.r#final && line.words.is_none(), "{name}: {line:?}");
        }
        if for_the_lamp {
            room.called(&first.line);
        } else {
            room.for_somebody_else(&first.line);
        }
        // Called, the first is read once more by the better reader, and told anew.
        let second = loop {
            let line = room.over();
            if line.line != first.line {
                break line;
            }
        };
        assert_eq!(second.words.is_some(), for_the_lamp, "{name}: {second:?}");
    }
}

/// Surely called, and no reader makes a word of it: "Lamp?" That it had none is said, unlike of talk without the name.
#[test]
fn asleep_a_name_that_nobody_can_write_is_told_as_no_word_at_all() {
    let (mut room, _says) = asleep("name-bare");
    room.voice = A_CHAIR;
    let until_us = room.pricks_up(0.95);
    room.slept_through(until_us, &[(None, 900), (Some(A_CHAIR), 1_100)])
        .unwrap();
    room.hears(3_000, true);
    let line = room.over_in_quiet();
    assert!(line.words.is_none() && !line.words_unknown, "{line:?}");
    room.turn_is(TurnState::Ended, Some(false));
}

/// Awake, something sounds like the lamp's name, a little or surely, and in the whole line nobody writes it. The piece up to it, read by itself, has a
/// call, and the line says so. It says nothing where the piece has other words, however sure the sound was.
#[test]
fn awake_a_name_that_only_the_piece_has_goes_with_the_line() {
    for (name, first, score, named) in [
        ("piece-name", ITS_NAME, 0.6, true),
        ("piece-none", called_beside::CALLER, 0.6, false),
        ("piece-sure", ITS_NAME, 0.95, true),
        ("piece-sure-none", called_beside::CALLER, 0.95, false),
    ] {
        let (mut room, _says) = asleep(name);
        room.senses(true);
        let begins_us = room.clock.unwrap();
        room.voice = first;
        room.hears(900, true);
        room.voice = called_beside::RADIO;
        room.hears(600, true);
        let bus = Bus::new(&room.root).unwrap();
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let now_us = room.clock.unwrap();
        let heard = NameHeard {
            hearing: begins_us + 500_000,
            score,
            ago_ms: u32::try_from((now_us - begins_us - 700_000) / 1_000).unwrap(),
            rising: false,
            greeted: None,
        };
        // The ear has heard so far, as it has by then in a room.
        thread::sleep(Duration::from_millis(300));
        names.publish_json(now_us, &heard).unwrap();
        thread::sleep(Duration::from_millis(300));
        room.hears(600, true);
        let line = room.over_in_quiet();
        assert_eq!(line.check(), Ok(()));
        let words = line.words.expect("they spoke");
        assert!(!pai_msgs::address::has_name(&words), "{name}: {words}");
        assert_eq!(line.sound.unwrap().named, named, "{name}");
    }
}

/// A surely heard name opens a talk, whose lines the better reader hears. The piece with the name is read by the room's own all the same.
#[test]
fn in_a_talk_the_names_piece_is_read_by_the_rooms_own_reader() {
    let (mut room, _says) = asleep("piece-talk");
    let bus = Bus::new(&room.root).unwrap();
    let mut world = bus
        .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
        .unwrap();
    let mut names = bus
        .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
        .unwrap();
    room.senses(true);
    let state = serde_json::json!({
        "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0, "someone_talking": false,
        "talking_to": "unknown", "voices_recent": 0, "conversation_open": true,
        "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
        "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1, "people": [],
    });
    world.publish_json(monotonic_us(), &state).unwrap();
    thread::sleep(Duration::from_millis(300));
    let begins_us = room.clock.unwrap();
    room.voice = ITS_NAME;
    room.hears(900, true);
    room.voice = called_beside::RADIO;
    room.hears(600, true);
    thread::sleep(Duration::from_millis(300));
    // What the room's reader opened so far is not the piece's.
    while room.opened.try_recv().is_ok() {}
    let now_us = room.clock.unwrap();
    let heard = NameHeard {
        hearing: begins_us + 500_000,
        score: 0.95,
        ago_ms: u32::try_from((now_us - begins_us - 700_000) / 1_000).unwrap(),
        rising: false,
        greeted: None,
    };
    names.publish_json(now_us, &heard).unwrap();
    thread::sleep(Duration::from_millis(300));
    assert!(
        room.opened.try_recv().is_ok(),
        "the room's reader was not asked"
    );
    room.hears(600, true);
    let line = room.over_in_quiet();
    let sound = line.sound.unwrap();
    assert_eq!(sound.heard_by, Some(HeardBy::Nova), "a talk's line");
    // On trial the room's reader is asked beside the talk's, for the journal; `named` is by the talk's, as today.
}

/// The name's first sign comes when most of "Hey Lamp" is said, so its greeting began well before it: that is the caller's own voice. On
/// trial the piece is read all the same, for the journal: nobody is called by it. After as long as two seconds of speech it is not read.
#[test]
fn awake_a_callers_own_greeting_is_nobody_who_spoke_before() {
    for (name, sign_ms, asked) in [("trial-own", 1_200, true), ("trial-late", 2_500, false)] {
        let (mut room, _says) = asleep(name);
        room.senses(true);
        let begins_us = room.clock.unwrap();
        room.voice = ITS_NAME;
        // The piece ends a little behind the sign, and the test's reader writes the name only where all of it is this voice.
        room.hears(sign_ms + 600, true);
        room.voice = called_beside::RADIO;
        room.hears(600, true);
        let bus = Bus::new(&room.root).unwrap();
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let now_us = room.clock.unwrap();
        let heard = NameHeard {
            hearing: begins_us + sign_ms * 1_000,
            score: 0.6,
            ago_ms: u32::try_from((now_us - begins_us) / 1_000 - (sign_ms + 200)).unwrap(),
            rising: false,
            greeted: None,
        };
        thread::sleep(Duration::from_millis(300));
        while room.opened.try_recv().is_ok() {}
        names.publish_json(now_us, &heard).unwrap();
        thread::sleep(Duration::from_millis(300));
        assert_eq!(room.opened.try_recv().is_ok(), asked, "{name}");
        room.hears(600, true);
        let line = room.over_in_quiet();
        assert!(!line.sound.unwrap().named, "{name}");
    }
}

/// The first sign comes when most of "Hey Lamp" is said. Told that it was a greeting with the name, the ear takes its beginning for the caller's
/// own, and the piece is read; not after two seconds of speech. Not told so, it is as before: somebody spoke.
#[test]
fn awake_the_beginning_of_a_greeting_is_nobody_who_spoke_before() {
    for (name, sign_ms, greeted, named) in [
        ("greeting-own", 1_200, Some(true), true),
        ("greeting-late", 2_500, Some(true), false),
        ("greeting-untold", 1_200, None, false),
    ] {
        let (mut room, _says) = asleep(name);
        room.senses(true);
        let begins_us = room.clock.unwrap();
        room.voice = ITS_NAME;
        // The piece ends a little behind the sign, and the test's reader writes the name only where all of it is this voice.
        room.hears(sign_ms + 600, true);
        room.voice = called_beside::RADIO;
        room.hears(600, true);
        let bus = Bus::new(&room.root).unwrap();
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        let now_us = room.clock.unwrap();
        let heard = NameHeard {
            hearing: begins_us + sign_ms * 1_000,
            score: 0.6,
            ago_ms: u32::try_from((now_us - begins_us) / 1_000 - (sign_ms + 200)).unwrap(),
            rising: false,
            greeted,
        };
        thread::sleep(Duration::from_millis(300));
        names.publish_json(now_us, &heard).unwrap();
        thread::sleep(Duration::from_millis(300));
        room.hears(600, true);
        let line = room.over_in_quiet();
        assert_eq!(line.sound.unwrap().named, named, "{name}");
    }
}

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
            greeted: None,
        };
        thread::sleep(Duration::from_millis(300));
        names.publish_json(now_us, &heard).unwrap();
        thread::sleep(Duration::from_millis(300));
        room.hears(600, true);
        let line = room.over_in_quiet();
        let named = line.sound.unwrap().named;
        told.push((name, named, line.words_before_name));
    }
    assert!(
        told.iter().all(|(_, named, before)| !named || *before),
        "{told:?}"
    );
}

/// A television talks before the call, beside it and on behind it. Once the lamp's name was read in the open line the lamp is awake, and
/// whoever called has finished as beside any radio: their line is over with their words alone, and the television goes on by itself. Without
/// that word the line stays open for as long as the television talks (up to 17 s on the test lamp, 30 Dec).
#[test]
fn who_called_a_sleeping_lamp_beside_a_television_has_finished_though_it_talks_on() {
    for read in [true, false] {
        let mut with = WithRadio::new(&format!("name-tv-{read}"));
        let until_us = with.room.pricks_up(0.95);
        with.room
            .slept_through(until_us, &[(Some(RADIO), 1_000), (Some(CALLER), 1_000)])
            .unwrap();
        with.speaks(CALLER, 2_000);
        with.speaks(RADIO, 500);
        let line = with.turn().line;
        let called = serde_json::json!({"line": line, "called": {"open": true, "why": "name"}, "waited_ms": 1,
            "at_us": monotonic_us(), "settled": false, "name_read": read});
        (with.room.verdicts.publish_json(monotonic_us(), &called)).unwrap();
        thread::sleep(Duration::from_millis(100));
        if !read {
            with.speaks(RADIO, 6_000);
            let told = with.room.lines.recv(Duration::from_millis(300)).unwrap();
            assert!(told.is_none_or(|told| {
                let told: HearingLine = told.parse().unwrap();
                !told.r#final && !told.since_name
            }));
            continue;
        }
        // The gate wakes it by the same word.
        with.room.senses.lock().unwrap().by_its_name = false;
        with.room.senses(true);
        let asked = loop {
            let asked = with.asked();
            if with.reads(&asked) == Finished::Yes {
                break asked;
            }
        };
        assert!(count(&asked).contains("call"), "{}", count(&asked));
        let theirs = with.told(|one| one.r#final && one.line != asked.line);
        assert!(count(&theirs).starts_with("call "), "{}", count(&theirs));
        assert!(!count(&theirs).contains("news"), "{}", count(&theirs));
    }
}

/// "Hey Lamp. Hey Lamp, what time is it?", with a television that talks on: the second call comes right behind the one that woke it, in the same
/// line. Neither is lost: their line goes from the first to the last of their words, and the television before and behind them isn't in it.
#[test]
fn who_calls_a_sleeping_lamp_twice_beside_a_television_is_heard() {
    let mut with = WithRadio::new("name-tv-twice");
    let until_us = with.room.pricks_up(0.95);
    with.room
        .slept_through(until_us, &[(Some(RADIO), 1_000), (Some(CALLER), 1_000)])
        .unwrap();
    with.speaks(CALLER, 500);
    let line = with.turn().line;
    let called = serde_json::json!({"line": line, "called": {"open": true, "why": "name"}, "waited_ms": 1,
        "at_us": monotonic_us(), "settled": false, "name_read": true});
    (with.room.verdicts.publish_json(monotonic_us(), &called)).unwrap();
    thread::sleep(Duration::from_millis(100));
    with.room.senses.lock().unwrap().by_its_name = false;
    with.room.senses(true);
    // The television between the two, and then the second one.
    with.speaks(RADIO, 1_000);
    with.speaks(CALLER, 1_000);
    let again_us = with.room.clock.unwrap() - 500_000;
    with.name(again_us, true);
    with.speaks(CALLER, 2_000);
    let theirs = (0..12).find_map(|_| {
        let told = with.told(|one| one.since_name || one.r#final);
        let said = count(&told);
        if told.since_name && said.contains("call") {
            with.reads(&told);
        }
        (told.r#final && said.contains("call")).then_some(said)
    });
    let theirs = theirs.expect("their line is over");
    assert_eq!(
        theirs, "call 3 news 2 call 6",
        "both calls, and nothing of the television before and behind them"
    );
}

/// Also in a quiet room: once its name was read in the open line, the better reader has the call while they still speak, and its words are there at
/// their pause. By the sound alone they are asked for only when the line is over and was for the lamp.
#[test]
fn a_sleeping_lamp_whose_name_was_read_has_the_better_words_at_the_pause() {
    for read in [true, false] {
        let mut room = Room::new(if read { "name-soon" } else { "name-late" });
        room.clock = Some(monotonic_us());
        let until_us = room.pricks_up(0.95);
        room.slept_through(
            until_us,
            &[(None, 900), (Some(ITS_NAME), 1_050), (Some(1), 50)],
        )
        .unwrap();
        room.hears(900, true);
        let line = room.line().unwrap().line;
        let called = serde_json::json!({"line": line, "called": {"open": true, "why": "name"}, "waited_ms": 1,
            "at_us": monotonic_us(), "settled": false, "name_read": read});
        room.verdicts.publish_json(monotonic_us(), &called).unwrap();
        thread::sleep(Duration::from_millis(50));
        if read {
            // The gate wakes it by the same word.
            room.senses.lock().unwrap().by_its_name = false;
            room.senses(true);
        }
        room.hears(1_000, true);
        let by = Instant::now() + Duration::from_secs(10);
        let mut at_the_pause = false;
        // Said slowly enough for a reading to come before the line is over.
        'line: loop {
            assert!(Instant::now() < by, "a line that is over");
            room.hears(20, false);
            while let Some(message) = room.lines.recv(Duration::from_millis(20)).unwrap() {
                let told: HearingLine = message.parse().unwrap();
                if told.r#final {
                    break 'line;
                }
                at_the_pause |= told.again == Some(ReadAgain::Better);
            }
        }
        assert_eq!(at_the_pause, read);
    }
}
