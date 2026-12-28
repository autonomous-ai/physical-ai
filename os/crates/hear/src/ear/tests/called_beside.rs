//! Somebody calls the lamp while a radio talks, which never pauses. The lamp's name comes from the test, and so do the
//! mind's answers.
use super::*;
use pai_msgs::NameHeard;

pub const RADIO: u8 = 3;
pub const CALLER: u8 = 4;
pub const HURT: u8 = 9;

struct WithRadio {
    room: Room,
    bus: Bus,
    names: Publisher,
    judge: Option<Subscriber>,
}

/// Tells the voices of this test apart, by the sound in the middle of what it is asked about.
fn knows_the_voices(bus: &Bus) {
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-hear.service".into()),
    };
    let allowed = &[Writer::new("pai-hear.service", "root")];
    let (service, of) = (WhoseVoice::SERVICE, WhoseVoice::TYPE);
    let knows = Server::bind_private_for_test(bus, service, of, "test", allowed, caller);
    let mut knows = knows.unwrap();
    thread::spawn(move || {
        while let Ok(request) = knows.recv(Duration::from_millis(20)) {
            let Some(mut request) = request else { continue };
            let sound = request.attachment(1 << 20).unwrap().unwrap();
            let voice = serde_json::json!({"voice": sound[sound.len() / 2]});
            if knows.reply(request, Ok(voice)).is_err() {
                return;
            }
        }
    });
}

/// How many of each word, in their order: "news 8 call 6".
fn count(line: &HearingLine) -> String {
    let mut told: Vec<(&str, usize)> = Vec::new();
    for word in line.words.as_deref().unwrap_or_default().split(' ') {
        match told.last_mut() {
            Some((last, times)) if *last == word => *times += 1,
            _ => told.push((word, 1)),
        }
    }
    let told: Vec<String> = told.iter().map(|(word, n)| format!("{word} {n}")).collect();
    told.join(" ")
}

