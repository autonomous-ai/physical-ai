//! Somebody calls the lamp while a radio talks, which never pauses. The lamp's name comes from the test, and so do the
//! mind's answers.
use super::*;
use pai_msgs::NameHeard;

pub const RADIO: u8 = 3;
pub const CALLER: u8 = 4;
pub const HURT: u8 = 9;
/// The caller says the lamp's name, as a reader writes it.
pub const NAMES: u8 = 14;
/// The live reader of what follows a call goes at this sound.
pub const BREAKS_OFF: u8 = 11;
/// The caller beside the radio: the piece has the radio's number, and the caller's voice is told beside it.
pub const BOTH: u8 = 5;
/// The radio, and that it is alone in it is told only with the next piece.
pub const NOT_SAID: u8 = 6;

pub struct WithRadio {
    pub room: Room,
    bus: Bus,
    names: Publisher,
    judge: Option<Subscriber>,
    /// How far the ear has heard.
    heard: Subscriber,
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
        let mut later = Vec::new();
        while let Ok(request) = knows.recv(Duration::from_millis(20)) {
            let Some(mut request) = request else { continue };
            let sound = request.attachment(1 << 20).unwrap().unwrap();
            let of = request.body["of"].clone();
            let mut beside = std::mem::take(&mut later);
            let said = sound[sound.len() / 2];
            let (voice, others) = match said {
                BOTH => (RADIO, vec![CALLER]),
                NOT_SAID => (RADIO, vec![]),
                alone => (alone, vec![]),
            };
            let told = serde_json::json!({"of": of, "voices": others});
            if said == NOT_SAID {
                later.push(told);
            } else {
                beside.push(told);
            }
            let voice = serde_json::json!({"voice": voice, "beside": beside});
            if knows.reply(request, Ok(voice)).is_err() {
                return;
            }
        }
    });
}