impl WithRadio {
    fn new(name: &str) -> Self {
        let mut room = Room::new(name);
        let bus = Bus::new(&room.root).unwrap();
        let judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
        let names = bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "test");
        room.clock = Some(monotonic_us());
        room.senses(true);
        Self {
            room,
            names: names.unwrap(),
            judge: Some(judge),
            bus,
        }
    }

    /// `voice` speaks for `ms`, slowly enough for each answer to come.
    fn speaks(&mut self, voice: u8, ms: u64) {
        self.room.voice = voice;
        for _ in 0..ms / 100 {
            self.room.hears(100, true);
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// `voice` says "Hey Lamp" and goes on, for `ms` in all. Gives when the name was said.
    fn calls(&mut self, voice: u8, ms: u64) -> u64 {
        self.speaks(voice, 1_000);
        let said_us = self.room.clock.unwrap() - 500_000;
        self.name(said_us, true);
        self.speaks(voice, ms - 1_000);
        said_us
    }

    /// The hearing of the name said at `said_us` is told: `rising` while it is still being said, and again as it is over.
    fn name(&mut self, said_us: u64, rising: bool) {
        let now_us = self.room.clock.unwrap();
        let name = NameHeard {
            hearing: said_us,
            score: 0.95,
            ago_ms: ((now_us - said_us) / 1_000) as u32,
            rising,
        };
        self.names.publish_json(now_us, &name).unwrap();
    }

    /// The next line that is `one`, while the radio talks on.
    fn told(&mut self, one: impl Fn(&HearingLine) -> bool) -> HearingLine {
        for _ in 0..100 {
            while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
                let line: HearingLine = message.parse().unwrap();
                line.check().unwrap();
                if one(&line) {
                    return line;
                }
            }
            self.speaks(RADIO, 100);
        }
        panic!("no such line while the radio talked");
    }

    /// The mind is asked whose the words are.
    fn asked(&mut self) -> HearingLine {
        self.told(|line| line.since_name)
    }

    /// The mind has read them: those that say "call" are the caller's, once others follow.
    fn reads(&mut self, asked: &HearingLine) -> Finished {
        let words = asked.words.as_deref().unwrap();
        let theirs = |word: &&str| *word == "call";
        let words: Vec<&str> = words.split(' ').collect();
        let from = words.iter().position(theirs).unwrap();
        let to = 1 + words.iter().rposition(theirs).unwrap();
        let theirs = (to < words.len()).then_some((from as u16, to as u16));
        let finished = theirs.map_or(Finished::No, |_| Finished::Yes);
        self.says(asked, finished, theirs);
        finished
    }

    fn says(&mut self, line: &HearingLine, finished: Finished, theirs: Option<(u16, u16)>) {
        let answer = CallPause {
            line: line.line.clone(),
            until_us: line.until_us.unwrap(),
            finished,
            theirs,
            to_others: None,
            others_follow: false,
            leaves: None,
            // The room's clock runs ahead of the real one.
            at_us: self.room.clock.unwrap(),
        };
        answer.check().unwrap();
        (self.room.pauses.publish_json(monotonic_us(), &answer)).unwrap();
    }

    /// The newest state of the turn.
    fn turn(&mut self) -> HearingTurn {
        let turns = &mut self.room.turns;
        let mut newest = turns
            .recv(Duration::from_millis(300))
            .unwrap()
            .expect("a turn");
        while let Some(next) = turns.recv(Duration::ZERO).unwrap() {
            newest = next;
        }
        newest.parse().unwrap()
    }

    /// The newest state of `line`. An older one's end is told again once its words are read, and may come after it.
    fn turn_of(&mut self, line: &str) -> HearingTurn {
        let mut newest = None;
        for _ in 0..100 {
            while let Some(next) = self.room.turns.recv(Duration::ZERO).unwrap() {
                let next: HearingTurn = next.parse().unwrap();
                newest = Some(next).filter(|next| next.line == line).or(newest);
            }
            if let Some(newest) = newest {
                return newest;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("nobody told of {line}");
    }

    /// The final words and Ended arrive on separate topics. Wait for the radio's own line.
    fn radio_after(&mut self, ended: &[&HearingLine]) -> HearingTurn {
        let mut radio = self.turn();
        for _ in ended {
            if !ended.iter().any(|line| line.line == radio.line) {
                break;
            }
            assert_eq!(radio.state, TurnState::Ended);
            radio = self.turn();
        }
        assert!(!ended.iter().any(|line| line.line == radio.line));
        assert_eq!(radio.state, TurnState::GoesOn);
        radio
    }
}

/// The radio talks on, and yet whoever called the lamp has finished: their line is over with their words alone. What the radio
/// said before is a line of its own, and what it says now is another, of a voice that goes on.
#[test]
fn who_called_the_lamp_has_finished_though_a_radio_talks_on() {
    // No voice service, including on the second call after the lamp spoke.
    let mut with = WithRadio::new("beside-radio");
    let from_us = with.room.clock.unwrap();
    with.speaks(RADIO, 8_000);
    let said_us = with.calls(CALLER, 3_000);
    let asked = loop {
        let asked = with.asked();
        if with.reads(&asked) == Finished::Yes {
            break asked;
        }
    };
    assert_eq!(asked.start_us, from_us);
    assert!(
        count(&asked).starts_with("news 16 call 6 news"),
        "{}",
        count(&asked)
    );
    let name = asked.name_in_line.unwrap();
    assert_eq!((name.before_other, name.after_other), (None, None));
    assert_eq!(
        asked
            .words
            .as_deref()
            .unwrap()
            .split_whitespace()
            .nth(usize::from(name.word)),
        Some("call")
    );
    // Neither waits for the other: what the radio said is read whole, and theirs has its words.
    let both = [(); 2].map(|()| with.told(|line| line.r#final));
    let (radio, theirs): (Vec<_>, Vec<_>) =
        both.into_iter().partition(|line| line.line == asked.line);
    assert_eq!(radio[0].words.as_deref(), Some("better words and more"));
    let (radio, theirs) = (&radio[0], &theirs[0]);
    assert_eq!(count(theirs), "call 6");
    assert!(!theirs.words_before_name);
    assert!(theirs.start_us.abs_diff(from_us + 8_000_000) <= 50_000);
    let for_ms = u64::from(theirs.sound.as_ref().unwrap().for_ms);
    assert!(for_ms.abs_diff(3_000) <= 50, "{for_ms}");
    let goes_on = with.radio_after(&[radio, theirs]);

    // The same hearing told once more, as it is over, calls nobody in the radio's line.
    with.name(said_us, false);
    with.speaks(RADIO, 1_000);
    assert_eq!(with.turn().state, TurnState::GoesOn);

    // The lamp answers, and the radio is taken out with its voice. That is no pause of it: it is the same voice still, in the
    // same line.
    let declared = SpeakerPlayed::declaration();
    let mut played = (with.bus)
        .publisher_declared(SpeakerPlayed::TOPIC, &declared, "test")
        .unwrap();
    let now = with.room.clock.unwrap();
    let sounds = SpeakerPlayed {
        of: Some("say-1".into()),
        from: 0,
        to: 144_000,
        start_us: now,
        end_us: now + 3_000_000,
        level: 0.5,
        coming: Vec::new(),
        ended: None,
    };
    played.publish_json(monotonic_us(), &sounds).unwrap();
    thread::sleep(Duration::from_millis(50));
    with.room.hears(3_000, false);
    let covered = with.turn();
    assert_eq!(
        (&covered.line, covered.state),
        (&goes_on.line, TurnState::GoesOn)
    );

    // Its pause is nobody's, and somebody who calls the lamp in the middle of it is heard as before.
    with.speaks(RADIO, 3_000);
    with.room.hears(300, false);
    assert_eq!(with.turn().state, TurnState::GoesOn);
    with.calls(CALLER, 2_000);
    // The turn is latest. If the name arrives before the audio reader
    // catches up after the pause, Resumed has already replaced Speaking.
    let called = with.turn();
    assert_eq!(called.line, goes_on.line);
    assert!(matches!(
        called.state,
        TurnState::Speaking | TurnState::Resumed
    ));
    loop {
        let asked = with.asked();
        assert_eq!(asked.line, goes_on.line);
        let name = asked.name_in_line.unwrap();
        assert_eq!((name.before_other, name.after_other), (None, None));
        assert!(asked.words.as_deref().unwrap().starts_with("news "));
        if with.reads(&asked) == Finished::Yes {
            break;
        }
    }
    let second = with.told(|line| line.r#final && line.line != goes_on.line);
    assert_eq!(count(&second), "call 4");
    assert!(!second.words_before_name);
}

/// That somebody else speaks by now is told once it was heard, and not while the caller's words are all there is.
#[test]
fn another_voice_after_the_callers_is_told_once_it_is_heard() {
    let mut with = WithRadio::new("beside-voices");
    knows_the_voices(&with.bus);
    with.speaks(RADIO, 4_000);
    with.calls(CALLER, 4_000);
    loop {
        let asked = with.asked();
        let words = asked.words.as_deref().unwrap();
        if asked.another_voice {
            assert!(words.ends_with("news"), "{words}");
            let name = asked.name_in_line.unwrap();
            assert_eq!(name.before_other, Some(true));
            assert_eq!(name.after_other, Some(true));
            break;
        }
        with.says(&asked, Finished::No, None);
    }
}

/// Words go on while it is asked whose voice they are in. What is told of a voice is true of the words it names, and those
/// after them aren't said to be in it: a radio right behind the caller's words was told as the caller's own voice.
#[test]
fn a_voice_is_told_of_the_words_it_was_compared_in() {
    let mut with = WithRadio::new("beside-which");
    knows_the_voices(&with.bus);
    with.speaks(RADIO, 4_000);
    with.calls(CALLER, 4_000);
    let (mut same, mut other) = (0, 0);
    while other == 0 {
        let asked = with.asked();
        let words: Vec<&str> = asked.words.as_deref().unwrap().split(' ').collect();
        let name = asked.name_in_line.unwrap();
        assert_eq!(name.after_other.is_some(), name.after_words.is_some());
        if let Some((from, to)) = name.after_words {
            let is_other = name.after_other.unwrap();
            let middle = words[usize::from(from.midpoint(to))];
            assert_eq!(middle == "news", is_other, "{words:?}: {name:?}");
            same += usize::from(!is_other);
            other += usize::from(is_other);
        }
        with.says(&asked, Finished::No, None);
    }
    assert!(same > 0, "the caller's own words were compared too");
}

/// While they may not have finished, or nobody could say, the line stays as it is, and the mind is asked again as more is said.
#[test]
fn while_they_speak_on_the_mind_is_asked_again_with_more_words() {
    let mut with = WithRadio::new("beside-again");
    // The radio has words already, even within the old opening window.
    with.speaks(RADIO, 1_500);
    with.calls(CALLER, 2_000);
    let mut words = 0;
    for finished in [Finished::No, Finished::NotKnown, Finished::No] {
        let asked = with.asked();
        let many = asked.words.as_deref().unwrap().split(' ').count();
        assert!(many > words, "{finished:?}");
        words = many;
        with.says(&asked, finished, None);
    }
    // One that is gone never answers, and another is asked in its place.
    let asked = with.asked();
    with.judge = Some(with.bus.subscribe(HearingLine::TOPIC, "call").unwrap());
    let again = with.asked();
    assert!(again.line == asked.line && again.until_us > asked.until_us);
}

/// "You just say Hey Lamp and it answers", in a quiet room: the name alone cuts nothing, and the line is over in the quiet with
/// all its words.
#[test]
fn a_name_in_the_middle_of_ones_own_words_cuts_nothing() {
    let mut with = WithRadio::new("beside-own");
    knows_the_voices(&with.bus);
    with.speaks(CALLER, 4_000);
    with.calls(CALLER, 2_000);
    let mut over = None;
    while over.is_none() {
        with.room.hears(100, false);
        thread::sleep(Duration::from_millis(10));
        while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            if line.since_name {
                assert!(!line.another_voice, "it is one voice");
                assert!(!line.words_before_name);
                // The judge has the question before the name. Nothing follows
                // the caller's own words to cut off.
                let name = line.name_in_line.unwrap();
                assert!(name.word >= 8);
                assert_eq!(with.reads(&line), Finished::No);
            } else if line.until_us.is_some() {
                with.says(&line, Finished::Yes, None);
            }
            over = line.r#final.then_some(line);
        }
    }
    let over = over.unwrap();
    assert!(over.words_before_name);
    assert!(over.line.ends_with("-line-1"), "{}", over.line);
    assert!(u64::from(over.sound.unwrap().for_ms) >= 6_000);
}

/// "Hey … Lamp, …", said slowly: the ear is sure of the name only 0.8 s after its first sign, and the reader has a first word
/// by then. That word is the call itself, and nobody spoke before it.
#[test]
fn a_name_that_grows_sure_slowly_has_no_words_before_it() {
    let mut with = WithRadio::new("beside-slow");
    let start_us = with.room.clock.unwrap();
    with.speaks(CALLER, 1_300);
    let sent_us = with.room.clock.unwrap();
    let name = NameHeard {
        hearing: start_us + 500_000,
        score: 0.95,
        ago_ms: 0,
        rising: true,
    };
    with.names.publish_json(sent_us, &name).unwrap();
    with.speaks(CALLER, 1_700);
    let mut over = None;
    while over.is_none() {
        with.room.hears(100, false);
        thread::sleep(Duration::from_millis(10));
        while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            assert!(!line.words_before_name && !line.since_name);
            if line.until_us.is_some() {
                with.says(&line, Finished::Yes, None);
            }
            over = line.r#final.then_some(line);
        }
    }
    assert_eq!(over.unwrap().start_us, start_us);
}

/// A question first, the name at its end, and a radio taking over. Even with
/// no voice matches, the judge can return the caller from the very first word.
#[test]
fn a_request_before_the_name_stays_with_the_caller_when_radio_follows() {
    let mut with = WithRadio::new("beside-question");
    let start = with.room.clock.unwrap();
    with.speaks(CALLER, 4_000);
    with.calls(CALLER, 2_000);
    let asked = loop {
        let asked = with.asked();
        if with.reads(&asked) == Finished::Yes {
            break asked;
        }
    };
    assert!(
        count(&asked).starts_with("call 12 news"),
        "{}",
        count(&asked)
    );
    let name = asked.name_in_line.unwrap();
    assert!(name.word >= 8);
    assert_eq!((name.before_other, name.after_other), (None, None));
    let answer = with.told(|line| line.r#final);
    assert_eq!(answer.line, asked.line);
    assert_eq!(answer.start_us, start);
    assert_eq!(count(&answer), "call 12");
    assert!(answer.words_before_name);
    with.radio_after(&[&answer]);
}

impl WithRadio {
    /// Everybody pauses, and by the words others have spoken on after whoever called.
    fn others_follow(&mut self) -> HearingLine {
        self.room.hears(300, false);
        let paused = self.pause();
        self.answers(&paused, Finished::No, true);
        paused
    }

    /// The words at the pause they are in.
    fn pause(&mut self) -> HearingLine {
        for _ in 0..200 {
            while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
                let line: HearingLine = message.parse().unwrap();
                assert!(!line.since_name, "nobody has said yet that others speak");
                if line.until_us.is_some() {
                    return line;
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no words at the pause");
    }

    fn answers(&mut self, line: &HearingLine, finished: Finished, others_follow: bool) {
        let answer = CallPause {
            line: line.line.clone(),
            until_us: line.until_us.unwrap(),
            finished,
            theirs: None,
            to_others: None,
            others_follow,
            leaves: None,
            at_us: self.room.clock.unwrap(),
        };
        answer.check().unwrap();
        (self.room.pauses.publish_json(monotonic_us(), &answer)).unwrap();
        thread::sleep(Duration::from_millis(50));
    }

    /// The mind reads the call it is asked about until others follow it, and its words are cut out.
    fn cut(&mut self) -> HearingLine {
        loop {
            let asked = self.asked();
            let words = asked.words.as_deref().unwrap();
            let words: Vec<&str> = words.split(' ').collect();
            let name = usize::from(asked.name_in_line.unwrap().word);
            assert_eq!(words[name], "call");
            let others = |word: &&str| *word != "call";
            let from = words[..name].iter().rposition(others).map_or(0, |n| n + 1);
            let to = words[name..].iter().position(others).map(|n| name + n);
            let theirs = to.map(|to| (from as u16, to as u16));
            let finished = theirs.map_or(Finished::No, |_| Finished::Yes);
            self.says(&asked, finished, theirs);
            if theirs.is_some() {
                break;
            }
        }
        self.told(|line| line.r#final && count(line).starts_with("call"))
    }
}

/// They call in a quiet room, and only then a radio begins, which never leaves the line quiet for long. By the words at one of
/// its pauses others have spoken on: theirs are cut out, and the radio's line goes on beside them.
#[test]
fn who_called_first_has_finished_though_a_radio_began_after() {
    let mut with = WithRadio::new("beside-later");
    with.calls(CALLER, 3_000);
    with.speaks(RADIO, 3_000);
    let line = with.others_follow();
    let theirs = with.cut();
    assert_eq!(theirs.line, line.line);
    assert_eq!(count(&theirs), "call 6");
    assert!(!theirs.words_before_name);
    with.radio_after(&[&theirs]);
}

/// A pause at which they are in the middle of it says nothing of others: nobody is asked whose the words are.
#[test]
fn who_goes_on_after_a_pause_alone_is_asked_nothing_more() {
    let mut with = WithRadio::new("beside-alone");
    with.calls(CALLER, 2_000);
    for _ in 0..2 {
        with.room.hears(300, false);
        let paused = with.pause();
        with.answers(&paused, Finished::No, false);
        with.speaks(CALLER, 1_000);
    }
    with.room.hears(300, false);
    let paused = with.pause();
    with.answers(&paused, Finished::Yes, false);
    let over = with.room.over_in_quiet();
    assert_eq!(over.line, paused.line);
}

/// They call twice in the radio's one line: each call is cut out in its turn, the first one first.
#[test]
fn each_call_in_a_line_is_cut_out_in_its_turn() {
    let mut with = WithRadio::new("beside-twice");
    with.calls(CALLER, 3_000);
    with.speaks(RADIO, 3_000);
    // The second call says by itself that the line holds more than one.
    with.calls(CALLER, 2_000);
    with.speaks(RADIO, 1_000);
    let first = with.cut();
    assert_eq!(count(&first), "call 6");
    let second = with.cut();
    assert_ne!(second.line, first.line);
    assert_eq!(count(&second), "call 4");
}

/// Words of self-harm beside a radio wait for nobody: no mind says a word here.
#[test]
fn words_of_self_harm_beside_a_radio_wait_for_nobody() {
    let mut with = WithRadio::new("beside-hurt");
    with.judge = None;
    with.speaks(RADIO, 4_000);
    with.calls(HURT, 2_000);
    let over = with.told(|line| line.r#final && line.harm);
    assert!(
        over.care && count(&over).starts_with("suicide"),
        "{}",
        count(&over)
    );
}

/// The name's ear is quicker than the reader: as the name is told, the last word there is still the radio's. Nobody is asked whose the
/// words are before the caller's own is among them.
#[test]
fn the_name_is_never_at_a_word_from_before_it() {
    let mut with = WithRadio::new("beside-early");
    with.speaks(RADIO, 4_000);
    let said_us = with.room.clock.unwrap();
    with.name(said_us, true);
    with.speaks(CALLER, 3_000);
    let asked = with.asked();
    let at = usize::from(asked.name_in_line.unwrap().word);
    let word = asked.words.as_deref().unwrap().split_whitespace().nth(at);
    assert_eq!(word, Some("call"), "{}", count(&asked));
}

/// The radio does not pause. Both reports of a second call reach the ears while the mind is
/// still locating the first. Only the audio left after the first answer can carry the next call.
#[test]
fn a_second_call_can_finish_before_the_first_is_cut_out() {
    let mut with = WithRadio::new("beside-second");
    with.speaks(RADIO, 3_000);
    let old = with.calls(CALLER, 3_000);
    let first = loop {
        let asked = with.asked();
        if count(&asked).contains("call 6 news") {
            break asked;
        }
        with.says(&asked, Finished::No, None);
    };
    with.name(old, false);
    // A separate repetition within the first request belongs to that request.
    with.name(old + 1_000_000, false);
    let new = with.calls(CALLER, 2_000);
    with.name(new, false);
    with.speaks(RADIO, 500);
    assert_eq!(with.reads(&first), Finished::Yes);
    // What the first call asked for and the question about the second come by two ways, in either order. The question is
    // asked once until it is answered, so it is kept if it is the first of them.
    let (mut one, mut next) = (None, None);
    while one.is_none() || next.is_none() {
        let line = with.told(|line| line.line != first.line && (line.r#final || line.since_name));
        if line.r#final {
            one.get_or_insert(line);
        } else {
            next = Some(line);
        }
    }
    let (one, mut next) = (one.unwrap(), next.unwrap());
    assert_eq!(count(&one), "call 6");
    // Not told as the radio: somebody waits there for an answer.
    assert_ne!(with.turn_of(&next.line).state, TurnState::GoesOn);
    loop {
        assert!(next.start_us > old && next.start_us < new);
        let n = usize::from(next.name_in_line.unwrap().word);
        assert_eq!(
            next.words.as_deref().unwrap().split_whitespace().nth(n),
            Some("call")
        );
        if with.reads(&next) == Finished::Yes {
            break;
        }
        next = with.asked();
    }
    let two = with.told(|line| line.r#final && count(line) == "call 4");
    assert!(two.start_us > one.start_us);
    with.name(new, false);
    with.speaks(RADIO, 1_000);
    with.radio_after(&[&one, &two]);
}

/// A television talks on without a pause as the lamp wakes: what it says is no line, but whoever calls the lamp then is heard
/// (Hear 2, 28 Dec: called and lit, it was deaf to everybody for two minutes).
#[test]
fn called_beside_a_radio_that_talked_on_as_it_woke_is_a_line() {
    let (mut with, _) = wakes("woke-radio", Some(true));
    with.speaks(RADIO, 5_000);
    let quiet = with.room.lines.recv(Duration::from_millis(200)).unwrap();
    assert!(quiet.is_none(), "nobody called it");
    with.calls(CALLER, 3_000);
    let line = with.told(|line| {
        line.words
            .as_deref()
            .is_some_and(|words| words.contains("call"))
    });
    assert!(
        !line.words.unwrap().starts_with("news news"),
        "not what the radio said before"
    );
}

/// "Hey Lamp. Hey Lamp?", with a television behind them: the second call falls into the waking, and nobody spoke before it. It is a
/// line of their own as well as one that comes later, and the last report of the call that woke it begins none.
#[test]
fn who_calls_it_again_as_it_wakes_is_heard() {
    for before_ms in [4_000, 0] {
        let (mut with, woke_us) = wakes(&format!("woke-beside-{before_ms}"), Some(true));
        with.speaks(RADIO, before_ms / 2);
        with.name(woke_us, false);
        with.speaks(RADIO, before_ms / 2);
        let told = with.room.lines.recv(Duration::from_millis(200)).unwrap();
        assert!(told.is_none(), "the television's");
        with.speaks(CALLER, 1_000);
        let said_us = with.room.clock.unwrap() - 500_000;
        with.name(said_us, true);
        with.speaks(CALLER, 2_000);
        let asked = loop {
            let asked = with.asked();
            if with.reads(&asked) == Finished::Yes {
                break asked;
            }
        };
        assert!(count(&asked).starts_with("call "), "{}", count(&asked));
        let theirs = with.told(|line| line.r#final && line.line == asked.line);
        assert_eq!(count(&theirs), "call 6", "{before_ms}");
        assert!(theirs.start_us.abs_diff(said_us - 500_000) <= 50_000);
        // And the television goes on, as beside any call.
        with.radio_after(&[&theirs]);
    }
}

/// The name is told before its own sound is read here, as the ear is behind: what is open then is the television's, and stays
/// nobody's line. Told once more as it is over, it is a call.
#[test]
fn a_name_told_ahead_of_its_sound_does_not_give_the_televisions_words() {
    let (mut with, _) = wakes("woke-ahead", Some(true));
    with.speaks(RADIO, 4_000);
    let now_us = with.room.clock.unwrap();
    let ahead = NameHeard {
        hearing: now_us + 1_000_000,
        score: 0.95,
        ago_ms: 0,
        rising: true,
    };
    (with.names.publish_json(now_us + 1_000_000, &ahead)).unwrap();
    with.speaks(RADIO, 200);
    let told = with.room.lines.recv(Duration::from_millis(300)).unwrap();
    assert!(told.is_none(), "the television's");
    with.speaks(CALLER, 2_000);
    with.name(now_us + 1_000_000, false);
    let line = with.told(|line| {
        line.words
            .as_deref()
            .is_some_and(|words| words.contains("call"))
    });
    assert!(!line.words.unwrap().starts_with("news news news"));
}

/// The one line that is the call that woke it, of all told within `ms` of silence, and how many others were told.
fn told_awake(with: &mut WithRadio, ms: u64) -> (Vec<HearingLine>, usize) {
    let (mut woke, mut others) = (Vec::new(), 0);
    for _ in 0..ms / 100 {
        with.room.hears(100, false);
        thread::sleep(Duration::from_millis(10));
    }
    while let Some(message) = with.room.lines.recv(Duration::from_secs(1)).unwrap() {
        let line: HearingLine = message.parse().unwrap();
        line.check().unwrap();
        if line.woke {
            woke.push(line);
        } else {
            others += 1;
        }
    }
    (woke, others)
}

/// Asleep and awake again: `called` since it slept, before that, or not at all. Gives when it was put to sleep, or called since.
fn wakes(name: &str, called: Option<bool>) -> (WithRadio, u64) {
    let mut with = WithRadio::new(name);
    with.room.senses.lock().unwrap().2 = true;
    with.room.senses(false);
    thread::sleep(Duration::from_millis(100));
    // By the room's own clock, as the gate's word is, and a second into the sleep: the gate says it again and again, and an ear
    // that missed the first has it from then on.
    let now_us = monotonic_us() + 1_000_000;
    with.room.clock = Some(now_us);
    let called_us = now_us - u64::from(called == Some(false)) * 4_000_000;
    if called.is_some() {
        with.name(called_us, false);
        thread::sleep(Duration::from_millis(50));
    }
    // It opens once the gate has heard of the call, and not in the same moment.
    with.room.clock = Some(now_us + 300_000);
    with.room.senses(true);
    (with, called_us)
}

/// Called awake, whoever called says no more, or was in the middle of a sentence and has ended it: they wait, and the mind is told
/// once that they called, with none of their words. A hand that woke it asks for nothing, and what is said right behind it is a line,
/// whole: there was no half sentence (hear-m2, 28 Dec). So with a name from before the sleep, and then a hand (contract 0.530).
#[test]
fn whoever_called_it_awake_and_waits_is_told_once() {
    for (name, called, on_ms, calls, lines) in [
        ("silent", Some(true), 0, 1, false),
        ("long", Some(true), 6_000, 1, false),
        ("half", Some(true), 1_500, 1, false),
        ("hand", None, 0, 0, false),
        ("hand-half", None, 1_500, 0, true),
        ("before", Some(false), 1_500, 0, true),
    ] {
        let (mut with, called_us) = wakes(&format!("awake-{name}"), called);
        with.speaks(CALLER, on_ms);
        let (woke, others) = told_awake(&mut with, 4_000);
        assert_eq!((woke.len(), others > 0), (calls, lines), "{name}");
        if let Some(line) = woke.first() {
            assert_eq!((line.start_us, line.r#final), (called_us, true), "{name}");
            // And how long somebody talked on, whoever that was (Hear 2, 28 Dec: a television, a minute).
            let talked_ms = u64::from(line.sound.unwrap().for_ms);
            assert!(talked_ms.abs_diff(on_ms) <= 100, "{name}: {talked_ms}");
        }
    }
}

/// "Hey Lamp", half a second, "what time is it?" (Quiet 2, 28 Dec): their line alone, and no other that says that they wait.
#[test]
fn who_speaks_on_after_half_a_second_gets_no_second_answer() {
    let (mut with, _) = wakes("awake-on", Some(true));
    with.room.hears(500, false);
    with.speaks(CALLER, 1_500);
    let (woke, others) = told_awake(&mut with, 4_000);
    assert!(woke.is_empty() && others > 0, "{woke:?}, {others}");
}