/// How many of each word, in their order: "news 8 call 6".
pub fn count(line: &HearingLine) -> String {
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

/// How far behind the sound the ear may be, at the worst. No test waits for it but one that fails.
const CATCHES_UP: Duration = Duration::from_secs(30);

impl WithRadio {
    pub fn new(name: &str) -> Self {
        Self::with_readers(name, false)
    }

    pub fn with_readers(name: &str, slow: bool) -> Self {
        let mut room = Room::with_readers(name, FOR_THE_LAMP, slow);
        let bus = Bus::new(&room.root).unwrap();
        let judge = bus.subscribe(HearingLine::TOPIC, "call").unwrap();
        let heard = bus.subscribe_typed(HearingHeard::TOPIC, "test", HearingHeard::TYPE);
        let names = bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "test");
        room.clock = Some(monotonic_us());
        room.senses(true);
        Self {
            room,
            names: names.unwrap(),
            judge: Some(judge),
            heard: heard.unwrap(),
            bus,
        }
    }

    /// `voice` speaks for `ms`, slowly enough for each answer to come.
    pub fn speaks(&mut self, voice: u8, ms: u64) {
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
    /// Both ears hear the same sound at the same time, so not before this one has come as far, however fast the room is told.
    pub fn name(&mut self, said_us: u64, rising: bool) {
        let since = Instant::now();
        loop {
            assert!(
                since.elapsed() < CATCHES_UP,
                "the ear never came as far as the name"
            );
            let heard = self.heard.recv(Duration::from_millis(100)).unwrap();
            if heard.is_some_and(|heard| heard.parse::<HearingHeard>().unwrap().until_us >= said_us)
            {
                break;
            }
        }
        self.name_told(said_us, rising);
    }

    /// The same at once: the name that woke the lamp was said while this ear was shut, which never hears as far as that.
    pub fn name_told(&mut self, said_us: u64, rising: bool) {
        let now_us = self.room.clock.unwrap();
        let name = NameHeard {
            hearing: said_us,
            score: 0.95,
            ago_ms: ((now_us - said_us) / 1_000) as u32,
            rising,
            greeted: None,
        };
        self.names.publish_json(now_us, &name).unwrap();
    }

    /// The next line that is `one`, while the radio talks on.
    pub fn told(&mut self, one: impl Fn(&HearingLine) -> bool) -> HearingLine {
        self.told_while(RADIO, one)
    }

    /// The same, while `voice` does. The room is told ten times faster than it speaks, and the ear may be seconds behind on a busy
    /// machine: what it was told is heard to the end before nobody said such a line.
    fn told_while(&mut self, voice: u8, one: impl Fn(&HearingLine) -> bool) -> HearingLine {
        let mut rounds = 0..100;
        let mut quiet_since = Instant::now();
        while quiet_since.elapsed() < CATCHES_UP {
            while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
                let line: HearingLine = message.parse().unwrap();
                line.check().unwrap();
                if one(&line) {
                    return line;
                }
            }
            if rounds.next().is_some() {
                self.speaks(voice, 100);
                quiet_since = Instant::now();
            } else {
                thread::sleep(Duration::from_millis(10));
            }
        }
        panic!("no such line while they talked");
    }

    /// The mind is asked whose the words are.
    pub fn asked(&mut self) -> HearingLine {
        self.told(|line| line.since_name)
    }

    /// Everything they said is read, and the mind has said of all of it that they have finished: the line, and how many words it has,
    /// more than `had`.
    fn asked_of_all(&mut self, had: usize) -> (String, usize) {
        let (mut asked, mut since) = ((String::new(), had), Instant::now());
        let mut quiet = 30;
        while asked.0.is_empty() || since.elapsed() < Duration::from_millis(400) {
            assert!(since.elapsed() < CATCHES_UP, "not asked");
            // The question about their last words comes with the reader's next message, half a second of sound later.
            if quiet > 0 {
                quiet -= 1;
                self.room.hears(20, false);
            }
            if let Some(message) = self.room.lines.recv(Duration::from_millis(10)).unwrap() {
                let line: HearingLine = message.parse().unwrap();
                let said = count(&line);
                assert!(!line.r#final || !said.contains("call"), "cut at {said}");
                if line.until_us.is_some() && !line.since_name && !line.r#final {
                    // A pause, and they may speak on.
                    self.says(&line, Finished::No, None);
                }
                let words = line.words.as_deref().unwrap_or_default().split(' ');
                let first = words.clone().position(|word| word == "call");
                let many = words.count();
                if let Some(first) = first.filter(|_| line.since_name && many > had) {
                    self.says(&line, Finished::Yes, Some((first as u16, many as u16)));
                    (asked, since) = ((line.line, many), Instant::now());
                }
            }
        }
        asked
    }

    /// The mind has read them: those that say "call" are the caller's, and they have finished, by what it can read.
    pub fn reads(&mut self, asked: &HearingLine) -> Finished {
        let words = asked.words.as_deref().unwrap();
        let theirs = |word: &&str| *word == "call";
        let words: Vec<&str> = words.split(' ').collect();
        let from = words.iter().position(theirs).unwrap();
        let to = 1 + words.iter().rposition(theirs).unwrap();
        self.says(asked, Finished::Yes, Some((from as u16, to as u16)));
        // Cut out only once others follow.
        if to < words.len() {
            Finished::Yes
        } else {
            Finished::No
        }
    }

    pub fn says(&mut self, line: &HearingLine, finished: Finished, theirs: Option<(u16, u16)>) {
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
    pub fn turn(&mut self) -> HearingTurn {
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

    /// The radio's own line, open. How many older lines are told as over behind it, and when, nobody knows: each of them once
    /// more as its words are read. So those are passed over, and no other
    /// line may be over.
    pub fn radio_after(&mut self, ended: &[&HearingLine]) -> HearingTurn {
        for _ in 0..30 {
            let radio = self.turn();
            let is_over = ended.iter().any(|line| line.line == radio.line);
            if radio.state != TurnState::Ended {
                assert!(!is_over);
                assert_eq!(radio.state, TurnState::GoesOn);
                return radio;
            }
            assert!(is_over, "the radio's own line was cut off");
        }
        panic!("the radio has no line of its own");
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
    let (radio, theirs) = (&radio[0], &theirs[0]);
    let news = radio.words.as_deref().unwrap();
    assert!(news.split(' ').all(|word| word == "news"), "{news}");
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
    let (mut same, mut other) = (false, false);
    while !other {
        // The caller speaks on until their own words were compared, however slow the ear is; then the radio does.
        let speaks = if same { RADIO } else { CALLER };
        let asked = with.told_while(speaks, |line| line.since_name);
        let words: Vec<&str> = asked.words.as_deref().unwrap().split(' ').collect();
        let name = asked.name_in_line.unwrap();
        assert_eq!(name.after_other.is_some(), name.after_words.is_some());
        if let Some((from, to)) = name.after_words {
            // A piece that holds the end of the one and the beginning of the other is of either.
            let compared = &words[usize::from(from)..usize::from(to)];
            if compared.iter().all(|word| *word == compared[0]) {
                let is_other = name.after_other.unwrap();
                assert_eq!(compared[0] == "news", is_other, "{words:?}: {name:?}");
                same |= !is_other;
                other |= is_other;
            }
        }
        with.says(&asked, Finished::No, None);
    }
    assert!(same, "the caller's own words were compared too");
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
        greeted: None,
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

/// The reading of what follows a call broke off. The mind says once more that others follow, and it begins anew: until 28 December it
/// never did, and their line stood open for as long as anybody talked.
#[test]
fn a_reading_of_what_follows_that_broke_off_begins_again() {
    let mut with = WithRadio::new("beside-broke");
    with.speaks(CALLER, 1_500);
    let said_us = with.room.clock.unwrap() - 1_000_000;
    with.name(said_us, false);
    with.speaks(RADIO, 1_500);
    with.others_follow();
    with.speaks(RADIO, 1_000);
    let first = with.asked();
    assert!(
        count(&first).starts_with("call 3 news"),
        "{}",
        count(&first)
    );
    with.speaks(BREAKS_OFF, 500);
    with.speaks(RADIO, 2_000);
    with.others_follow();
    // Asked anew, of all the words so far.
    let again = with.told(|line| line.since_name && line.until_us > first.until_us);
    assert!(
        count(&again).starts_with("call 3 news"),
        "{}",
        count(&again)
    );
    assert_eq!(again.line, first.line);
}

/// The same of a call among others who had spoken before the name: the reading began with it, and by the words at a pause nobody has to say
/// that others follow. It broke off, and nobody was asked whose the words are for nine seconds, until all of them were silent (29 Dec).
#[test]
fn a_reading_begun_at_the_name_that_broke_off_begins_again() {
    let mut with = WithRadio::new("beside-broke-named");
    with.speaks(RADIO, 3_000);
    with.calls(CALLER, 2_000);
    // It breaks off before the mind has answered.
    let first = with.asked();
    with.speaks(BREAKS_OFF, 500);
    with.speaks(RADIO, 2_000);
    // The mind says of a pause that it isn't the end, and nothing of others.
    with.room.hears(300, false);
    let after_us = first.until_us.map(|us| us + 2_000_000);
    let paused = with.told_quietly(|line| !line.since_name && line.until_us > after_us);
    with.answers(&paused, Finished::No, false);
    // Asked anew, of all the words so far.
    let again = with.asked();
    assert!(again.until_us > first.until_us);
    assert_eq!(again.line, first.line);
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
        let since = Instant::now();
        while since.elapsed() < CATCHES_UP {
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

    /// Until the turn is `state`: it is said again and again, and a busy machine takes its time.
    fn comes(&mut self, state: TurnState) {
        let (began, mut newest) = (Instant::now(), None);
        while newest.as_ref().map(|turn: &HearingTurn| turn.state) != Some(state) {
            assert!(
                began.elapsed() < Duration::from_secs(4),
                "{state:?}, not {newest:?}"
            );
            let next = self.room.turns.recv(Duration::from_millis(100)).unwrap();
            newest = next.map(|next| next.parse().unwrap()).or(newest);
        }
    }

    /// Whoever speaks pauses, and the mind says of it whether they have finished.
    fn others_pause(&mut self, finished: Finished) -> HearingLine {
        self.room.hears(300, false);
        let paused = self.pause();
        self.answers(&paused, finished, false);
        paused
    }

    /// The caller's line, over, with their voice known. That is asked at the pause, and no line waits for the answer: here a second of
    /// quiet passes in a few milliseconds, so a line may be over before it. Then they say it again.
    fn known_caller(&mut self) -> HearingLine {
        let since = Instant::now();
        for again in 0.. {
            self.speaks(CALLER, 1_500);
            let paused = self.others_pause(Finished::Yes);
            self.room.hears(1_000, false);
            let line = self.told_quietly(|line| line.r#final && line.line == paused.line);
            let voice = line.sound.as_ref().unwrap().voice;
            if voice == Some(u64::from(CALLER)) {
                eprintln!("their voice was known, said again {again} times");
                return line;
            }
            assert_eq!(voice, None, "taken for somebody else");
            assert!(since.elapsed() < CATCHES_UP, "never known whose voice");
        }
        unreachable!()
    }

    /// The next line that is `one`, with nobody speaking.
    fn told_quietly(&mut self, one: impl Fn(&HearingLine) -> bool) -> HearingLine {
        for _ in 0..500 {
            while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
                let line: HearingLine = message.parse().unwrap();
                if one(&line) {
                    return line;
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no such line in the quiet");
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

    /// Others talk on for a while: `line` stays open, and nobody is asked whose the words are.
    fn nothing_is_cut(&mut self, line: &HearingLine) {
        self.speaks(RADIO, 3_000);
        let until_us = self.room.clock.unwrap() - 500_000;
        let since = Instant::now();
        loop {
            assert!(since.elapsed() < CATCHES_UP, "the ear never came so far");
            let heard = self.heard.recv(Duration::from_millis(100)).unwrap();
            if heard
                .is_some_and(|heard| heard.parse::<HearingHeard>().unwrap().until_us >= until_us)
            {
                break;
            }
        }
        while let Some(message) = self.room.lines.recv(Duration::ZERO).unwrap() {
            let told: HearingLine = message.parse().unwrap();
            assert!(!told.since_name && !told.r#final, "{told:?}");
            assert_eq!(told.line, line.line);
        }
    }

    /// The mind reads the call it is asked about until others follow it, and its words are cut out.
    fn cut(&mut self) -> HearingLine {
        loop {
            let asked = self.asked();
            let words = asked.words.as_deref().unwrap();
            let words: Vec<&str> = words.split(' ').collect();
            let name = usize::from(asked.name_in_line.unwrap().word);
            assert!(["call", "Lamp,"].contains(&words[name]), "{words:?}");
            let others = |word: &&str| !["call", "Lamp,"].contains(word);
            let from = words[..name].iter().rposition(others).map_or(0, |n| n + 1);
            let to = words[name..].iter().position(others).map(|n| name + n);
            let theirs = to.map(|to| (from as u16, to as u16));
            let finished = theirs.map_or(Finished::No, |_| Finished::Yes);
            self.says(&asked, finished, theirs);
            if theirs.is_some() {
                break;
            }
        }
        self.told(|line| {
            line.r#final
                && line
                    .words
                    .as_deref()
                    .is_some_and(|words| words.contains("call"))
        })
    }
}

/// Words that came while the mind was being asked are asked about with its answer, though nothing comes after them: the next
/// result of the reader is what asked again, and a room that fell quiet had none (the PM's lamp, 29 Dec).
#[test]
fn words_that_came_while_the_mind_was_asked_are_asked_about_with_its_answer() {
    let mut with = WithRadio::new("beside-asked-again");
    with.speaks(RADIO, 8_000);
    with.calls(CALLER, 1_000);
    let first = with.asked();
    // The question is out. More is said, the reader has it, and then all are quiet.
    with.speaks(RADIO, 3_000);
    thread::sleep(Duration::from_millis(700));
    while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
        let line: HearingLine = message.parse().unwrap();
        assert!(!line.since_name, "one question at a time: {line:?}");
    }
    with.says(&first, Finished::No, None);
    let mut again = with.told_quietly(|line| line.since_name);
    assert!(again.until_us > first.until_us, "{first:?} {again:?}");
    assert_eq!(again.line, first.line);
    // Of the same words nothing is asked twice. The reader may have had only some of them by then: each question reaches further than
    // the one before.
    loop {
        with.says(&again, Finished::No, None);
        thread::sleep(Duration::from_millis(700));
        let mut next = None;
        while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = message.parse().unwrap();
            if line.since_name {
                assert!(
                    line.until_us > again.until_us,
                    "asked again of the same: {line:?}"
                );
                assert!(next.is_none(), "one question at a time: {line:?}");
                next = Some(line);
            }
        }
        let Some(next) = next else { break };
        again = next;
    }
}

/// More words came meanwhile, and the answer cuts the line: what goes on is another line, and nothing of the old words is
/// asked of it.
#[test]
fn a_line_that_the_answer_cut_is_not_asked_about_with_its_old_words() {
    let mut with = WithRadio::new("beside-asked-cut");
    with.speaks(RADIO, 8_000);
    with.calls(CALLER, 3_000);
    let asked = loop {
        let asked = with.asked();
        // Answered only once others follow theirs, and more has come behind the question.
        let others_follow = !asked.words.as_deref().unwrap().ends_with("call");
        if others_follow {
            break asked;
        }
        with.says(&asked, Finished::No, None);
    };
    with.speaks(RADIO, 3_000);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(with.reads(&asked), Finished::Yes, "{asked:?}");
    thread::sleep(Duration::from_millis(700));
    while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
        let line: HearingLine = message.parse().unwrap();
        assert!(!line.since_name, "asked of a line that was cut: {line:?}");
    }
}

/// The line is over by the time the answer comes: nothing is asked of it any more.
#[test]
fn a_line_that_is_over_is_not_asked_about_with_its_answer() {
    let mut with = WithRadio::new("beside-asked-over");
    with.speaks(RADIO, 8_000);
    with.calls(CALLER, 1_000);
    let first = with.asked();
    with.speaks(RADIO, 3_000);
    with.room.hears(30_000, false);
    let over = with.told_quietly(|line| line.r#final && line.line == first.line);
    with.says(&first, Finished::No, None);
    thread::sleep(Duration::from_millis(700));
    while let Some(message) = with.room.lines.recv(Duration::ZERO).unwrap() {
        let line: HearingLine = message.parse().unwrap();
        assert!(
            !line.since_name,
            "asked of a line that is over: {over:?} {line:?}"
        );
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
    let journal = with.room.journal(&theirs.line);
    let [one] = &journal[..] else {
        panic!("{journal:?}");
    };
    assert!(one.starts_with("cut short by "), "{one}");
    assert_eq!(count(&theirs), "call 6");
    assert!(!theirs.words_before_name);
    with.radio_after(&[&theirs]);
}

/// They ask in a quiet room, and no ear is sure of its name: it stands in the words alone. Others begin after, and the mind says at a pause
/// that they follow. Theirs are cut out all the same: a line stood open for 47 s (29 Dec).
#[test]
fn who_called_by_a_name_only_read_has_finished_though_others_began_after() {
    let mut with = WithRadio::new("beside-read");
    with.speaks(NAMES, 500);
    with.speaks(CALLER, 2_500);
    with.speaks(RADIO, 3_000);
    let line = with.others_follow();
    let theirs = with.cut();
    assert_eq!(theirs.line, line.line);
    assert_eq!(count(&theirs), "Lamp, 1 call 5");
}

/// Others spoke first, so where the line begins isn't where the caller does: theirs begin at the name in the words.
#[test]
fn a_name_only_read_behind_others_words_has_its_own_place() {
    let mut with = WithRadio::new("beside-read-behind");
    with.speaks(RADIO, 2_000);
    with.speaks(NAMES, 500);
    with.speaks(CALLER, 2_500);
    with.speaks(RADIO, 3_000);
    let line = with.others_follow();
    let theirs = with.cut();
    assert_ne!(
        theirs.line, line.line,
        "what came before is a line of its own"
    );
    assert_eq!(count(&theirs), "Lamp, 1 call 5");
}

/// A name neither heard nor read: nothing says where they began, and nobody is asked about a word that is no name.
#[test]
fn with_no_name_at_all_nothing_is_cut_out() {
    let mut with = WithRadio::new("beside-unnamed");
    with.speaks(CALLER, 3_000);
    with.speaks(RADIO, 3_000);
    let line = with.others_follow();
    with.nothing_is_cut(&line);
}

/// It seemed for the lamp, and then it's known to be for somebody else: a name read in it is a mention, and nothing is cut out.
#[test]
fn a_line_that_is_for_others_after_all_is_left_whole() {
    let mut with = WithRadio::new("beside-taken-back");
    with.speaks(NAMES, 500);
    with.speaks(CALLER, 2_500);
    with.speaks(RADIO, 3_000);
    with.others_follow();
    // Of the very pause it is asked about.
    let asked = with.asked();
    let answer = CallPause {
        line: asked.line.clone(),
        until_us: asked.until_us.unwrap(),
        finished: Finished::NotKnown,
        theirs: None,
        to_others: Some(true),
        others_follow: false,
        leaves: None,
        at_us: with.room.clock.unwrap(),
    };
    answer.check().unwrap();
    (with.room.pauses.publish_json(monotonic_us(), &answer)).unwrap();
    thread::sleep(Duration::from_millis(50));
    // What was asked before that may still be answered.
    with.says(&asked, Finished::Yes, Some((0, 6)));
    thread::sleep(Duration::from_millis(50));
    while with.room.lines.recv(Duration::ZERO).unwrap().is_some() {}
    with.nothing_is_cut(&asked);
}

/// The name was only read at first, and then they say it so that it is heard: the line is read anew from there.
#[test]
fn a_name_heard_later_takes_the_place_of_one_only_read() {
    let mut with = WithRadio::new("beside-then-heard");
    with.speaks(NAMES, 500);
    with.speaks(RADIO, 3_000);
    with.others_follow();
    let read = with.asked();
    assert_eq!(read.name_in_line.unwrap().word, 0);
    let said_us = with.calls(CALLER, 2_000);
    let heard = with.told(|line| line.since_name && line.name_in_line.unwrap().word > 0);
    let word = usize::from(heard.name_in_line.unwrap().word);
    let words = heard.words.as_deref().unwrap();
    assert_eq!(words.split(' ').nth(word), Some("call"), "{said_us}");
}

/// They ask, and pause; somebody else begins before the mind's word is there that they are done. By the words at the next pause others
/// have spoken on, and the mind says that whoever called was done at the pause before: theirs is over there, with their words alone.
#[test]
fn done_at_a_pause_before_the_others_theirs_is_over_there() {
    let mut with = WithRadio::new("beside-done");
    with.calls(CALLER, 3_000);
    with.room.hears(300, false);
    let done = with.pause();
    with.speaks(RADIO, 2_600);
    with.others_follow();
    with.answers(&done, Finished::Yes, false);
    let theirs = with.told(|line| line.r#final);
    assert_eq!(
        (theirs.line.as_str(), count(&theirs).as_str()),
        (done.line.as_str(), "call 6")
    );
    // The rest is a line that goes on beside theirs, as soon as they speak in it again.
    with.speaks(RADIO, 500);
    with.comes(TurnState::GoesOn);
}

/// They ask, and pause, and somebody begins to speak just before the mind's word is there that they are done. It is as good then as half a
/// second sooner: the line is over at that pause, with the words it was told with there, and the rest is a line of its own, whoever says it.
#[test]
fn done_at_a_pause_the_line_is_over_there_though_somebody_has_begun() {
    for (name, next) in [("late-others", RADIO), ("late-own", CALLER)] {
        let mut with = WithRadio::new(name);
        with.calls(CALLER, 3_000);
        with.room.hears(300, false);
        let done = with.pause();
        with.speaks(next, 500);
        with.answers(&done, Finished::Yes, false);
        // A queue of its own, from here on: a full one drops the newest.
        let mut turns = with.bus.subscribe(HearingTurn::TOPIC, "test").unwrap();
        let first = with.told_while(next, |line| line.r#final);
        assert_eq!(
            (&first.line, &first.words),
            (&done.line, &done.words),
            "{name}"
        );
        let rest = with.told_while(next, |line| line.line != done.line && line.words.is_some());
        assert!(
            Some(rest.start_us) >= done.until_us,
            "{name}: from there on"
        );
        let mut states = Vec::new();
        while let Some(turn) = turns.recv(Duration::ZERO).unwrap() {
            let turn: HearingTurn = turn.parse().unwrap();
            states.extend((turn.line == rest.line).then_some(turn.state));
        }
        assert!(
            !states.is_empty() && !states.contains(&TurnState::GoesOn),
            "{name}: nobody knows whose it is: {states:?}"
        );
    }
}

/// The word comes with their very first sound: that alone is no line yet, and the word isn't lost by it. Nothing said since, it is over in the
/// pause as ever.
#[test]
fn done_as_somebody_just_begins_the_line_is_over_with_what_they_say() {
    let mut with = WithRadio::new("late-first-sound");
    with.calls(CALLER, 3_000);
    with.room.hears(300, false);
    let done = with.pause();
    with.room.voice = RADIO;
    with.room.hears(20, true);
    thread::sleep(Duration::from_millis(100));
    with.answers(&done, Finished::Yes, false);
    thread::sleep(Duration::from_millis(100));
    let first = with.told_while(RADIO, |line| line.r#final);
    assert_eq!((first.line, first.words), (done.line, done.words));
}

/// The mind takes the word back before anything that makes a line was said: they are in the middle of it after all, and speak on in the same line.
#[test]
fn a_done_that_is_taken_back_cuts_nothing() {
    let mut with = WithRadio::new("late-taken-back");
    with.calls(CALLER, 3_000);
    with.room.hears(300, false);
    let paused = with.pause();
    with.room.voice = CALLER;
    with.room.hears(20, true);
    thread::sleep(Duration::from_millis(100));
    with.answers(&paused, Finished::Yes, false);
    thread::sleep(Duration::from_millis(100));
    with.answers(&paused, Finished::No, false);
    thread::sleep(Duration::from_millis(100));
    with.speaks(CALLER, 2_000);
    with.room.hears(300, false);
    let on = with.told_quietly(|line| line.until_us > paused.until_us);
    assert_eq!(on.line, paused.line);
}

/// Called again behind that pause, with the others between: the first call is over where it was done, and whose words are the second one's
/// is asked, as after any cut. Nobody waits for a line that is told as the others'.
#[test]
fn called_again_behind_the_pause_they_were_done_at_the_second_call_is_waited_for() {
    let mut with = WithRadio::new("beside-done-again");
    with.calls(CALLER, 3_000);
    with.room.hears(300, false);
    let done = with.pause();
    with.speaks(RADIO, 1_000);
    // The second call is known, and nobody has said yet that others follow.
    with.speaks(CALLER, 1_000);
    let again_us = with.room.clock.unwrap() - 500_000;
    with.room.hears(300, false);
    let on = with.told_quietly(|line| !line.since_name && line.until_us > done.until_us);
    with.answers(&on, Finished::No, true);
    with.name(again_us, true);
    with.answers(&done, Finished::Yes, false);
    let asked = with.told(|line| line.since_name && line.line != done.line);
    assert!(
        count(&asked).starts_with("news 2 call"),
        "{}",
        count(&asked)
    );
    assert_ne!(with.turn_of(&asked.line).state, TurnState::GoesOn);
}

/// What this can't know: they say something more behind the pause they were done at, "no, stop" say, and others begin right behind it, with no
/// pause between. That goes with the others' words. With a pause between, the mind says that one.
#[test]
fn what_they_say_behind_that_pause_without_another_goes_with_the_others() {
    let mut with = WithRadio::new("beside-done-more");
    with.calls(CALLER, 3_000);
    with.room.hears(300, false);
    let done = with.pause();
    with.speaks(CALLER, 1_000);
    with.speaks(RADIO, 2_000);
    with.others_follow();
    with.answers(&done, Finished::Yes, false);
    let theirs = with.told(|line| line.r#final);
    assert_eq!(count(&theirs), "call 6", "of the 8 they said");
}

/// The same where a radio had spoken before the call: where theirs begins isn't known by that, so whose the words are is asked as ever.
#[test]
fn done_at_a_pause_in_a_line_that_others_began_cuts_nothing_by_itself() {
    let mut with = WithRadio::new("beside-done-in");
    with.speaks(RADIO, 3_000);
    with.calls(CALLER, 2_000);
    let asked = with.asked();
    with.room.hears(300, false);
    let done = with.told_quietly(|line| !line.since_name && line.until_us > asked.until_us);
    with.speaks(RADIO, 1_000);
    with.room.hears(300, false);
    let on = with.told_quietly(|line| !line.since_name && line.until_us > done.until_us);
    with.answers(&on, Finished::No, true);
    with.answers(&done, Finished::Yes, false);
    assert_ne!(with.turn_of(&asked.line).state, TurnState::Ended);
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
    // A line that is over is said again until somebody has it, so each look for it begins its own patience anew: the loop has a
    // limit of its own. It stood still for nine minutes once, at a high load (29 Dec).
    let since = Instant::now();
    while one.is_none() || next.is_none() {
        assert!(
            since.elapsed() < CATCHES_UP,
            "the cut line: {one:?}; the question about the second call: {next:?}"
        );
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
    with.radio_after(&[&first, &one, &two]);
}

/// Somebody is owed an answer, and a line begins. In another voice than theirs it goes on beside them, as a radio's does: the
/// answer needn't wait until it is over. In their own voice it is them, and nothing is said of one whose voice nobody knows. It is a
/// line like any again once somebody calls in it, once nobody is owed an answer, and once the voices are known better.
#[test]
fn another_voice_than_that_of_whoever_is_owed_an_answer_goes_on_beside_them() {
    use pai_msgs::VoiceNow;
    let mut with = WithRadio::new("beside-owed");
    knows_the_voices(&with.bus);
    let mut now = (with.bus)
        .publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "speak")
        .unwrap();
    let mut answers = |line: Option<&str>| {
        let said = VoiceNow {
            answers: line.map(str::to_owned),
            at_us: monotonic_us(),
            owed: line.is_some(),
            silent: false,
            heard: None,
        };
        now.publish_json(monotonic_us(), &said).unwrap();
        thread::sleep(Duration::from_millis(60));
    };
    let ends = |with: &mut WithRadio| {
        let paused = with.others_pause(Finished::Yes);
        with.room.hears(1_000, false);
        with.told_quietly(|line| line.r#final && line.line == paused.line)
    };
    let first = with.known_caller();

    // Theirs, and they go on: the answer waits, and the pause is theirs.
    answers(Some(&first.line));
    with.speaks(CALLER, 2_500);
    thread::sleep(Duration::from_millis(100));
    assert_ne!(with.turn().state, TurnState::GoesOn, "it is them");
    ends(&mut with);

    // Somebody else, who pauses early. "In the middle" was said of that pause before it was known that it isn't them, and holds it open no longer.
    answers(None);
    with.speaks(RADIO, 1_300);
    let paused = with.others_pause(Finished::No);
    thread::sleep(Duration::from_millis(100));
    answers(Some(&first.line));
    with.comes(TurnState::GoesOn);
    assert!(with.turn().began_after, "not one that was there before");
    // Said once more now, it is no different.
    with.answers(&paused, Finished::No, false);
    // The quiet goes on until it is over: with no sound at all the ear ends any line, held open or not.
    while with.room.over_in_quiet().line != paused.line {}

    // Somebody else, and nobody has asked the lamp in it.
    answers(Some(&first.line));
    with.speaks(RADIO, 1_000);
    // Not known yet.
    with.comes(TurnState::Speaking);
    with.speaks(RADIO, 1_500);
    with.comes(TurnState::GoesOn);
    // The answer is over: whoever speaks now may be asking.
    answers(None);
    with.comes(TurnState::Speaking);
    answers(Some(&first.line));
    with.comes(TurnState::GoesOn);
    // They call it: somebody waits there for an answer.
    let said_us = with.room.clock.unwrap() - 300_000;
    with.name(said_us, true);
    with.comes(TurnState::Speaking);
    // And it stays so, though the voice is another's as before.
    thread::sleep(Duration::from_millis(100));
    assert_ne!(with.turn().state, TurnState::GoesOn, "it was called");
}

/// A television speaks, and the caller calls into the same line. Where nobody parts it, it has the television's number, and whoever
/// goes on is the caller (hear-m2, 28 Dec): the answer waits for them.
#[test]
fn called_into_a_televisions_line_nobody_who_goes_on_is_another() {
    let mut with = WithRadio::new("beside-tv");
    knows_the_voices(&with.bus);
    let declared = pai_msgs::VoiceNow::declaration();
    let now = (with.bus).publisher_declared(pai_msgs::VoiceNow::TOPIC, &declared, "speak");
    with.speaks(RADIO, 2_000);
    with.calls(CALLER, 2_000);
    let first = with.room.over_in_quiet();
    let answers = pai_msgs::VoiceNow {
        answers: Some(first.line),
        at_us: monotonic_us(),
        owed: true,
        silent: false,
        heard: None,
    };
    now.unwrap().publish_json(monotonic_us(), &answers).unwrap();
    with.speaks(CALLER, 3_000);
    thread::sleep(Duration::from_millis(100));
    with.room.hears(2_000, false);
    thread::sleep(Duration::from_millis(300));
    let mut told = 0;
    while let Some(turn) = with.room.turns.recv(Duration::ZERO).unwrap() {
        told += 1;
        assert_ne!(
            turn.parse::<HearingTurn>().unwrap().state,
            TurnState::GoesOn
        );
    }
    assert!(told > 0);
}

/// The caller goes on beside a radio, and the piece has the radio's number. That their voice may be in it is told, and it is them:
/// the answer waits. The same where the radio spoke into the call, and where nobody has said who else is in it, until somebody does.
#[test]
fn a_caller_who_goes_on_beside_a_radio_is_not_taken_for_it() {
    for (name, called, then, another) in [
        ("line", (CALLER, 1_500, false), BOTH, false),
        ("call", (BOTH, 1_500, false), CALLER, false),
        ("unsaid", (CALLER, 1_500, false), NOT_SAID, false),
        ("later", (NOT_SAID, 1_500, false), CALLER, true),
        ("alone", (CALLER, 1_500, false), RADIO, true),
        // Its number is only of who spoke first in it, unless they called the lamp with their first words.
        ("long", (RADIO, 2_500, false), CALLER, false),
        ("named", (CALLER, 2_500, true), RADIO, true),
    ] {
        let mut with = WithRadio::new(&format!("both-{name}"));
        knows_the_voices(&with.bus);
        let declared = pai_msgs::VoiceNow::declaration();
        let now = (with.bus).publisher_declared(pai_msgs::VoiceNow::TOPIC, &declared, "speak");
        match called {
            (voice, ms, true) => drop(with.calls(voice, ms)),
            (voice, ms, false) => with.speaks(voice, ms),
        }
        let paused = with.others_pause(Finished::Yes);
        with.room.hears(1_000, false);
        let first = with.told_quietly(|line| line.r#final && line.line == paused.line);
        let answers = pai_msgs::VoiceNow {
            answers: Some(first.line),
            at_us: monotonic_us(),
            owed: true,
            silent: false,
            heard: None,
        };
        now.unwrap().publish_json(monotonic_us(), &answers).unwrap();
        with.speaks(then, 3_000);
        if another {
            with.comes(TurnState::GoesOn);
            // Nobody is asked whether they have finished: a second of silence ends it.
            with.room.hears(1_000, false);
            with.comes(TurnState::Ended);
            continue;
        }
        thread::sleep(Duration::from_millis(100));
        let paused = with.others_pause(Finished::Yes);
        with.room.hears(1_000, false);
        let theirs = with.told_quietly(|line| line.r#final && line.line == paused.line);
        assert!(
            theirs.sound.unwrap().voice.is_some(),
            "{name}: it was asked about"
        );
        while let Some(turn) = with.room.turns.recv(Duration::ZERO).unwrap() {
            let turn: HearingTurn = turn.parse().unwrap();
            assert_ne!(turn.state, TurnState::GoesOn, "{name}");
        }
    }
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
        with.name_told(woke_us, false);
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
        greeted: None,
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

/// Asleep and awake again: `called` since it slept, before that, or not at all. Gives when it was put to sleep, or called since.
fn wakes(name: &str, called: Option<bool>) -> (WithRadio, u64) {
    let mut with = WithRadio::new(name);
    with.room.senses.lock().unwrap().asleep = true;
    with.room.senses(false);
    thread::sleep(Duration::from_millis(100));
    // By the room's own clock, as the gate's word is, and a second into the sleep: the gate says it again and again, and an ear
    // that missed the first has it from then on.
    let now_us = monotonic_us() + 1_000_000;
    with.room.clock = Some(now_us);
    let called_us = now_us - u64::from(called == Some(false)) * 4_000_000;
    if called.is_some() {
        with.name_told(called_us, false);
        thread::sleep(Duration::from_millis(50));
    }
    // It opens once the gate has heard of the call, and not in the same moment.
    with.room.clock = Some(now_us + 300_000);
    with.room.senses(true);
    (with, called_us)
}

/// What is said right behind the hand that woke it is a line, whole: there was no half sentence (hear-m2, 28 Dec). So with a name from
/// before the sleep and then a hand. Behind its name, half a sentence is none.
#[test]
fn what_is_said_behind_the_hand_that_woke_it_is_a_line() {
    for (name, called, line) in [
        ("hand", None, true),
        ("before", Some(false), true),
        ("name", Some(true), false),
    ] {
        let (mut with, _) = wakes(&format!("behind-{name}"), called);
        let woke_us = with.room.clock.unwrap();
        with.speaks(CALLER, 1_500);
        with.room.hears(1_500, false);
        let told = with.room.lines.recv(Duration::from_secs(1)).unwrap();
        assert_eq!(told.is_some(), line, "{name}");
        if let Some(message) = told {
            let line: HearingLine = message.parse().unwrap();
            assert!(
                line.start_us.abs_diff(woke_us) <= 100_000,
                "{name}: from its beginning"
            );
        }
    }
}

/// Somebody else says one sentence behind the call, and the answer begins in it. It is over in its own silence, though the lamp sounds:
/// whoever asked and speaks into the answer has a line of their own, which stops it.
#[test]
fn one_sentence_of_another_ends_while_the_answer_sounds() {
    use pai_msgs::VoiceNow;
    let mut with = WithRadio::new("beside-one");
    knows_the_voices(&with.bus);
    let mut now = (with.bus)
        .publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "speak")
        .unwrap();
    let declared = SpeakerPlayed::declaration();
    let played = (with.bus).publisher_declared(SpeakerPlayed::TOPIC, &declared, "test");
    let first = with.known_caller();
    // Said again and again, as long as it is so.
    let mut owed = || {
        let answers = VoiceNow {
            answers: Some(first.line.clone()),
            at_us: monotonic_us(),
            owed: true,
            silent: false,
            heard: None,
        };
        now.publish_json(monotonic_us(), &answers).unwrap();
    };
    owed();
    with.speaks(RADIO, 2_500);
    with.comes(TurnState::GoesOn);
    let other = with.turn().line;
    let start_us = with.room.clock.unwrap();
    let sounds = SpeakerPlayed {
        of: Some("say-1".into()),
        from: 0,
        to: 480_000,
        start_us,
        end_us: start_us + 10_000_000,
        level: 0.5,
        coming: Vec::new(),
        ended: None,
    };
    played
        .unwrap()
        .publish_json(monotonic_us(), &sounds)
        .unwrap();
    thread::sleep(Duration::from_millis(50));
    let mut over = false;
    // The lamp sounds for ten seconds of the room's time, and the words of a line may be long in coming: a second before it is
    // silent there is still time.
    while !over && with.room.clock.unwrap() < start_us + 9_000_000 {
        owed();
        with.room.hears(20, false);
        thread::sleep(Duration::from_millis(20));
        while let Some(line) = with.room.lines.recv(Duration::ZERO).unwrap() {
            let line: HearingLine = line.parse().unwrap();
            over |= line.r#final && line.line == other;
        }
    }
    assert!(over, "it is held open through the answer");
    with.speaks(CALLER, 1_000);
    with.comes(TurnState::Speaking);
    assert_ne!(with.turn().line, other);
}

/// They had finished by those words, and speak on: "What's the weather?", and then "In Hanoi?". Nothing is cut there, and the mind is
/// asked again with the new words.
#[test]
fn a_caller_who_speaks_on_after_a_finished_sentence_is_not_cut() {
    let mut with = WithRadio::new("beside-more");
    with.speaks(RADIO, 2_000);
    with.calls(CALLER, 2_000);
    let (line, had) = with.asked_of_all(0);
    // A "hm" that no reader writes, shorter than a word, and a breath.
    with.speaks(super::in_a_room::UNREAD, 300);
    with.room.hears(300, false);
    thread::sleep(Duration::from_millis(100));
    // And they go on: the same line still, with more words.
    let more = with.told_while(CALLER, |line| {
        let said = count(line);
        assert!(!line.r#final || !said.contains("call"), "cut at {said}");
        line.since_name && line.words.as_deref().unwrap().split(' ').count() > had
    });
    assert_eq!(more.line, line);
}
