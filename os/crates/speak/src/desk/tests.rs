use super::*;
use crate::stand_in::Sound;
use pai_msgs::{AnswerEnd, Called, CalledWhy, Finished, MaySay};
use serde_json::json;

const S: u64 = 1_000_000;

fn ask(id: &str) -> Ask {
    Ask {
        id: id.to_owned(),
        cause: None,
        source: Some("mind".to_owned()),
        whose: ActFor::Own,
        asked_us: S,
        rings: false,
        warns: false,
        beside_talk: false,
        between: false,
        by_us: 5 * S,
        waits: false,
        own: false,
        answers_nobody: false,
        line: None,
        private_read: false,
        voice: None,
        gives_way: false,
        ring: None,
        speech: true,
    }
}

fn waits(id: &str) -> Ask {
    Ask {
        waits: true,
        ..ask(id)
    }
}

fn turn(state: TurnState, since_us: u64) -> HearingTurn {
    HearingTurn {
        line: "l-1".to_owned(),
        state,
        since_us,
        request: None,
        words: None,
        began_after: false,
        faint: false,
    }
}

fn line(talk: &str) -> TalkPiece {
    piece(talk, 1, "Hi there.", Some(AnswerEnd::Whole))
}

fn piece(talk: &str, n: u32, text: &str, ended: Option<AnswerEnd>) -> TalkPiece {
    TalkPiece {
        whole_so_far: false,
        unbroken: false,
        talk: talk.to_owned(),
        n,
        text: text.to_owned(),
        marks: Vec::new(),
        ended,
        why: None,
        back_at: None,
        withheld: None,
        own: None,
    }
}

/// Play ten timers through the real sentence cutter, voice queue, speaker
/// protocol and sound player. Only the voice service and the card are replaced.
/// Different sample values identify each part, including the opening fragment.
#[test]
fn a_story_break_is_between_sentences_and_loses_no_samples() {
    for due in [8, 23, 55, 76, 94, 117, 149, 171, 207, 247] {
        play_story(due, false, false);
    }
    play_story(23, true, false);
    play_story(23, false, true);
}

/// The same player, with something else than an answer sounding: news a person is owed goes on after the timer, sample
/// for sample, as a warning does, and a remark of the lamp's own ends with its sentence.
#[test]
fn what_was_set_breaks_into_news_and_ends_a_remark() {
    for due in [8, 55, 94, 171] {
        play(due, false, false, Says::News);
        play(due, false, false, Says::Remark);
        play(due, false, false, Says::Warning);
    }
}

/// "Let me look. One second.": what was found comes at the break, and the mind takes the bridge back. The find is said whole,
/// and nothing comes behind it.
#[test]
fn a_bridge_taken_back_in_its_break_says_nothing_behind_what_came() {
    for due in [8, 55, 94] {
        play(due, false, false, Says::Bridge);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Says {
    Answer,
    Bridge,
    News,
    Remark,
    Warning,
}

fn play_story(due: u64, stop: bool, unbroken: bool) {
    play(due, stop, unbroken, Says::Answer);
}

fn play(due: u64, stop: bool, unbroken: bool, says: Says) {
    use pai_msgs::SpeakerPlay;
    use pai_sound::player::Player;
    let mut desk = Desk::default();
    let mut player = Player::default();
    let text = "Once upon a winter morning the owl woke. It snowed. Then it rained. Then came spring. The end.";
    let mut story = answer("story");
    story.line.as_mut().unwrap().answers =
        matches!(says, Says::Answer | Says::Bridge).then(|| "l-1".into());
    story.answers_nobody = !matches!(says, Says::Answer | Says::Bridge);
    story.own = matches!(says, Says::Remark | Says::Warning);
    story.warns = says == Says::Warning;
    story.between = says == Says::News;
    let mut words = piece("story", 1, text, Some(AnswerEnd::Whole));
    words.unbroken = unbroken;
    desk.ask(story, words).unwrap();
    let mut expected = Vec::new();
    let mut breaks = Vec::new();
    let words = desk.words("story").unwrap();
    while let Some((n, _)) = words.to_ask() {
        let samples = vec![(n + 1) as i16; 20_071 + n * 61];
        words.sound(n, &samples);
        words.sounded(n);
        expected.extend(samples);
        // Every piece is a whole sentence: a break may follow each.
        breaks.push(expected.len());
    }
    let mut heard = Vec::new();
    let mut ends = Vec::new();
    let mut order = Vec::new();
    let mut first = None;
    for tick in 0..900 {
        let now = S + tick * 10_000;
        if tick == due {
            let mut timer = answer("timer");
            timer.asked_us = now;
            timer.by_us = now + 8 * S;
            timer.answers_nobody = true;
            timer.rings = true;
            timer.between = true;
            timer.whose = ActFor::Person;
            desk.ask(timer, line("timer")).unwrap();
            let call = desk.words("timer").unwrap();
            let (n, _) = call.to_ask().unwrap();
            call.sound(n, &[99; 2401]);
            call.sounded(n);
        }
        if says == Says::Bridge && first.is_some_and(|started| tick == started + 2) {
            assert!(desk.cancel("story"));
        }
        if stop && first.is_some_and(|started| tick == started + 2) {
            desk.stop(&GateStop {
                id: "stop".into(),
                by: StopBy::Said,
                at_us: now,
                said_us: Some(now),
            });
        }
        if let Some(talk) = desk.sounding() {
            while let Some(block) = talk.way.due() {
                let payload = block.header.block(&block.samples).unwrap();
                let (play, samples) = SpeakerPlay::split(&payload).unwrap();
                let samples = samples
                    .chunks_exact(2)
                    .map(|s| i16::from_le_bytes([s[0], s[1]]))
                    .collect();
                player.take(play, samples);
                talk.way.taken(block);
            }
        }
        let mut block = [0; 240];
        player.fill(&mut block);
        player.given(block.len(), now);
        if block.contains(&99) {
            first.get_or_insert(tick);
        }
        heard.extend(block.into_iter().filter(|v| *v != 0));
        for played in player.sounded(0, now + 10_000) {
            desk.played(&played);
        }
        for event in desk.tell(now) {
            match event {
                Tell::Begun { ask, .. } => order.push(ask.id),
                Tell::Over(end) => {
                    let there = matches!(says, Says::Remark | Says::Bridge);
                    let cut = stop || there && end.ask.id == "story";
                    assert_eq!(
                        end.outcome,
                        if cut { Went::Cut } else { Went::Did },
                        "{end:?}"
                    );
                    ends.push(end.ask.id);
                }
                _ => {}
            }
        }
        if ends.len() == 2 {
            break;
        }
    }
    assert_eq!(order, ["story", "timer"]);
    if unbroken {
        assert_eq!(ends, ["story", "timer"]);
        expected.extend([99; 2401]);
        assert!(
            heard == expected,
            "the timer split an answer that must stay whole"
        );
        return;
    }
    if matches!(says, Says::Remark | Says::Bridge) {
        // The end of one taken back is told once what sounds in its break is over.
        let taken_back = says == Says::Bridge;
        let in_order = if taken_back {
            ["timer", "story"]
        } else {
            ["story", "timer"]
        };
        assert_eq!(ends, in_order);
        let at = heard.iter().position(|v| *v == 99).unwrap();
        assert!(breaks.contains(&at) && heard[..at] == expected[..at]);
        assert!(heard[at..] == [99; 2401]);
        return;
    }
    assert_eq!(ends, ["timer", "story"]);
    let at = heard.iter().position(|v| *v == 99).unwrap();
    assert!(
        breaks.contains(&at) && at < expected.len(),
        "{at} {breaks:?}"
    );
    if stop {
        assert!(heard[at..].iter().all(|sample| *sample == 99));
        return;
    }
    expected.splice(at..at, std::iter::repeat_n(99, 2401));
    assert!(heard == expected, "a sample was lost or repeated at {due}");
    let ms = (first.unwrap() - due) * 10;
    assert!(ms <= 5000);
    println!(
        "story due {} ms, first sound +{ms} ms, story resumed at sample {at}",
        due * 10
    );
}

/// The desk with a service that answers at once and a speaker that plays a step of 20 ms at a time.
struct Room {
    desk: Desk,
    speaker: Sound,
    now: u64,
    /// The asks that began and those that ended, in order, as `id: how why by`.
    told: Vec<String>,
}

impl Room {
    fn new() -> Self {
        Self {
            desk: Desk::default(),
            speaker: Sound::default(),
            now: 2 * S,
            told: Vec::new(),
        }
    }

    fn step(&mut self) {
        self.now += 20_000;
        let mut told = Vec::new();
        self.desk.rings_out();
        if let Some(talk) = self.desk.sounding() {
            while let Some((nth, words)) = talk.to_ask() {
                talk.sound(nth, &vec![9; words.len() * 1_600]);
                talk.sounded(nth);
            }
            let mut last = None;
            while let Some(block) = talk.way.due().filter(|due| Some(due) != last.as_ref()) {
                told.extend(self.speaker.comes(&block));
                talk.way.taken(block.clone());
                last = Some(block);
            }
        }
        told.extend(self.speaker.plays());
        for mut played in told {
            (played.start_us, played.end_us) =
                (played.start_us + self.now, played.end_us + self.now);
            self.desk.played(&played);
        }
        for tell in self.desk.tell(self.now) {
            self.told.push(match tell {
                Tell::Begun { ask, .. } => format!("{}: begun", ask.id),
                Tell::Phrase { of, mark, .. } => format!("{of}: {mark}"),
                Tell::Over(end) => format!(
                    "{}: {:?} {} {} {}",
                    end.ask.id,
                    end.outcome,
                    end.why.unwrap_or("-"),
                    end.by.unwrap_or("-".to_owned()),
                    end.heard
                ),
                // What it says is the talk's own test.
                Tell::Saying(_) => continue,
            });
        }
    }

    /// How many samples were heard.
    fn heard(&self) -> u64 {
        self.speaker.heard()
    }

    fn steps(&mut self, n: usize) -> &[String] {
        (0..n).for_each(|_| self.step());
        &self.told
    }
}

#[test]
fn one_sounds_at_a_time_and_each_ends_once() {
    let mut room = Room::new();
    room.desk.ask(ask("a"), line("t-a")).unwrap();
    // The same call again is the same ask.
    room.desk.ask(ask("a"), line("t-a")).unwrap();
    assert_eq!(room.desk.ask(ask("b"), line("t-b")), Err("busy"));
    room.desk.ask(waits("c"), line("t-c")).unwrap();
    assert_eq!(
        room.steps(200),
        ["a: begun", "a: Did - - 8", "c: begun", "c: Did - - 8"]
    );
    assert_eq!(room.desk.sounds(), None);
    assert_eq!(room.desk.more(piece("t-a", 2, "x", None)), Err("cut"));
}

/// Somebody is answered though a line of another program sounds just then, and before the lines
/// that wait to be said to nobody in particular.
#[test]
fn an_answer_waits_for_the_line_that_sounds_and_goes_before_the_others() {
    let mut room = Room::new();
    room.desk.ask(ask("app"), line("t-app")).unwrap();
    room.desk.ask(waits("timer"), line("t-timer")).unwrap();
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    room.desk.ask(answer("b"), line("t-b")).unwrap();
    let begun: Vec<_> = (room.steps(400).iter())
        .filter_map(|told| told.strip_suffix(": begun"))
        .collect();
    assert_eq!(begun, ["app", "a", "b", "timer"]);
    // While its sound is still to come, nothing slips in before it either.
    let mut room = Room::new();
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    let sound = Ask {
        gives_way: true,
        ring: None,
        ..ask("purr")
    };
    for other in [ask("app"), sound] {
        assert_eq!(room.desk.ask(other, line("t-o")), Err("busy"));
    }
}

#[test]
fn an_end_names_who_ended_it_and_what_was_heard() {
    let long = "One two three four five six seven eight nine ten.";
    let stop = |said_us| GateStop {
        id: "l-1".to_owned(),
        by: StopBy::Said,
        at_us: 3 * S,
        said_us: Some(said_us),
    };
    let all = GateHold {
        scopes: vec!["speak".to_owned()],
        why: None,
        word_us: None,
        told_to_wait: None,
    };
    type End = Box<dyn Fn(&mut Desk)>;
    let ends: [(End, &str); 5] = [
        (
            Box::new(move |desk| desk.stop(&stop(2 * S))),
            "stopped person",
        ),
        (
            Box::new(|desk| {
                desk.talks(of_line("l-2", TurnState::Speaking, None));
                desk.talks(of_line("l-2", TurnState::Ended, Some(true)));
                desk.judged(&verdict("l-2", true));
            }),
            "user_interrupted person",
        ),
        (
            Box::new(move |desk| desk.hold(Some(all.clone()))),
            "held pai-gate",
        ),
        (Box::new(|desk| assert!(desk.cancel("a"))), "cancelled mind"),
        // A stop said before it was asked isn't for it.
        (Box::new(move |desk| desk.stop(&stop(S / 2))), ""),
    ];
    for (end, by) in ends {
        let mut room = Room::new();
        room.desk
            .ask(ask("a"), piece("t", 1, long, Some(AnswerEnd::Whole)))
            .unwrap();
        room.steps(60);
        end(&mut room.desk);
        // Ended already: who came first stands.
        room.desk.cancel("a");
        room.steps(400);
        let expected = if by.is_empty() {
            "a: Cut cancelled mind ".to_owned()
        } else {
            format!("a: Cut {by} ")
        };
        let last = room.told.last().unwrap();
        assert!(last.starts_with(&expected), "{by}: {:?}", room.told);
        assert_eq!(room.told.len(), 2);
        let heard: usize = last.rsplit(' ').next().unwrap().parse().unwrap();
        assert!((3..20).contains(&heard), "{heard}");
    }
}

#[test]
fn a_hold_keeps_the_lamps_own_and_never_a_persons() {
    let mut room = Room::new();
    let hold = |scope: &str| {
        Some(GateHold {
            scopes: vec![scope.to_owned()],
            why: None,
            word_us: None,
            told_to_wait: None,
        })
    };
    room.desk.hold(hold("move"));
    room.desk.ask(waits("a"), line("t-a")).unwrap();
    room.desk.hold(hold("all"));
    assert_eq!(room.desk.ask(waits("b"), line("t-b")), Err("held"));
    let persons = Ask {
        whose: ActFor::Person,
        ..waits("c")
    };
    room.desk.ask(persons, line("t-c")).unwrap();
    assert_eq!(
        room.steps(100),
        ["a: Dropped held pai-gate 0", "c: begun", "c: Did - - 8"]
    );
    room.desk.hold(None);
    room.desk.ask(ask("d"), line("t-d")).unwrap();
}

/// Where nothing may be said, what waits its turn or its sound stays silent. What sounds ends if a person asked for quiet,
/// and goes on in a fault. Once all may be said the next one is.
#[test]
fn where_nothing_may_be_said_nothing_begins_and_a_mute_ends_what_sounds() {
    for (muted, ends) in [
        (true, ["a: Cut shut person 0", "b: Dropped shut person 0"]),
        (false, ["b: Dropped shut pai-gate 0", "a: Did - - 8"]),
    ] {
        let mut room = Room::new();
        room.desk.ask(ask("a"), line("t-a")).unwrap();
        room.steps(4);
        room.desk.ask(waits("b"), line("t-b")).unwrap();
        room.desk.may_say(GateMaySay {
            may: MaySay::Nothing,
            ends_before_us: muted.then_some(S + 1),
        });
        assert_eq!(room.steps(100), ["a: begun", ends[0], ends[1]]);
        // Asked after the gate said it, and the gate says it no second time.
        let after = Ask {
            asked_us: S + 2,
            ..ask("n")
        };
        room.desk.ask(after, line("t-n")).unwrap();
        let by = if muted { "person" } else { "pai-gate" };
        assert_eq!(room.steps(100)[3..], [format!("n: Dropped shut {by} 0")]);
        room.desk.may_say(GateMaySay::of(MaySay::All));
        room.desk.ask(ask("c"), line("t-c")).unwrap();
        assert_eq!(room.steps(100)[4..], ["c: begun", "c: Did - - 8"]);
    }
}

/// Put to sleep, a lamp ends its story, says nothing of its own, and still rings when they asked it to.
#[test]
fn a_sleeping_lamp_says_only_what_was_set_to_sound() {
    let asleep = GateMaySay {
        may: MaySay::Set,
        ends_before_us: Some(S + 1),
    };
    let mut room = Room::new();
    room.desk.ask(ask("a"), line("t-a")).unwrap();
    room.steps(4);
    room.desk.may_say(asleep.clone());
    assert_eq!(room.steps(20), ["a: begun", "a: Cut shut person 0"]);
    let later = |id: &str, rings: bool| Ask {
        asked_us: S + 2,
        rings,
        ..ask(id)
    };
    room.desk.ask(later("b", false), line("t-b")).unwrap();
    room.desk.may_say(asleep.clone());
    assert_eq!(room.steps(20)[2..], ["b: Dropped shut person 0"]);
    room.desk.ask(later("c", true), line("t-c")).unwrap();
    room.desk.may_say(asleep.clone());
    assert_eq!(room.steps(100)[3..], ["c: begun", "c: Did - - 8"]);
}

/// One that waits, and one whose words never come, are over once their time is.
#[test]
fn an_ask_not_heard_by_its_time_is_over() {
    let mut room = Room::new();
    let written = |text| piece("t-a", 1, text, None);
    room.desk
        .ask(ask("a"), written("One two three four. "))
        .unwrap();
    room.desk.ask(waits("b"), line("t-b")).unwrap();
    room.steps(200);
    assert_eq!(room.told, ["a: begun", "b: Dropped expired - 0"]);
    room.desk
        .more(piece("t-a", 2, "", Some(AnswerEnd::Failed)))
        .unwrap();
    assert_eq!(room.steps(20).last().unwrap(), "a: Failed unavailable - 16");
    let mut silent = Room::new();
    silent.desk.ask(ask("a"), written("One")).unwrap();
    assert_eq!(silent.steps(200), ["a: Dropped expired - 0"]);
}

/// Nobody plays it: it is over, and the next begins.
#[test]
fn a_speaker_that_is_gone_ends_the_ask_and_not_the_desk() {
    let mut room = Room::new();
    room.desk.ask(ask("a"), line("t-a")).unwrap();
    room.desk.sounding().unwrap().way.nobody();
    room.desk.ask(waits("b"), line("t-b")).unwrap();
    assert_eq!(
        room.steps(60),
        ["a: Failed unavailable - 0", "b: begun", "b: Did - - 8"]
    );
}

/// The way out for a sound of an act's own: whatever is said to somebody goes first.
#[test]
fn an_acts_sound_gives_way_to_words_and_words_to_no_sound() {
    let sound = |id: &str| Ask {
        gives_way: true,
        ring: None,
        ..ask(id)
    };
    let mut room = Room::new();
    room.desk.ask(sound("purr"), line("t1")).unwrap();
    assert_eq!(room.steps(3), ["purr: begun"]);
    assert_eq!(room.desk.ask(sound("mew"), line("t2")), Err("busy"));
    room.desk.ask(ask("answer"), line("t3")).unwrap();
    assert_eq!(room.desk.ask(sound("mew"), line("t4")), Err("busy"));
    assert_eq!(
        room.steps(200),
        [
            "purr: begun",
            "purr: Cut outranked mind 0",
            "answer: begun",
            "answer: Did - - 8"
        ]
    );
}

/// An answer of no words: it is over at once, also while the lamp is held quiet, and sends the
/// speaker nothing.
#[test]
fn silence_as_an_answer_is_held_by_nothing() {
    let mut room = Room::new();
    room.desk.hold(Some(GateHold {
        scopes: vec!["all".to_owned()],
        why: None,
        word_us: None,
        told_to_wait: None,
    }));
    assert_eq!(room.desk.ask(ask("words"), line("t1")), Err("held"));
    let nothing = piece("t2", 1, "", Some(AnswerEnd::Whole));
    room.desk.ask(ask("quiet"), nothing).unwrap();
    assert_eq!(room.steps(1), ["quiet: Did - - 0"]);
}

fn of_line(line: &str, state: TurnState, words: Option<bool>) -> Option<HearingTurn> {
    Some(HearingTurn {
        line: line.to_owned(),
        words,
        ..turn(state, S)
    })
}

fn so_far(line: &str, to_others: Option<bool>) -> CallPause {
    CallPause {
        line: line.to_owned(),
        until_us: S,
        finished: Finished::NotKnown,
        theirs: None,
        to_others,
        others_follow: false,
        leaves: None,
        at_us: S,
    }
}

fn verdict(line: &str, open: bool) -> CallVerdict {
    CallVerdict {
        line: line.to_owned(),
        called: Called {
            open,
            why: open.then_some(CalledWhy::Name),
        },
        score: None,
        waited_ms: 0,
        at_us: S,
        kind: None,
        settled: true,
        over: Vec::new(),
        stop_sound: false,
        ended_us: None,
        said_to: None,
        name_confirmed: false,
        seems_for_it: false,
        name_read: false,
        again: None,
        care: false,
    }
}

/// The mind's answer to `l-1`.
fn answer(id: &str) -> Ask {
    let line = json!({"text": "", "by": "lamp", "source": "reply"});
    Ask {
        cause: Some("l-1".to_owned()),
        line: Some(serde_json::from_value(line).unwrap()),
        ..waits(id)
    }
}

/// While somebody begins over its words, and until it is known what that was, the lamp says nothing.
/// What was for the lamp ends its words; a noise, or what was said to somebody else, doesn't.
#[test]
fn whoever_talks_over_it_is_let_talk_and_only_the_lamps_line_ends_it() {
    for (words, for_it) in [(false, false), (true, false), (true, true)] {
        let mut room = Room::new();
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        assert_eq!(room.steps(4), ["a: begun"]);
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(20);
        let heard = room.heard();
        // They pause, are done, and their words are read.
        for (state, words) in [
            (TurnState::Pausing, None),
            (TurnState::Ended, None),
            (TurnState::Ended, Some(words)),
        ] {
            assert_eq!(room.steps(100), ["a: begun"]);
            assert_eq!(room.heard(), heard, "{state:?}");
            room.desk.talks(of_line("l-2", state, words));
        }
        if words {
            assert_eq!(room.steps(100), ["a: begun"]);
            assert_eq!(room.heard(), heard);
            room.desk.judged(&verdict("l-2", for_it));
        }
        let told = room.steps(100);
        if for_it {
            assert_eq!(told, ["a: begun", "a: Cut user_interrupted person 2"]);
        } else {
            assert_eq!(told, ["a: begun", "a: Did - - 8"]);
            // After a noise it goes on where it stopped. After somebody's words it begins its sentence once more.
            let again = if words { heard } else { 0 };
            assert_eq!(room.heard(), 9 * 1_600 + again);
        }
    }
}

/// Nobody waits for the rest of a remark of the lamp's own: with somebody's words its moment is over, whoever they were for.
/// After a noise it goes on, and so does news somebody waits for, a warning, and what rings. Each as `pai-mind` asks for it.
#[test]
fn a_remark_that_somebody_talks_into_is_over() {
    let remark = json!({"priority": "skill"});
    let news = json!({"priority": "person"});
    for (claim, more, words, over) in [
        (&remark, "", true, true),
        (&remark, "", false, false),
        (&news, "", true, false),
        (&remark, "rings", true, false),
        // "Careful, the cup!"
        (&remark, "warns", true, false),
    ] {
        let mut claim = claim.clone();
        (claim["source"], claim["until_us"]) = (json!("pai-mind"), json!(10 * S));
        claim["clock_id"] = json!(pai_bus::kernel_boot_id().unwrap_or("here"));
        let mut body = json!({"skill": "mind", "text": "Oh, rain.", "exact": true, "answers": false,
            "expires_in_ms": 60_000, "start_before_us": 5 * S, "cause": "d-1", "claim": claim});
        if !more.is_empty() {
            body[more] = json!(true);
        }
        let read = crate::door::of(&body, "pai-mind.service", "r", 2 * S);
        let Ok(crate::door::Read::First(asked, _)) = read else {
            panic!("not taken: {read:?}");
        };
        let mut room = Room::new();
        room.desk.ask(*asked, line("t-r")).unwrap();
        assert_eq!(room.steps(4), ["r: begun"]);
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        assert_eq!(room.steps(20), ["r: begun"]);
        // Its first word is told while they still speak.
        room.desk
            .talks(of_line("l-2", TurnState::Pausing, Some(words)));
        let heard = room.heard();
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(words)));
        room.desk.judged(&verdict("l-2", false));
        let told = room.steps(100).last().unwrap().clone();
        if over {
            assert_eq!(told, "r: Cut user_interrupted person 2");
            assert_eq!(room.heard(), heard);
        } else {
            assert_eq!(told, "r: Did - - 8", "{body}");
        }
    }
}

/// Its second half is an ask of its own, there already while the first sounds. With the first it is over: it would come by
/// itself once it is quiet, and nobody knows what it belongs to. A warning's comes.
#[test]
fn the_second_half_of_a_remark_ends_with_the_first() {
    for warns in [false, true] {
        let half = |id: &str| Ask {
            cause: Some("d-1".into()),
            own: true,
            whose: ActFor::Owed,
            waits: true,
            warns,
            ..ask(id)
        };
        let mut room = Room::new();
        room.desk.ask(half("d-1-s1"), line("t-1")).unwrap();
        room.desk.ask(half("d-1-s2"), line("t-2")).unwrap();
        assert_eq!(room.steps(4), ["d-1-s1: begun"]);
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(20);
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-2", false));
        let told = room.steps(200).to_vec();
        let ends: Vec<_> = told
            .iter()
            .filter(|told| !told.ends_with("begun"))
            .collect();
        if warns {
            assert_eq!(ends, ["d-1-s1: Did - - 8", "d-1-s2: Did - - 8"]);
        } else {
            assert_eq!(told[0], "d-1-s1: begun");
            assert!(
                ends[0].starts_with("d-1-s1: Cut user_interrupted person"),
                "{told:?}"
            );
            assert_eq!(ends[1], "d-1-s2: Dropped user_interrupted person 0");
            assert_eq!(told.len(), 3, "{told:?}");
        }
    }
}

/// A remark may come in two asks, its first clause and the rest. Talked into, the rest isn't said either, whether it waits
/// already, comes only afterwards, or the first part was just over. The next remark is another one. After a noise it is said.
#[test]
fn the_rest_of_a_remark_is_over_with_it() {
    let part = |id: &str, cause: &str| Ask {
        own: true,
        cause: Some(cause.to_owned()),
        ..minds(id)
    };
    let speaks = |room: &mut Room, words| {
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(10);
        room.desk
            .talks(of_line("l-2", TurnState::Pausing, Some(words)));
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(words)));
        room.desk.judged(&verdict("l-2", false));
    };
    for (waits_already, first_is_over, words) in [
        (true, false, true),
        (false, false, true),
        (true, true, true),
        (false, true, true),
        (true, false, false),
    ] {
        let mut room = Room::new();
        room.desk.ask(part("s1", "d-7"), line("t-1")).unwrap();
        let rest = Ask {
            waits: true,
            by_us: 600 * S,
            ..part("s2", "d-7")
        };
        room.steps(if first_is_over { 200 } else { 4 });
        if waits_already {
            // Asked while the first part sounds, or as it has just ended.
            room.desk.ask(rest.clone(), line("t-2")).unwrap();
        }
        speaks(&mut room, words);
        if !waits_already {
            assert_eq!(room.desk.ask(rest, line("t-2")), Err("cut"));
        }
        let told = room.steps(300).to_vec();
        let what = format!("{waits_already} {first_is_over} {words}: {told:?}");
        assert_eq!(told.contains(&"s2: begun".to_owned()), !words, "{what}");
        room.desk.ask(part("n1", "d-8"), line("t-3")).unwrap();
        let next = room.steps(300).to_vec();
        assert!(next.contains(&"n1: Did - - 8".to_owned()), "{next:?}");
    }
}

/// Somebody calls by name in the middle of a long line. As it is parted, what came along is the newest line, in a voice that
/// was there already. The old answer doesn't go on over a call nobody has judged yet (the lamp, 27 Dec, 17:19:47).
#[test]
fn an_answer_stands_still_until_a_call_in_a_parted_line_is_judged() {
    let early = |line: &str, open| CallVerdict {
        settled: false,
        ..verdict(line, open)
    };
    for for_it in [true, false] {
        let mut room = Room::new();
        room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
        assert_eq!(room.steps(4), ["a: begun"]);
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(20);
        let heard = room.heard();
        let still = |room: &mut Room, what: &str| {
            room.steps(20);
            assert_eq!(room.heard(), heard, "{what}");
        };
        room.desk.judged(&early("l-2", true));
        still(&mut room, "the name was heard");
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        for one in ["l-3", "l-4"] {
            room.desk.talks(of_line(one, TurnState::GoesOn, Some(true)));
        }
        still(&mut room, "parted");
        // Its first part stands as called for 36 ms, and isn't any more.
        room.desk.judged(&early("l-3", true));
        room.desk.judged(&early("l-3", false));
        still(&mut room, "the first part wasn't it");
        room.desk.judged(&early("l-4", true));
        still(&mut room, "the part with the call");
        room.desk.judged(&verdict("l-2", false));
        still(&mut room, "the part before the call was for another");
        room.desk.judged(&verdict("l-3", false));
        still(&mut room, "and so was the first part");
        room.desk.judged(&verdict("l-4", for_it));
        let told = room.steps(200).last().unwrap().clone();
        if for_it {
            assert_eq!(told, "a: Cut user_interrupted person 2");
            assert_eq!(room.heard(), heard);
        } else {
            assert_eq!(told, "a: Did - - 8");
        }
    }
}

/// The settled word on a call never comes here: it was lost on the way, and it was nobody's call. What somebody is owed goes
/// on with the next line at the latest, begun or not (the laptop team on #13006, 27 Dec).
#[test]
fn a_call_whose_settled_word_is_lost_holds_up_to_the_next_line() {
    for (timer, begun) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut room = Room::new();
        let ask = Ask {
            answers_nobody: timer,
            between: timer,
            by_us: 600 * S,
            ..for_somebody("owed")
        };
        if begun {
            room.desk.ask(ask.clone(), line("t-1")).unwrap();
            room.steps(4);
        }
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(5);
        room.desk.judged(&CallVerdict {
            settled: false,
            ..verdict("l-2", true)
        });
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        room.steps(5);
        if !begun {
            room.desk.ask(ask, line("t-1")).unwrap();
        }
        room.desk.talks(of_line("l-3", TurnState::Speaking, None));
        room.steps(5);
        room.desk
            .talks(of_line("l-3", TurnState::Ended, Some(true)));
        // The bus says that one was missed before this one.
        room.desk.missed_a_verdict();
        room.desk.judged(&verdict("l-3", false));
        let told = room.steps(600).join(", ");
        assert!(told.contains("owed: Did"), "{timer} {begun}: {told}");
    }
}

/// A timer that comes due within a remark ends it after the sentence, and its second half goes with it, though that waits
/// already. A warning goes on after the timer, both halves of it.
#[test]
fn a_timer_ends_both_halves_of_a_remark() {
    for warns in [false, true] {
        let mut room = Room::new();
        let half = |id: &str| Ask {
            own: true,
            warns,
            cause: Some("d-7".to_owned()),
            waits: true,
            by_us: 600 * S,
            ..minds(id)
        };
        let words = "It rains now. The window is open.";
        let first = piece("t-1", 1, words, Some(AnswerEnd::Whole));
        room.desk.ask(half("s1"), first).unwrap();
        room.steps(4);
        room.desk.ask(half("s2"), line("t-2")).unwrap();
        let timer = Ask {
            answers_nobody: true,
            rings: true,
            between: true,
            cause: None,
            by_us: 600 * S,
            ..for_somebody("timer")
        };
        room.desk.ask(timer, line("t-3")).unwrap();
        let call = room.desk.words("timer").unwrap();
        let (n, _) = call.to_ask().unwrap();
        call.sound(n, &[9; 2_401]);
        call.sounded(n);
        let told = room.steps(600).join(", ");
        let begun = |id: &str| told.contains(&format!("{id}: begun"));
        assert!(begun("timer") && told.contains("timer: Did"), "{told}");
        assert_eq!(told.contains("s1: Cut outranked"), !warns, "{told}");
        assert_eq!(begun("s2"), warns, "{told}");
    }
}

/// Three sentences through the real speaker, and somebody speaks for a while from `at` on, where so many samples have been
/// heard. Gives what was heard, where the words were told to lie, and how many characters were heard as they paused, as the
/// sentence had begun again, and in the end.
fn spoken_over(at: &[usize], words: bool) -> (Vec<i16>, Vec<VoiceSaying>, Vec<u32>) {
    use pai_msgs::SpeakerPlay;
    use pai_sound::player::Player;
    let (mut desk, mut player) = (Desk::default(), Player::default());
    let text = "The owl woke. Up late. It snowed all night. The end.";
    let told = piece("t-a", 1, text, Some(AnswerEnd::Whole));
    desk.ask(answer("a"), told).unwrap();
    let talk = desk.words("a").unwrap();
    while let Some((n, _)) = talk.to_ask() {
        talk.sound(n, &vec![n as i16 + 1; 20_000]);
        talk.sounded(n);
    }
    let (mut heard, mut lies, mut characters) = (Vec::new(), Vec::new(), Vec::new());
    let (mut breaks, mut until) = (at.iter().peekable(), None);
    for tick in 0..3_000 {
        let now = S + tick * 10_000;
        if breaks.next_if(|at| heard.len() >= **at).is_some() {
            let line = format!("l-{}", tick + 2);
            desk.talks(of_line(&line, TurnState::Speaking, None));
            until = Some((tick + 100, line));
        }
        if let Some((_, line)) = until.take_if(|(until, _)| *until == tick) {
            characters.push(desk.words("a").unwrap().characters_heard());
            desk.talks(of_line(&line, TurnState::Ended, Some(words)));
            desk.judged(&verdict(&line, false));
        }
        if let Some(talk) = desk.sounding() {
            while let Some(block) = talk.way.due() {
                let payload = block.header.block(&block.samples).unwrap();
                let (play, samples) = SpeakerPlay::split(&payload).unwrap();
                let samples = samples.chunks_exact(2);
                let samples = samples.map(|s| i16::from_le_bytes([s[0], s[1]]));
                player.take(play, samples.collect());
                talk.way.taken(block);
            }
        }
        let mut block = [0; 240];
        player.fill(&mut block);
        player.given(block.len(), now);
        heard.extend(block.into_iter().filter(|v| *v != 0));
        for played in player.sounded(0, now + 10_000) {
            desk.played(&played);
        }
        for event in desk.tell(now) {
            match event {
                Tell::Saying(one) => lies.push(one),
                Tell::Over(end) => {
                    assert_eq!(end.outcome, Went::Did, "{end:?}");
                    characters.push(end.heard);
                    return (heard, lies, characters);
                }
                _ => {}
            }
        }
    }
    panic!("it never ended");
}

/// The place in the words of the part that was first told to begin at sample `from`.
fn at_of(lies: &[VoiceSaying], from: usize) -> u32 {
    lies.iter().find(|one| one.from == from as u64).unwrap().at
}

/// Somebody says something to somebody else over the lamp's words: it stops, and begins the broken sentence once more, not the
/// ones before. A cough, or a break between two sentences, has nothing said twice.
#[test]
fn a_sentence_broken_by_words_is_begun_once_more() {
    // Four parts, each a sentence: a sentence is begun again from its own start.
    let whole: Vec<i16> = (1..=4).flat_map(|n| [n; 20_000]).collect();
    let letters = 42;
    let (cough, _, _) = spoken_over(&[50_000], false);
    assert!(cough == whole, "after a cough nothing is lost or repeated");
    for (at, begins) in [
        (10_000, 0),
        (30_000, 20_000),
        (50_000, 40_000),
        (70_000, 60_000),
    ] {
        let (heard, lies, characters) = spoken_over(&[at], true);
        let again = heard.len() - whole.len();
        let stopped = begins + again;
        // What was in the speaker's hand still sounded.
        assert!((at..at + 5_000).contains(&stopped), "{at}: {stopped}");
        let expected = [&whole[..stopped], &whole[begins..]].concat();
        assert!(heard == expected, "{at}: a sample was lost or repeated");
        assert_eq!(characters[1], letters);
        // Whoever knows its words by their place finds each where it sounds now.
        for part in (0..4).map(|part| part * 20_000) {
            let of_it =
                |lies: &VoiceSaying, from| lies.from == from && lies.to == Some(from + 20_000);
            let now = part + if part >= begins { again } else { 0 };
            assert!(lies.iter().any(|one| of_it(one, part as u64)));
            let newest = lies
                .iter()
                .rfind(|one| one.to.is_some() && one.at == at_of(&lies, part));
            assert!(
                newest.is_some_and(|one| of_it(one, now as u64)),
                "{at}: {lies:?}"
            );
        }
    }
    // Twice in the same sentence, and once more while it is said again: it is begun again once, and then it goes on.
    let (heard, _, characters) = spoken_over(&[55_000, 62_000, 69_000], true);
    let second = heard.len() - whole.len();
    assert!((15_000..20_000).contains(&second), "{second}");
    let expected = [&whole[..40_000 + second], &whole[40_000..]].concat();
    assert!(heard == expected, "a sample was lost or repeated");
    assert!(characters.is_sorted(), "{characters:?}");
    assert_eq!(characters.last(), Some(&letters));
}

/// An answer to the first half of what somebody says doesn't begin while they say the second, nor
/// before it is known whom that was for. If it was for the lamp it is never said: the mind answers
/// both. In a pause of the line it answers it begins.
#[test]
fn an_answer_lets_whoever_goes_on_finish() {
    for for_it in [false, true] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        // The verdict of the line it answers says nothing of the one that is open.
        room.desk.judged(&verdict("l-1", true));
        assert!(room.steps(10).is_empty());
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        assert!(room.steps(10).is_empty());
        room.desk.judged(&verdict("l-2", for_it));
        let told = room.steps(80);
        if for_it {
            assert_eq!(told, ["a: Dropped user_interrupted person 0"]);
        } else {
            assert_eq!(told, ["a: begun", "a: Did - - 8"]);
        }
    }
    let mut room = Room::new();
    room.desk.talks(of_line("l-1", TurnState::Pausing, None));
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    assert_eq!(room.steps(3), ["a: begun"]);
}

/// The answer to a person's line, as the door knows it.
fn for_somebody(id: &str) -> Ask {
    Ask {
        whose: ActFor::Person,
        ..answer(id)
    }
}

/// Beside a radio somebody always speaks. Whoever asked is answered all the same, from the first word to the last, also
/// in the radio's pauses and as its line ends.
#[test]
fn an_answer_does_not_wait_for_a_voice_that_was_there_already() {
    let mut room = Room::new();
    room.desk
        .talks(of_line("l-1", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-1", true));
    room.desk.talks(of_line("l-2", TurnState::GoesOn, None));
    room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
    assert_eq!(room.steps(4), ["a: begun"]);
    // The radio's line ends, its words are not read yet, and none of that stops the answer.
    room.desk.talks(of_line("l-2", TurnState::Ended, None));
    assert_eq!(room.steps(80), ["a: begun", "a: Did - - 8"]);
    assert_eq!(room.heard(), 9 * 1_600);
}

/// Somebody begins right behind the call, and may be the caller who goes on: the answer waits. Once the ears know that it is
/// another's voice (`goes_on`, also in the middle of a line), it waits no longer, for that line and for the ones that voice says
/// next, read and judged or not. Said to the lamp, such a line ends the answer as any does, and called by name in it, the lamp
/// stands still until that is settled.
#[test]
fn an_answer_waits_no_longer_once_the_voice_behind_the_call_is_anothers() {
    for (for_it, by_name) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut room = Room::new();
        room.desk
            .talks(of_line("l-1", TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-1", true));
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
        assert!(room.steps(10).is_empty(), "it may be the caller");
        room.desk.talks(of_line("l-2", TurnState::GoesOn, None));
        assert_eq!(room.steps(4), ["a: begun"]);
        room.desk.talks(of_line("l-2", TurnState::Ended, None));
        room.desk.talks(of_line("l-3", TurnState::GoesOn, None));
        let heard = room.heard();
        room.steps(4);
        assert!(room.heard() > heard, "the first of its lines isn't judged");
        if by_name {
            room.desk.judged(&CallVerdict {
                settled: false,
                ..verdict("l-3", true)
            });
            room.steps(10);
            let heard = room.heard();
            room.steps(10);
            assert_eq!(room.heard(), heard, "it was called");
        }
        room.desk
            .talks(of_line("l-3", TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-3", for_it));
        let told = room.steps(80);
        if for_it {
            assert!(
                told[1].starts_with("a: Cut user_interrupted person "),
                "{told:?}"
            );
        } else {
            assert_eq!(told, ["a: begun", "a: Did - - 8"]);
        }
    }
}

/// Somebody calls it by name in the middle of a talk of others, over its words. Their line is parted in one instant: what came
/// before the call, the call, and the rest, a voice that was there already. The call isn't settled yet, so the lamp says no more
/// of its old answer. Settled for the lamp, that is over; for somebody else, it goes on.
#[test]
fn it_waits_for_a_call_that_was_cut_out_of_a_longer_line() {
    for for_it in [true, false] {
        let mut room = Room::new();
        room.desk
            .talks(of_line("l-1", TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-1", true));
        room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
        assert_eq!(room.steps(4), ["a: begun"]);
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(20);
        let heard = room.heard();
        for (line, state) in [
            ("l-2", TurnState::Ended),
            ("l-3", TurnState::Speaking),
            ("l-3", TurnState::Ended),
            ("l-4", TurnState::Speaking),
            ("l-4", TurnState::GoesOn),
        ] {
            room.desk.talks(of_line(line, state, None));
        }
        assert_eq!(room.steps(20), ["a: begun"], "{for_it}");
        assert_eq!(room.heard(), heard, "not a sound of it: {for_it}");
        // What came before the call is settled first, and says nothing of the call.
        room.desk.judged(&verdict("l-2", false));
        room.steps(20);
        assert_eq!(room.heard(), heard, "{for_it}");
        room.desk.judged(&verdict("l-3", for_it));
        let told = room.steps(80);
        if for_it {
            assert!(
                told[1].starts_with("a: Cut user_interrupted person "),
                "{told:?}"
            );
        } else {
            assert_eq!(told, ["a: begun", "a: Did - - 8"]);
        }
    }
}

/// The call was for somebody else, and the rest of that line is over too, not judged yet: a line of the lamp's own accord
/// still waits for it, as it does for people who talk to each other (Radio on #13006).
#[test]
fn its_own_words_wait_for_the_rest_of_a_parted_line_too() {
    let mut room = Room::new();
    for (line, state) in [
        ("l-2", TurnState::Speaking),
        ("l-2", TurnState::Ended),
        ("l-3", TurnState::Speaking),
        ("l-3", TurnState::Ended),
        ("l-4", TurnState::Speaking),
        ("l-4", TurnState::GoesOn),
    ] {
        room.desk.talks(of_line(line, state, None));
    }
    room.desk.judged(&verdict("l-2", false));
    room.desk.judged(&verdict("l-3", false));
    room.desk
        .talks(of_line("l-4", TurnState::Ended, Some(true)));
    let own = Ask {
        whose: ActFor::Own,
        waits: true,
        ..ask("a")
    };
    room.desk.ask(own, line("t-a")).unwrap();
    assert!(room.steps(20).is_empty());
    room.desk.judged(&verdict("l-4", false));
    assert_eq!(room.steps(80), ["a: begun", "a: Did - - 8"]);
}

/// What a person sent from the app, or what the lamp owes, is said beside a radio, though it is no talk. What it says of its
/// own accord isn't, though it be one: a hello said into the talk of two people.
#[test]
fn beside_that_voice_it_counts_whose_the_words_are_and_not_what_they_are() {
    for (whose, talk, said) in [
        (ActFor::Person, false, true),
        (ActFor::Owed, false, true),
        (ActFor::Own, false, false),
        (ActFor::Own, true, false),
    ] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-2", TurnState::GoesOn, None));
        let ask = if talk { answer("a") } else { ask("a") };
        let ask = Ask {
            whose,
            waits: true,
            ..ask
        };
        room.desk.ask(ask, line("t-a")).unwrap();
        assert_eq!(
            !room.steps(20).is_empty(),
            said,
            "{whose:?}, a talk: {talk}"
        );
    }
}

/// People talk to each other, or a television goes on after a pause, while the lamp answers. It waits until the mind can say
/// that those words aren't for it, and goes on then. For words of the same line that are, it stops again.
#[test]
fn an_answer_goes_on_once_the_words_beside_it_are_known_to_be_for_others() {
    let mut room = Room::new();
    // Long enough that some of it is still to be said at the end.
    let long = "The first train leaves at seven, and the next one an hour later.";
    let long = piece("t-a", 1, long, Some(AnswerEnd::Whole));
    room.desk.ask(for_somebody("a"), long).unwrap();
    assert_eq!(room.steps(4), ["a: begun"]);
    room.desk.talks(of_line("l-2", TurnState::Speaking, None));
    room.steps(20);
    let heard = room.heard();
    // Of another line, or nothing new: it says nothing of this one.
    for said in [so_far("l-1", Some(true)), so_far("l-2", None)] {
        room.desk.so_far(&said);
        room.steps(20);
        assert_eq!(room.heard(), heard);
    }
    room.desk.so_far(&so_far("l-2", Some(true)));
    room.desk.talks(of_line("l-2", TurnState::Resumed, None));
    room.steps(20);
    let more = room.heard();
    assert!(more > heard, "it goes on");
    room.desk.so_far(&so_far("l-2", Some(false)));
    room.steps(20);
    let stopped = room.heard();
    room.steps(20);
    assert_eq!(room.heard(), stopped, "they speak to it");
    assert_eq!(room.desk.sounds(), Some("a"), "it isn't over");
    // The line is over, and was for the lamp after all.
    room.desk
        .talks(of_line("l-2", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-2", true));
    let told = room.steps(4);
    assert!(
        matches!(told, [_, end] if end.starts_with("a: Cut user_interrupted person")),
        "{told:?}"
    );
}

/// It is said only after the line's end whom it was for, and whether somebody else answers it is still waited for: the
/// answer goes on at that word, and doesn't wait until the line is settled (Reviewer 1 on #12992, 26 Dec).
#[test]
fn an_answer_goes_on_beside_a_line_that_is_over_and_waits_for_others() {
    let mut room = Room::new();
    room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
    room.steps(4);
    room.desk.talks(of_line("l-2", TurnState::Speaking, None));
    room.steps(20);
    room.desk
        .talks(of_line("l-2", TurnState::Ended, Some(true)));
    let heard = room.heard();
    room.steps(20);
    assert_eq!(room.heard(), heard, "whom it was for isn't known yet");
    room.desk.so_far(&CallPause {
        line: "l-2".into(),
        until_us: S,
        finished: Finished::NotKnown,
        theirs: None,
        to_others: Some(true),
        others_follow: false,
        leaves: None,
        at_us: S,
    });
    room.steps(20);
    assert!(room.heard() > heard, "it goes on");
}

/// On the phone, they turn to the lamp in the middle of the same line and call it: it is silent at once, and what is said late
/// of the words before that changes nothing (Rooms A on #12992, 26 Dec).
#[test]
fn a_call_in_words_that_were_for_others_silences_it() {
    let others = CallPause {
        line: "l-2".into(),
        until_us: S,
        finished: Finished::NotKnown,
        theirs: None,
        to_others: Some(true),
        others_follow: false,
        leaves: None,
        at_us: S,
    };
    let mut room = Room::new();
    room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
    room.steps(4);
    room.desk.talks(of_line("l-2", TurnState::Speaking, None));
    room.desk.so_far(&others);
    let before = room.heard();
    room.steps(10);
    assert!(room.heard() > before, "it goes on");
    room.desk.judged(&early("l-2"));
    for late in [None, Some(&others)] {
        if let Some(said) = late {
            room.desk.so_far(said);
        }
        room.steps(10);
        let heard = room.heard();
        room.steps(20);
        assert_eq!(room.heard(), heard);
    }
}

/// A chair is moved while it answers. It lets the sound be, and goes on at the first pause in which no word was read, also
/// while the sound goes on. The first word in that same line silences it, and stays one while the ended line is read.
/// A remark of its own waits for the noise as well.
#[test]
fn an_answer_goes_on_once_the_sound_beside_it_is_known_to_have_no_word() {
    let mut room = Room::new();
    let long = "The first train leaves at seven, and the next one an hour later.";
    let long = piece("t-a", 1, long, Some(AnswerEnd::Whole));
    room.desk.ask(for_somebody("a"), long).unwrap();
    assert_eq!(room.steps(4), ["a: begun"]);
    let goes_on = |room: &mut Room, state, words| {
        room.desk.talks(of_line("l-2", state, words));
        room.steps(10);
        let heard = room.heard();
        room.steps(10);
        room.heard() > heard
    };
    assert!(!goes_on(&mut room, TurnState::Speaking, None));
    assert!(!goes_on(&mut room, TurnState::Pausing, None), "not read");
    assert!(goes_on(&mut room, TurnState::Pausing, Some(false)));
    assert!(goes_on(&mut room, TurnState::Resumed, None));
    assert!(!goes_on(&mut room, TurnState::Resumed, Some(true)));
    assert!(!goes_on(&mut room, TurnState::Ended, None));
    assert_eq!(room.desk.sounds(), Some("a"), "it isn't over");
    room.desk
        .talks(of_line("l-2", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-2", true));
    let told = room.steps(4);
    assert!(
        matches!(told, [_, end] if end.starts_with("a: Cut user_interrupted person")),
        "{told:?}"
    );

    // Called by a name that nobody has read yet, or with a word that is read only at the end, it is silent at once.
    for called in [true, false] {
        let mut room = Room::new();
        room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
        room.steps(4);
        room.desk
            .talks(of_line("l-2", TurnState::Pausing, Some(false)));
        let before = room.heard();
        room.steps(3);
        assert!(room.heard() > before, "it goes on");
        if called {
            room.desk.judged(&early("l-2"));
        } else {
            room.desk
                .talks(of_line("l-2", TurnState::Ended, Some(true)));
        }
        // What the speaker has already is heard yet.
        room.steps(10);
        let heard = room.heard();
        room.steps(20);
        assert_eq!(room.heard(), heard, "called: {called}");
        assert!(room.desk.sounds().is_some(), "it isn't over");
    }

    let mut room = Room::new();
    room.desk
        .talks(of_line("l-2", TurnState::Pausing, Some(false)));
    let own = Ask {
        own: true,
        whose: ActFor::Own,
        ..waits("b")
    };
    room.desk.ask(own, line("t-b")).unwrap();
    assert!(room.steps(20).is_empty());
}

/// Somebody who speaks up beside the radio is waited for as ever: by a line of their own, or because the line that went
/// on is said to be theirs now.
#[test]
fn an_answer_waits_for_whoever_speaks_up_beside_that_voice() {
    for line_of_theirs in ["l-3", "l-2"] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-2", TurnState::GoesOn, None));
        room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
        assert_eq!(room.steps(4), ["a: begun"]);
        room.desk
            .talks(of_line(line_of_theirs, TurnState::Speaking, None));
        room.steps(20);
        let heard = room.heard();
        assert_eq!(room.steps(100), ["a: begun"], "{line_of_theirs}");
        assert_eq!(room.heard(), heard, "{line_of_theirs}");
    }
}

/// Handed over as somebody begins to speak, a remark of the lamp's own waits. It isn't said between their line and its
/// answer, nor is the rest of one; if they spoke to somebody else it is. A program's line stays, and goes behind an answer asked by then.
#[test]
fn its_own_remark_never_goes_before_the_answer_somebody_waits_for() {
    let own = |id: &str| Ask {
        own: true,
        ..waits(id)
    };
    for for_it in [false, true] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.ask(own("a"), line("t-a")).unwrap();
        room.desk.ask(own("b"), line("t-b")).unwrap();
        room.desk
            .talks(of_line("l-1", TurnState::Ended, Some(true)));
        assert!(room.steps(10).is_empty());
        room.desk.judged(&verdict("l-1", for_it));
        let told = room.steps(160);
        if for_it {
            let over = ["a", "b"].map(|id| format!("{id}: Dropped user_interrupted person 0"));
            assert_eq!(told, over);
        } else {
            let said = ["a: begun", "a: Did - - 8", "b: begun", "b: Did - - 8"];
            assert_eq!(told, said);
        }
    }
    let mut room = Room::new();
    room.desk.talks(of_line("l-1", TurnState::Speaking, None));
    room.desk.ask(waits("tea"), line("t-t")).unwrap();
    room.desk
        .talks(of_line("l-1", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-1", true));
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    let told = room.steps(160);
    assert_eq!(told[..2], ["a: begun", "a: Did - - 8"]);
    assert_eq!(told[2..], ["tea: begun", "tea: Did - - 8"]);
}

/// The mind's own answer to `l-1`: its cause is what the mind decided, and the line is named beside it.
fn minds(id: &str) -> Ask {
    let line = json!({"text": "", "by": "lamp", "source": "reply", "answers": "l-1"});
    Ask {
        cause: Some("d-1".to_owned()),
        line: Some(serde_json::from_value(line).unwrap()),
        ..ask(id)
    }
}

#[test]
fn the_minds_answer_begins_in_a_pause_of_the_line_it_answers() {
    let mut room = Room::new();
    room.desk.talks(of_line("l-1", TurnState::Pausing, None));
    room.desk.ask(minds("a"), line("t-a")).unwrap();
    assert_eq!(room.steps(3), ["a: begun"]);
}

fn early(line: &str) -> CallVerdict {
    CallVerdict {
        settled: false,
        ..verdict(line, true)
    }
}

#[test]
fn a_skills_own_line_can_answer_while_the_mind_is_still_thinking() {
    let mut room = Room::new();
    room.desk
        .talks(of_line("l-1", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-1", true));
    assert_eq!(room.desk.answers(), Some(("l-1", true)));
    let mut words = waits("say-1");
    words.whose = ActFor::Person;
    words.cause = Some("run-1".into());
    words.line = Some(
        serde_json::from_value(json!({
            "text":"Please leave me plugged in.", "by":"skill", "app":"prepare-unplug",
            "source":"exact", "answers":"l-1"
        }))
        .unwrap(),
    );
    room.desk.ask(words, line("say-1")).unwrap();
    assert_eq!(room.steps(4), ["say-1: begun"]);
}

/// From the end of a line that called the lamp until the first sound of its answer it thinks, without a gap, also
/// while the words are read, judged and made into sound.
#[test]
fn it_thinks_from_the_end_of_a_line_for_it_until_its_answer_is_heard() {
    let mut room = Room::new();
    // Nobody knows yet whom it is for: people who talk to each other are listened to by nobody.
    room.desk.talks(of_line("l-1", TurnState::Speaking, None));
    assert_eq!(room.desk.state(), Voice::Resting);
    room.desk.judged(&early("l-1"));
    assert_eq!(room.desk.state(), Voice::Listening);
    for words in [None, Some(true)] {
        room.desk.talks(of_line("l-1", TurnState::Ended, words));
        assert_eq!(room.desk.state(), Voice::Thinking);
    }
    room.desk.judged(&verdict("l-1", true));
    assert_eq!(room.desk.state(), Voice::Thinking);
    room.desk.ask(minds("a"), line("t-a")).unwrap();
    assert_eq!(room.desk.state(), Voice::Thinking);
    room.steps(3);
    assert_eq!(room.desk.state(), Voice::Speaking);
    // Its second reading, told once more, begins nothing again.
    room.desk.judged(&CallVerdict {
        again: Some(serde_json::from_value(json!("had")).unwrap()),
        ..verdict("l-1", true)
    });
    room.steps(100);
    assert_eq!(room.desk.state(), Voice::Resting);
}

/// `voice/now` names a line from when it is settled as said to the lamp (contract 0.120), so `pai-act` gives a remark
/// of the lamp's own no turn between a question and its answer; and until that answer is over.
#[test]
fn it_answers_a_line_from_when_that_is_known_to_be_for_it() {
    let mut room = Room::new();
    room.desk.talks(of_line("l-1", TurnState::Speaking, None));
    room.desk.judged(&early("l-1"));
    assert_eq!(room.desk.answers(), None, "it may turn out to be nobody's");
    room.desk
        .talks(of_line("l-1", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-1", true));
    assert_eq!(
        room.desk.answers(),
        Some(("l-1", true)),
        "nothing is asked yet"
    );
    room.desk.ask(minds("a"), line("t-a")).unwrap();
    assert_eq!(room.steps(3), ["a: begun"]);
    assert_eq!(room.desk.answers(), Some(("l-1", false)));
    room.steps(100);
    assert_eq!(room.desk.answers(), None);
    room.desk.judged(&verdict("l-2", false));
    assert_eq!(room.desk.answers(), None, "said to somebody else");
}

/// While somebody speaks the answer stands still, and where that is, is what its end tells once they are known to speak to
/// the lamp (contract 0.405). Spoken to somebody else, it goes on, and stands nowhere.
#[test]
fn where_an_answer_stands_is_what_its_end_tells() {
    for before in [0, 40] {
        for for_it in [true, false] {
            let mut room = Room::new();
            let long = "One two three four five six seven eight nine ten.";
            let whole = piece("t-a", 1, long, Some(AnswerEnd::Whole));
            room.desk.ask(minds("a"), whole).unwrap();
            room.steps(before);
            assert_eq!(room.desk.silent(), None, "it sounds");
            room.desk.talks(of_line("l-2", TurnState::Speaking, None));
            room.steps(30);
            let stands = room.desk.silent().expect("it stands still");
            assert_eq!(stands.is_some_and(|heard| heard > 0), before > 0);
            assert_eq!(room.desk.answers(), Some(("l-1", false)));
            room.steps(30);
            assert_eq!(room.desk.silent(), Some(stands));
            room.desk
                .talks(of_line("l-2", TurnState::Ended, Some(true)));
            room.desk.judged(&verdict("l-2", for_it));
            assert_eq!(room.desk.silent(), None);
            let told = room.steps(4).to_vec();
            let how = if before > 0 { "Cut" } else { "Dropped" };
            let end = format!("a: {how} user_interrupted person {}", stands.unwrap_or(0));
            assert_eq!(told.contains(&end), for_it, "{told:?}");
        }
    }
}

/// Each line is settled by itself. One said earlier but settled later isn't the one it owes an answer, whether the
/// newer one is settled too or still being said (Reviewer 4 on #12992): both answers would wait for each other.
#[test]
fn an_older_line_settled_later_takes_no_newer_ones_place() {
    let settled = |line: &str, ended_us: u64| CallVerdict {
        ended_us: Some(ended_us),
        ..verdict(line, true)
    };
    let mut room = Room::new();
    room.desk.judged(&settled("l-2", 2 * S));
    room.desk.judged(&settled("l-1", S));
    assert_eq!(room.desk.answers(), Some(("l-2", true)));
    room.desk.judged(&settled("l-3", 3 * S));
    assert_eq!(room.desk.answers(), Some(("l-3", true)));

    let mut room = Room::new();
    for line in ["l-1", "l-2"] {
        room.desk.talks(of_line(line, TurnState::Speaking, None));
    }
    room.desk.judged(&early("l-2"));
    room.desk.judged(&settled("l-1", S));
    assert_eq!(room.desk.state(), Voice::Listening);
    room.desk.judged(&settled("l-2", 2 * S));
    assert_eq!(room.desk.answers(), Some(("l-2", true)));
    // A call that was never settled holds up no later line.
    room.desk.judged(&early("l-2"));
    room.desk.talks(of_line("l-3", TurnState::Speaking, None));
    room.desk.judged(&settled("l-3", 3 * S));
    assert_eq!(room.desk.answers(), Some(("l-3", true)));
}

/// One sentence cut in two after the name (29 Dec, 18:20): the second half is settled first. Then the first one is called
/// after all, and the first verdict that says so tells no end, as it isn't settled. It took the newer one's place, whose
/// answer waited for one to the older that never came, and the lamp said nothing for three minutes.
#[test]
fn an_older_line_called_late_takes_no_settled_ones_place() {
    let over = |line: &str, since_us: u64| {
        Some(HearingTurn {
            since_us,
            ..of_line(line, TurnState::Ended, Some(true)).unwrap()
        })
    };
    let settled = |line: &str, ended_us: u64| CallVerdict {
        ended_us: Some(ended_us),
        ..verdict(line, true)
    };
    for noise in [false, true] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.talks(over("l-1", 2 * S));
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.desk.talks(over("l-2", 3 * S));
        room.desk.judged(&settled("l-2", 3 * S));
        if noise {
            room.desk.talks(of_line("l-3", TurnState::Speaking, None));
        }
        room.desk.judged(&early("l-1"));
        assert_eq!(room.desk.answers(), Some(("l-2", true)), "{noise}");
        room.desk.judged(&settled("l-1", 2 * S));
        assert_eq!(room.desk.answers(), Some(("l-2", true)), "{noise}");
        // Who calls it in a new line is the one it answers next.
        room.desk.talks(of_line("l-4", TurnState::Speaking, None));
        room.desk.judged(&early("l-4"));
        room.desk.talks(over("l-4", 5 * S));
        room.desk.judged(&settled("l-4", 5 * S));
        assert_eq!(room.desk.answers(), Some(("l-4", true)), "{noise}");
    }
}

/// Two lines to the lamp close together, and the mind answers the older one first (30 Dec, 10:43). The voice named the newer
/// one as owed, `pai-act` kept the turn for it, and the answer that was ready ran out of its time unsaid after 9.6 s.
#[test]
fn of_two_owed_lines_it_names_the_one_the_mind_answers_first() {
    let decision = |line: &str, said: bool| -> MindDecision {
        serde_json::from_value(json!({"id": line, "cause": "line", "cause_id": line, "said": said}))
            .unwrap()
    };
    let settled = |line: &str, ended_us: u64| CallVerdict {
        ended_us: Some(ended_us),
        ..verdict(line, true)
    };
    let two = || {
        let mut room = Room::new();
        room.desk.judged(&settled("l-1", S));
        room.desk.judged(&settled("l-2", 2 * S));
        assert_eq!(room.desk.answers(), Some(("l-2", true)));
        room.desk.decided(&decision("l-1", true));
        assert_eq!(room.desk.answers(), Some(("l-1", true)));
        room
    };
    // Said to its end, and the other one is owed still.
    let mut room = two();
    room.desk.ask(minds("a"), line("t-a")).unwrap();
    assert_eq!(room.steps(3), ["a: begun"]);
    assert_eq!(room.desk.answers(), Some(("l-1", false)));
    room.steps(100);
    // More of it may come: a story is said in parts, and the mind says when it is over.
    assert_eq!(room.desk.answers(), Some(("l-1", true)));
    let mut over = decision("l-1", true);
    over.over = Some(pai_msgs::AnswerOver::Whole);
    room.desk.decided(&over);
    assert_eq!(room.desk.answers(), Some(("l-2", true)));
    // The mind takes it back, for a newer line or a stop.
    let mut room = two();
    room.desk.decided(&decision("l-1", false));
    assert_eq!(room.desk.answers(), Some(("l-2", true)));
    // Somebody asks a third thing, and the mind turns to that one.
    let mut room = two();
    room.desk.judged(&settled("l-3", 3 * S));
    assert_eq!(room.desk.answers(), Some(("l-1", true)));
    room.desk.decided(&decision("l-3", true));
    assert_eq!(room.desk.answers(), Some(("l-3", true)));
    // Another voice asks while the first answer is between two of its parts: "One moment", a search, then what was found. The mind
    // stays with that one and says so no second time, so it is named still.
    let mut room = two();
    room.desk.ask(minds("a"), line("t-a")).unwrap();
    room.steps(100);
    room.desk.judged(&settled("l-3", 3 * S));
    assert_eq!(room.desk.answers(), Some(("l-1", true)));
    room.desk.decided(&over);
    assert_eq!(room.desk.answers(), Some(("l-3", true)));
    // The mind is gone, and both answers with it.
    let mut room = two();
    room.desk.mind_gone();
    assert_eq!(room.desk.answers(), None);
    // An answer it begins while no line is owed one names none.
    let mut room = Room::new();
    room.desk.decided(&decision("l-1", true));
    assert_eq!(room.desk.answers(), None);
}

/// Words of need are answered before their verdict is there. Somebody else asks something behind them: that answer goes first all the same.
#[test]
fn an_answer_begun_before_its_verdict_stays_named_beside_a_newer_line() {
    let mut room = Room::new();
    let begun = |line: &str| -> MindDecision {
        serde_json::from_value(json!({"id": line, "cause": "line", "cause_id": line, "said": true}))
            .unwrap()
    };
    room.desk.decided(&begun("l-1"));
    for (line, ended_us) in [("l-1", S), ("l-2", 2 * S)] {
        room.desk.judged(&CallVerdict {
            ended_us: Some(ended_us),
            ..verdict(line, true)
        });
        assert_eq!(room.desk.answers(), Some(("l-1", true)), "{line}");
    }
    room.desk.decided(&begun("l-2"));
    assert_eq!(room.desk.answers(), Some(("l-2", true)));
}

/// A call by the name's sound that is taken back while they still speak: from then on the lamp listens to nobody, and what it has to say of its
/// own waits for that line as for any talk among people.
#[test]
fn a_call_taken_back_in_an_open_line_is_listened_to_no_longer() {
    let mut room = Room::new();
    room.desk.talks(of_line("l-1", TurnState::Speaking, None));
    room.desk.judged(&early("l-1"));
    assert_eq!(room.desk.state(), Voice::Listening);
    room.desk.judged(&CallVerdict {
        settled: false,
        ..verdict("l-1", false)
    });
    assert_eq!(room.desk.state(), Voice::Resting);
    assert_eq!(room.desk.answers(), None);
}

/// What is due or was looked up, asked while somebody speaks, in each order it can come beside their verdict (Arena on
/// #12992): for nobody, it is said at once; for the lamp, their answer is heard first, and this isn't heard before it.
#[test]
fn what_is_owed_never_goes_before_an_answer_whichever_comes_first() {
    let due = |id: &str| Ask {
        answers_nobody: true,
        cause: Some("due-1".to_owned()),
        ..answer(id)
    };
    for (first, for_it) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        if first {
            room.desk.ask(due("d"), line("t-d")).unwrap();
        }
        room.desk
            .talks(of_line("l-1", TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-1", for_it));
        if !first {
            let taken = room.desk.ask(due("d"), line("t-d"));
            let no = Err(VoiceNow::ANSWER_FIRST);
            assert_eq!(taken, if for_it { no } else { Ok(()) });
        }
        if for_it {
            room.desk.ask(answer("a"), line("t-a")).unwrap();
            let told = room.steps(160);
            let told: Vec<_> = told.iter().filter(|told| told.starts_with("a:")).collect();
            assert_eq!(told, ["a: begun", "a: Did - - 8"], "{first}");
            // Their answer is over: it is asked again, and taken.
            room.desk.ask(due("d-2"), line("t-d2")).unwrap();
            assert_eq!(room.steps(160).last().unwrap(), "d-2: Did - - 8");
        } else {
            assert_eq!(room.steps(160), ["d: begun", "d: Did - - 8"]);
        }
    }
}

/// What a person set to sound at its time waits for whoever speaks, and for no answer that hasn't begun: with somebody talking all the
/// while it came 21 s late (`board23` on the lamp, 30 December). The answer is said behind it, whole. One that is there already is
/// broken at its next sentence, as ever.
#[test]
fn what_rings_waits_for_no_answer_that_has_not_begun() {
    let due = |id: &str| Ask {
        answers_nobody: true,
        rings: true,
        between: true,
        cause: Some("due-1".to_owned()),
        ..answer(id)
    };
    // Asked while they still speak, or once it is known that they spoke to the lamp.
    for first in [true, false] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        if first {
            room.desk.ask(due("d"), line("t-d")).unwrap();
            assert!(room.steps(20).is_empty(), "somebody speaks");
        }
        room.desk
            .talks(of_line("l-1", TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-1", true));
        if !first {
            room.desk.ask(due("d"), line("t-d")).unwrap();
        }
        assert_eq!(room.steps(3), ["d: begun"], "{first}");
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        assert_eq!(
            room.steps(300),
            ["d: begun", "d: Did - - 8", "a: begun", "a: Did - - 8"],
            "{first}"
        );
    }
}

/// The answer was asked first and waits as well, as somebody speaks: it hasn't begun, so what rings goes before it. Two that are
/// due are said as they came, and the answer isn't lost behind them, however long they take.
#[test]
fn what_rings_goes_before_an_answer_that_waits_and_costs_it_nothing() {
    let due = |id: &str| Ask {
        answers_nobody: true,
        rings: true,
        between: true,
        cause: Some(format!("due-{id}")),
        by_us: 60 * S,
        ..answer(id)
    };
    let long = |talk: &str| {
        let words = "One two three four five six seven eight nine ten eleven twelve thirteen.";
        piece(talk, 1, words, Some(AnswerEnd::Whole))
    };
    let told = |asks: &[&str]| -> Vec<String> {
        let mut room = Room::new();
        room.desk.talks(of_line("l-9", TurnState::Speaking, None));
        for id in asks {
            let of = if *id == "a" { answer(id) } else { due(id) };
            room.desk.ask(of, long(&format!("t-{id}"))).unwrap();
        }
        assert!(room.steps(20).is_empty(), "somebody speaks");
        room.desk
            .talks(of_line("l-9", TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-9", false));
        let told = room.steps(1_500).to_vec();
        assert!(told.iter().all(|one| !one.contains("expired")), "{told:?}");
        let begun = |one: &String| one.strip_suffix(": begun").map(str::to_owned);
        told.iter().filter_map(begun).collect()
    };
    assert_eq!(told(&["a", "d"]), ["d", "a"]);
    assert_eq!(told(&["a", "d", "e"]), ["d", "e", "a"]);
    assert_eq!(told(&["d", "a", "e"]), ["d", "e", "a"]);
}

/// Somebody says that they don't want to live any more as their timer falls due. They are answered first, whoever they said it to, whether
/// the ring waits, sounds already or is asked just behind the verdict, and also where that verdict is lost and only the world tells it.
/// What ends says of it no more than of any other line of theirs.
#[test]
fn whoever_is_in_need_is_answered_before_anything_rings() {
    let due = |id: &str| Ask {
        answers_nobody: true,
        rings: true,
        between: true,
        cause: Some("due-1".to_owned()),
        by_us: 60 * S,
        ..answer(id)
    };
    let pasta = |talk: &str| {
        let words = "Your pasta is ready now. Turn the stove off.";
        piece(talk, 1, words, Some(AnswerEnd::Whole))
    };
    let care = |open: bool| CallVerdict {
        care: true,
        ..verdict("l-1", open)
    };
    let over = || of_line("l-1", TurnState::Ended, Some(true));
    let answered = ["a: begun", "a: Did - - 8"];
    for to_the_lamp in [true, false] {
        // It waits, as they speak.
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.ask(due("d"), pasta("t-d")).unwrap();
        assert!(room.steps(20).is_empty());
        room.desk.talks(over());
        room.desk.judged(&care(to_the_lamp));
        assert_eq!(room.steps(1), ["d: Dropped user_interrupted person 0"]);
        // Another falls due before the answer is there, and while it is said.
        let no = Err(VoiceNow::ANSWER_FIRST);
        assert_eq!(room.desk.ask(due("e"), pasta("t-e")), no);
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        room.steps(3);
        assert_eq!(room.desk.ask(due("f"), pasta("t-f")), no);
        assert_eq!(room.steps(160)[1..], answered, "{to_the_lamp}");
        // Behind it things ring again.
        room.desk.ask(due("g"), pasta("t-g")).unwrap();
        assert_eq!(room.steps(400).last().unwrap(), "g: Did - - 36");

        // Words of harm are answered at once: the answer is there before the verdict, behind the ring that was there first.
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.ask(due("d"), pasta("t-d")).unwrap();
        room.desk.talks(over());
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        assert!(room.steps(20).is_empty(), "no ring over a line not judged");
        room.desk.judged(&care(to_the_lamp));
        room.steps(3);
        assert_eq!(room.desk.ask(due("e"), pasta("t-e")), no);
        assert_eq!(room.steps(160)[1..], answered, "{to_the_lamp}");

        // It sounds already.
        let mut room = Room::new();
        room.desk.ask(due("d"), pasta("t-d")).unwrap();
        room.steps(30);
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.talks(over());
        room.desk.judged(&care(to_the_lamp));
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        let told = room.steps(160);
        assert!(told[1].starts_with("d: Cut user_interrupted person"));
        assert_eq!(told[2..], answered, "{to_the_lamp}");

        // The verdict is lost, and the world knows.
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.ask(due("d"), pasta("t-d")).unwrap();
        room.desk.talks(over());
        room.desk.told_by_the_world("l-1", to_the_lamp, true);
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        assert_eq!(room.steps(160)[1..], answered, "{to_the_lamp}");
    }
}

/// They say it, and call the lamp behind it, "Lamp?": the newer line is owed in place of the first, and the mind answers both in one. It
/// is that answer still that nothing rings before, whichever verdict comes first, and it is let go with it.
#[test]
fn whoever_is_in_need_and_says_one_line_more_is_answered_before_anything_rings() {
    let due = |id: &str| Ask {
        answers_nobody: true,
        rings: true,
        between: true,
        cause: Some("due-1".to_owned()),
        by_us: 60 * S,
        ..answer(id)
    };
    let need = CallVerdict {
        care: true,
        ..verdict("l-1", false)
    };
    for need_first in [true, false] {
        let mut room = Room::new();
        for (line, ended_us) in [("l-1", S), ("l-2", 2 * S)] {
            room.desk.talks(of_line(line, TurnState::Speaking, None));
            room.steps(20);
            let over = HearingTurn {
                since_us: ended_us,
                ..of_line(line, TurnState::Ended, Some(true)).unwrap()
            };
            room.desk.talks(Some(over));
        }
        let mut both = [need.clone(), verdict("l-2", true)];
        if !need_first {
            both.reverse();
        }
        for one in &both {
            room.desk.judged(one);
        }
        let no = Err(VoiceNow::ANSWER_FIRST);
        assert_eq!(
            room.desk.ask(due("d"), line("t-d")),
            no,
            "{need_first}: before it is here"
        );
        let last = Ask {
            cause: Some("l-2".to_owned()),
            ..answer("a")
        };
        room.desk.ask(last, line("t-a")).unwrap();
        room.steps(3);
        assert_eq!(
            room.desk.ask(due("e"), line("t-e")),
            no,
            "{need_first}: as it is said"
        );
        room.steps(160);
        room.desk.ask(due("f"), line("t-f")).unwrap();
        assert_eq!(room.steps(160).last().unwrap(), "f: Did - - 8");
    }
}

/// Behind it they call it by its name, "Lamp?". That is known as they say it, and for good only after: what falls due in between is no more
/// let in than before.
#[test]
fn nothing_rings_between_the_early_and_the_last_word_on_the_line_behind_it() {
    let due = Ask {
        answers_nobody: true,
        rings: true,
        between: true,
        cause: Some("due-1".to_owned()),
        by_us: 60 * S,
        ..answer("d")
    };
    let mut room = Room::new();
    let said = |room: &mut Room, line: &str, state, since_us| {
        let turn = of_line(line, state, Some(true)).unwrap();
        room.desk.talks(Some(HearingTurn { since_us, ..turn }));
    };
    said(&mut room, "l-1", TurnState::Speaking, S / 2);
    said(&mut room, "l-1", TurnState::Ended, S);
    room.desk.judged(&CallVerdict {
        care: true,
        ..verdict("l-1", false)
    });
    said(&mut room, "l-2", TurnState::Speaking, 3 * S / 2);
    room.desk.judged(&early("l-2"));
    let taken = room.desk.ask(due, line("t-d"));
    said(&mut room, "l-2", TurnState::Ended, 2 * S);
    room.desk.judged(&verdict("l-2", true));
    let last = Ask {
        cause: Some("l-2".to_owned()),
        ..answer("a")
    };
    room.desk.ask(last, line("t-a")).unwrap();
    let heard = room.steps(300).to_vec();
    assert_eq!(heard, ["a: begun", "a: Did - - 8"], "the ring: {taken:?}");
}

/// Their answer has just begun as they call "Lamp?" once more, and that ends it. They haven't had it, and the next one answers both: what
/// falls due in between waits for that.
#[test]
fn the_need_goes_along_when_their_next_line_cuts_the_answer() {
    let due = Ask {
        answers_nobody: true,
        rings: true,
        cause: Some("due-1".to_owned()),
        by_us: 60 * S,
        ..answer("d")
    };
    let mut room = Room::new();
    let said = |room: &mut Room, line: &str| {
        room.desk.talks(of_line(line, TurnState::Speaking, None));
        room.desk.talks(of_line(line, TurnState::Ended, Some(true)));
    };
    said(&mut room, "l-1");
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    room.desk.judged(&CallVerdict {
        care: true,
        ..verdict("l-1", false)
    });
    room.steps(3);
    said(&mut room, "l-2");
    room.desk.judged(&verdict("l-2", true));
    let no = Err(VoiceNow::ANSWER_FIRST);
    assert_eq!(room.desk.ask(due.clone(), line("t-d")), no);
    assert!(room.steps(1)[1].starts_with("a: Cut user_interrupted person"));
    assert_eq!(room.desk.ask(due.clone(), line("t-d")), no, "a is gone");
    let both = Ask {
        cause: Some("l-2".to_owned()),
        ..answer("b")
    };
    room.desk.ask(both, line("t-b")).unwrap();
    assert_eq!(room.steps(160)[2..], ["b: begun", "b: Did - - 8"]);
    assert_eq!(room.desk.ask(due, line("t-d")), Ok(()));
}

/// What rings waits for that answer and for nothing else: none comes, the mind is gone, or it is a second reading behind the answer.
#[test]
fn nothing_that_rings_waits_for_an_answer_that_never_comes() {
    let due = || Ask {
        answers_nobody: true,
        rings: true,
        cause: Some("due-1".to_owned()),
        ..answer("d")
    };
    let care = |again: Option<pai_msgs::AgainHad>| CallVerdict {
        care: true,
        again,
        ..verdict("l-1", true)
    };
    let quiet = |json: serde_json::Value| serde_json::from_value::<MindDecision>(json).unwrap();
    for how in ["none comes", "gone", "again"] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk
            .talks(of_line("l-1", TurnState::Ended, Some(true)));
        match how {
            "none comes" => {
                room.desk.judged(&care(None));
                let said = json!({"id": "d-1", "cause": "line", "cause_id": "l-1", "said": false});
                room.desk.decided(&quiet(said));
            }
            "gone" => {
                room.desk.judged(&care(None));
                room.desk.mind_gone();
            }
            _ => {
                room.desk.judged(&verdict("l-1", true));
                room.desk.ask(answer("a"), line("t-a")).unwrap();
                room.steps(160);
                room.desk.judged(&care(Some(pai_msgs::AgainHad::Had)));
            }
        }
        assert_eq!(room.desk.ask(due(), line("t-d")), Ok(()), "{how}");
        assert_eq!(room.steps(160).last().unwrap(), "d: Did - - 8", "{how}");
    }
}

/// Somebody calls it over its own words: they are silent, and it listens. An answer that sounds in a pause of its
/// line is speaking.
#[test]
fn it_listens_to_whoever_calls_it_over_its_words() {
    let mut room = Room::new();
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    room.steps(4);
    room.desk.talks(of_line("l-2", TurnState::Speaking, None));
    assert_eq!(room.desk.state(), Voice::Speaking);
    room.desk.judged(&early("l-2"));
    // What the speaker has in hand sounds still.
    assert_eq!(room.desk.state(), Voice::Speaking);
    room.steps(10);
    assert_eq!(room.desk.state(), Voice::Listening);

    let mut room = Room::new();
    room.desk.talks(of_line("l-1", TurnState::Pausing, None));
    room.desk.judged(&early("l-1"));
    assert_eq!(room.desk.state(), Voice::Listening);
    room.desk.ask(minds("a"), line("t-a")).unwrap();
    room.steps(3);
    assert_eq!(room.desk.state(), Voice::Speaking);
}

/// It says that it speaks while its words sound, and at no other time: not until its writer has more to say (192 s on a
/// lamp, 27 Dec), nor while it lets somebody talk. That it has begun something that isn't over is told beside it.
#[test]
fn it_speaks_only_while_its_words_sound() {
    for (ask, remark) in [(minds("a"), false), (ask("a"), true)] {
        let mut room = Room::new();
        let is = |room: &Room| (room.desk.state(), room.desk.holds_the_rest());
        room.desk
            .ask(ask, piece("t-a", 1, "Hi there. ", None))
            .unwrap();
        assert_eq!(
            is(&room),
            (Voice::Resting, false),
            "nobody has heard any of it"
        );
        let mut sounded = 0;
        for _ in 0..400 {
            let before = room.heard();
            room.step();
            if room.heard() > before {
                sounded += 1;
            }
        }
        assert!(sounded > 10);
        assert_eq!(
            is(&room),
            (Voice::Thinking, true),
            "its next words aren't there"
        );
        assert_eq!(room.desk.remarks(), remark);
        room.desk
            .more(piece(
                "t-a",
                2,
                "One two three four five six.",
                Some(AnswerEnd::Whole),
            ))
            .unwrap();
        room.steps(3);
        assert_eq!(is(&room), (Voice::Speaking, false));
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(12);
        assert_eq!(is(&room), (Voice::Listening, true), "somebody speaks");
        assert_eq!(room.desk.remarks(), remark);
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(false)));
        room.steps(3);
        assert_eq!(is(&room), (Voice::Speaking, false), "it goes on");
        room.steps(400);
        assert_eq!(is(&room), (Voice::Resting, false), "{:?}", room.told);
    }
}

/// What it says meanwhile isn't the answer: it thinks on once that is said.
#[test]
fn a_word_in_between_is_no_answer() {
    let mut room = Room::new();
    room.desk.judged(&verdict("l-1", true));
    room.desk.ask(ask("one-moment"), line("t-0")).unwrap();
    room.steps(3);
    assert_eq!(room.desk.state(), Voice::Speaking);
    room.steps(100);
    assert_eq!(room.desk.state(), Voice::Thinking);
}

#[test]
fn it_thinks_no_longer_once_no_answer_comes() {
    let decision = |said: bool, line: &str, also: &[&str]| -> MindDecision {
        serde_json::from_value(json!({"id": "d-1", "cause": "line", "cause_id": line,
            "also": also, "said": said}))
        .unwrap()
    };
    type End = fn(&mut Room);
    let ends: [(&str, End); 7] = [
        ("the mind has nothing to say", |room| {
            let nothing = piece("t-a", 1, "", Some(AnswerEnd::Whole));
            room.desk.ask(minds("a"), nothing).unwrap();
            room.steps(1);
        }),
        ("its answer is taken back", |room| {
            room.desk.ask(minds("a"), line("t-a")).unwrap();
            assert!(room.desk.cancel("a"));
            room.steps(1);
        }),
        ("its answer is refused", |room| {
            room.desk.hold(Some(GateHold {
                scopes: vec!["all".to_owned()],
                why: None,
                word_us: None,
                told_to_wait: None,
            }));
            assert!(room.desk.ask(minds("a"), line("t-a")).is_err());
        }),
        ("the mind is gone", |room| room.desk.mind_gone()),
        ("it wasn't for the lamp", |room| {
            room.desk.judged(&verdict("l-1", false));
        }),
        ("it was a stop", |room| {
            room.desk.judged(&CallVerdict {
                kind: Some(CallKind::Stop),
                ..verdict("l-1", true)
            });
        }),
        ("somebody asks something else", |room| {
            room.desk.judged(&verdict("l-2", true));
            room.desk.judged(&verdict("l-2", false));
        }),
    ];
    for (why, ends) in ends {
        let mut room = Room::new();
        room.desk.judged(&verdict("l-1", true));
        assert_eq!(room.desk.state(), Voice::Thinking, "{why}");
        ends(&mut room);
        assert_eq!(room.desk.state(), Voice::Resting, "{why}");
    }
    // What the mind did without a word; and of words, or another line's silence, it is no end.
    for (decision, is) in [
        (decision(false, "l-1", &[]), Voice::Resting),
        (decision(false, "l-2", &["l-1"]), Voice::Resting),
        (decision(false, "l-0", &[]), Voice::Thinking),
        (decision(true, "l-1", &[]), Voice::Thinking),
    ] {
        let mut room = Room::new();
        room.desk.judged(&verdict("l-1", true));
        room.desk.decided(&decision);
        assert_eq!(room.desk.state(), is, "{decision:?}");
    }
    // The mind began to answer, and its words were refused on their way here: it says so of the same decision.
    let mut room = Room::new();
    room.desk.judged(&verdict("l-1", true));
    for (said, is) in [(true, Voice::Thinking), (false, Voice::Resting)] {
        room.desk.decided(&decision(said, "l-1", &[]));
        assert_eq!(room.desk.state(), is);
    }
    // Its answer is over, and none of it came here.
    let mut over = decision(true, "l-1", &[]);
    over.over = Some(pai_msgs::AnswerOver::Cut);
    let mut room = Room::new();
    room.desk.judged(&verdict("l-1", true));
    room.desk.decided(&over);
    assert_eq!(
        (room.desk.state(), room.desk.answers()),
        (Voice::Resting, None)
    );
    // A line it heard half of before the hearing went; one that was heard out still gets its answer.
    for (heard, is) in [
        (early("l-1"), Voice::Resting),
        (verdict("l-1", true), Voice::Thinking),
    ] {
        let mut room = Room::new();
        room.desk.judged(&heard);
        room.desk.talks(None);
        assert_eq!(room.desk.state(), is);
    }
}

/// With no hearing or no mind there, nobody will say what a line was: the lamp isn't silent for good.
#[test]
fn it_goes_on_where_nobody_can_say_what_was_said() {
    let mut room = Room::new();
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    room.steps(4);
    room.desk.talks(of_line("l-2", TurnState::Speaking, None));
    assert_eq!(room.steps(100), ["a: begun"]);
    room.desk.talks(None);
    assert_eq!(room.steps(100), ["a: begun", "a: Did - - 8"]);

    let mut room = Room::new();
    room.desk.ask(answer("a"), line("t-a")).unwrap();
    room.steps(4);
    room.desk.judged_by(Vec::new());
    room.desk.talks(of_line("l-2", TurnState::Speaking, None));
    room.desk
        .talks(of_line("l-2", TurnState::Ended, Some(true)));
    let told = room.steps(3);
    assert_eq!(told, ["a: begun", "a: Cut user_interrupted person 0"]);
}

/// The mind begins anew while an answer stands still for a line that is over: the new one never heard it and says nothing of it, and
/// the answer stood still until somebody spoke again (29 Dec, #13122). Nothing waits for that word any more. A line still being said
/// the new mind hears to its end, and it is waited for. Said all the same, the word counts.
#[test]
fn an_answer_goes_on_where_another_mind_never_heard_the_line_it_stands_still_for() {
    let minds = |boot: &str| vec![boot.to_owned()];
    let stands = |called: bool| {
        let mut room = Room::new();
        room.desk.judged_by(minds("one"));
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        room.steps(4);
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        if called {
            room.desk.judged(&early("l-2"));
        }
        room
    };
    let over = || of_line("l-2", TurnState::Ended, Some(true));
    for called in [false, true] {
        let mut room = stands(called);
        room.desk.talks(over());
        room.desk.judged_by(minds("one"));
        assert_eq!(room.steps(100), ["a: begun"], "the same mind says it yet");
        // The one that died is still listed for a while.
        room.desk.judged_by([minds("one"), minds("two")].concat());
        room.desk.judged_by(minds("two"));
        assert_eq!(room.steps(100), ["a: begun", "a: Did - - 8"], "{called}");

        let mut room = stands(called);
        room.desk.judged_by(minds("two"));
        room.desk.talks(over());
        assert_eq!(room.steps(100), ["a: begun"], "it heard how it ended");
        room.desk.judged(&verdict("l-2", false));
        assert_eq!(room.steps(100), ["a: begun", "a: Did - - 8"], "{called}");
    }
    // Its words were read only once the new mind was there: it says that they were for the lamp.
    let mut room = stands(false);
    room.desk.talks(over());
    room.desk.judged_by(minds("two"));
    room.steps(1);
    room.desk.judged(&verdict("l-2", true));
    let told = room.steps(3).to_vec();
    let cut = |told: &String| told.starts_with("a: Cut user_interrupted person");
    assert!(told.iter().any(cut), "{told:?}");
}

/// The mind's word on a line is lost on the way, and it says it once: the answer stood still for good (29 Dec, #13122). `pai-world`
/// heard it too and tells it once a second. Only lines that are over are asked about, and only while something waits.
#[test]
fn the_world_tells_the_word_that_was_lost_on_the_way() {
    for for_it in [false, true] {
        let mut room = Room::new();
        assert!(room.desk.waits_for_a_word().is_empty());
        room.desk.ask(answer("a"), line("t-a")).unwrap();
        room.steps(4);
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.desk.judged(&early("l-2"));
        assert!(room.desk.waits_for_a_word().is_empty(), "still being said");
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        assert_eq!(room.desk.waits_for_a_word(), ["l-2"]);
        assert_eq!(room.steps(100), ["a: begun"]);
        room.desk.told_by_the_world("l-2", for_it, false);
        assert!(room.desk.waits_for_a_word().is_empty());
        let told = room.steps(100).to_vec();
        let cut = told[1].starts_with("a: Cut user_interrupted person");
        assert_eq!((cut, told.len()), (for_it, 2), "{told:?}");
        // Whoever isn't answered isn't waited for either: it thinks of nothing.
        if !for_it {
            assert_eq!(room.desk.state(), Voice::Resting);
        }
        // The mind's own word comes after all: there is nothing left to do.
        room.desk.judged(&verdict("l-2", false));
        assert_eq!(room.steps(10), told);
    }
}

/// A sound that may be a stop breaks off none of its words, whoever they are for: it goes on until it is known that somebody
/// said stop (contract 0.403). In the three seconds after a stop, only what it says of its own accord is held, as ever.
#[test]
fn a_maybe_stop_breaks_off_none_of_its_words() {
    let hold = |scope: &str| GateHold {
        scopes: vec![scope.to_owned()],
        why: Some(GateHold::MAYBE_STOP.to_owned()),
        word_us: Some(1),
        told_to_wait: None,
    };
    for whose in [ActFor::Own, ActFor::Owed, ActFor::Person] {
        for (scope, goes_on) in [("move", true), ("all", whose != ActFor::Own)] {
            let mut room = Room::new();
            let story = Ask { whose, ..ask("a") };
            room.desk.ask(story, line("t-a")).unwrap();
            room.steps(4);
            room.desk.hold(Some(hold(scope)));
            let told = room.steps(100);
            assert_eq!(told[0], "a: begun");
            assert_eq!(
                told[1] == "a: Did - - 8",
                goes_on,
                "{whose:?} {scope} {told:?}"
            );
        }
    }
}

/// Offline, a "stop" said over its words is a line that ends with no word read, while the gate holds for the word. What
/// stood still for that line waits on for the mind's verdict on it: a stop ends it there and then, and it is never heard
/// again; anything else lets it go on, and so does the gate's hold lifting with no verdict (E25, Kai 29 Dec).
#[test]
fn words_that_stand_still_for_a_maybe_stop_wait_for_its_verdict() {
    let hold = GateHold {
        scopes: vec!["move".to_owned()],
        why: Some(GateHold::MAYBE_STOP.to_owned()),
        word_us: Some(2 * S),
        told_to_wait: None,
    };
    let long = "The first train leaves at seven, and the next one an hour later.";
    for (kind, verdict_comes, goes_on) in [
        (Some(CallKind::Stop), true, false),
        (None, true, true),
        (Some(CallKind::Stop), false, true),
    ] {
        let mut room = Room::new();
        let words = piece("t-a", 1, long, Some(AnswerEnd::Whole));
        room.desk.ask(for_somebody("a"), words).unwrap();
        assert_eq!(room.steps(4), ["a: begun"]);
        room.desk.hold(Some(hold.clone()));
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.steps(10);
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(false)));
        let heard = room.heard();
        room.steps(20);
        assert_eq!(room.heard(), heard, "{kind:?}: it waits for the verdict");
        if verdict_comes {
            room.desk.judged(&CallVerdict {
                kind,
                settled: false,
                ended_us: Some(3 * S),
                ..verdict("l-2", false)
            });
        } else {
            room.desk.hold(None);
        }
        let told = room.steps(400).to_vec();
        assert_eq!(room.heard() > heard, goes_on, "{kind:?} {verdict_comes}");
        let end = if goes_on {
            "a: Did"
        } else {
            "a: Cut stopped person"
        };
        assert!(told[1].starts_with(end), "{told:?}");
    }
}

/// "Lamp, stop." said over its words: they stand still while the gate holds for the word, and the mind's stop verdict may be
/// read before the gate's stop. Settled, that line no longer keeps them quiet; until the gate's stop they must hand the
/// speaker nothing more, or a piece of them is heard after the stop (Nova 31 Dec, E2 k3#1: "Hey, time to stretch!").
/// An answer, a person's reminder and a remark of the lamp's own alike.
#[test]
fn words_stopped_by_the_minds_verdict_hand_nothing_before_the_gates_stop() {
    let hold = GateHold {
        scopes: vec!["move".to_owned()],
        why: Some(GateHold::MAYBE_STOP.to_owned()),
        word_us: Some(2 * S),
        told_to_wait: None,
    };
    let long = "Hey, time to stretch! Stand up, roll your shoulders, and look away from the screen for a while.";
    let reminder = Ask {
        whose: ActFor::Person,
        ..ask("a")
    };
    let remark = Ask {
        own: true,
        ..ask("a")
    };
    for (what, story) in [
        ("answer", for_somebody("a")),
        ("reminder", reminder),
        ("remark", remark),
    ] {
        let mut room = Room::new();
        let words = piece("t-a", 1, long, Some(AnswerEnd::Whole));
        room.desk.ask(story, words).unwrap();
        assert_eq!(room.steps(4), ["a: begun"], "{what}");
        room.desk.hold(Some(hold.clone()));
        room.desk
            .talks(of_line("l-2", TurnState::Speaking, Some(true)));
        room.steps(10);
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        let heard = room.heard();
        room.desk.judged(&CallVerdict {
            kind: Some(CallKind::Stop),
            ended_us: Some(3 * S),
            ..verdict("l-2", false)
        });
        room.steps(20);
        assert_eq!(room.heard(), heard, "{what}: nothing after the verdict");
        room.desk.stop(&GateStop {
            id: "l-2".to_owned(),
            by: StopBy::Said,
            at_us: 4 * S,
            said_us: Some(3 * S),
        });
        let told = room.steps(20).to_vec();
        assert_eq!(room.heard(), heard, "{what}: nothing after the stop");
        assert!(told[1].starts_with("a: Cut"), "{what}: {told:?}");
    }
}

/// "Wait" over a story ends its words, and says that they were broken off, not refused: the mind keeps the
/// rest. What was asked since goes on.
#[test]
fn a_wait_ends_the_words_it_was_said_over() {
    for (said_us, ends) in [(3 * S, true), (S / 2, false)] {
        let mut room = Room::new();
        room.desk.ask(ask("a"), line("t-a")).unwrap();
        room.steps(4);
        room.desk.stop(&GateStop {
            id: "wait-l-2".to_owned(),
            by: StopBy::Wait,
            at_us: 3 * S,
            said_us: Some(said_us),
        });
        let end = if ends {
            "a: Cut user_interrupted person 0"
        } else {
            "a: Did - - 8"
        };
        assert_eq!(room.steps(100), ["a: begun", end]);
        // Nobody answers a wait: it doesn't think of one.
        if ends {
            assert_eq!(room.desk.state(), Voice::Resting);
        }
    }
}

/// A line that may wait begins once nobody talks, and holds up no answer.
#[test]
fn a_line_that_waits_lets_the_person_talk_and_the_answer_go_first() {
    let mut room = Room::new();
    room.desk.talks(Some(turn(TurnState::Speaking, S)));
    room.desk.ask(waits("line"), line("t-l")).unwrap();
    assert!(room.steps(10).is_empty());
    room.desk.ask(ask("answer"), line("t-a")).unwrap();
    room.desk.talks(None);
    let told = room.steps(160);
    assert_eq!(told[..2], ["answer: begun", "answer: Did - - 8"]);
    assert_eq!(told[2..], ["line: begun", "line: Did - - 8"]);
}

/// The mind hears a stop as soon as the voice does, and its taking back may be here before the gate's stop: the words end as
/// that person's all the same. Of a line that asks for no quiet it is the asker's.
#[test]
fn words_taken_back_for_a_stop_end_by_the_person() {
    for (kind, settled, end) in [
        (Some(CallKind::Stop), true, "a: Cut stopped person 0"),
        (
            Some(CallKind::Pause),
            true,
            "a: Cut user_interrupted person 0",
        ),
        // The gate stops at the first verdict, long before the line is settled (Reviewer 6 on #13006).
        (Some(CallKind::Stop), false, "a: Cut stopped person 0"),
        (
            Some(CallKind::Pause),
            false,
            "a: Cut user_interrupted person 0",
        ),
        (None, true, "a: Cut cancelled mind 0"),
    ] {
        let mut room = Room::new();
        room.desk.ask(ask("a"), line("t-a")).unwrap();
        room.steps(4);
        room.desk.judged(&CallVerdict {
            kind,
            settled,
            ended_us: Some(2 * S),
            ..verdict("l-9", false)
        });
        assert!(room.desk.cancel("a"));
        // The gate's own comes behind it, and ends nothing twice.
        room.desk.stop(&GateStop {
            id: "l-9".to_owned(),
            by: StopBy::Said,
            at_us: 3 * S,
            said_us: None,
        });
        assert_eq!(room.steps(20), ["a: begun", end], "{kind:?} {settled}");
        // Asked after they said it, and before that was judged, one taken back is its asker's.
        let later = Ask {
            asked_us: 4 * S,
            ..waits("b")
        };
        room.desk.ask(later, line("t-b")).unwrap();
        room.desk.judged(&CallVerdict {
            kind,
            ended_us: Some(2 * S),
            ..verdict("l-9", false)
        });
        assert!(room.desk.cancel("b"));
        assert_eq!(room.steps(20)[2..], ["b: Dropped cancelled mind 0"]);
    }
}

/// What a person set, with `ring` before its words.
fn set(ring: Ring) -> Ask {
    Ask {
        ring: Some(ring),
        rings: true,
        answers_nobody: true,
        whose: ActFor::Person,
        ..waits("set")
    }
}

/// How many samples of a ring were played before the first of the words: the room's words are all nines.
fn rang_for(room: &Room) -> usize {
    let samples: Vec<_> = (room.speaker.have.chunks_exact(2))
        .map(|two| i16::from_le_bytes([two[0], two[1]]))
        .collect();
    let words = samples
        .windows(400)
        .position(|part| part.iter().all(|one| *one == 9));
    words.expect("the words came")
}

/// The ring, then the words, one ask with one end. What was heard of it is counted in its words alone.
#[test]
fn a_private_read_marks_its_words_for_local_echo_rejection() {
    for private in [false, true] {
        let mut desk = Desk::default();
        let mut body =
            json!({"skill":"agenda","text":"Tea with Sam.","exact":true,"expires_in_ms":2000});
        if private {
            body[pai_msgs::ActRequest::PRIVATE_READ] = json!(true);
        }
        let crate::door::Read::First(ask, piece) =
            crate::door::of(&body, "pai-act.service", "read-1", S).unwrap()
        else {
            panic!()
        };
        desk.ask(*ask, piece).unwrap();
        let talk = desk.sounding().unwrap();
        let (nth, words) = talk.to_ask().unwrap();
        assert_eq!(words.trim(), "Tea with Sam.");
        talk.sound(nth, &[9; 1600]);
        talk.sounded(nth);
        assert!(talk.way.due().is_some());
        let shared: Vec<_> = desk
            .tell(S)
            .into_iter()
            .filter_map(|t| match t {
                Tell::Saying(piece) => {
                    assert_eq!(piece.private_read, private);
                    Some(piece.words)
                }
                _ => None,
            })
            .collect();
        assert_eq!(shared.concat().trim(), "Tea with Sam.");
    }
}

#[test]
fn a_ring_goes_before_the_words_and_is_one_with_them() {
    let mut room = Room::new();
    room.desk.ask(set(Ring::Timer), line("t")).unwrap();
    assert_eq!(room.steps(200), ["set: begun", "set: Did - - 8"]);
    assert_eq!(rang_for(&room), 24_000 * 4 / 5);
}

/// A stop, a mute, or its asker, while it rings: silence, and no word after it.
#[test]
fn what_ends_words_ends_a_ring() {
    type End = fn(&mut Desk);
    let ends: [(End, &str); 3] = [
        (
            |desk| {
                desk.stop(&GateStop {
                    id: "x".to_owned(),
                    by: StopBy::Touch,
                    at_us: 9 * S,
                    said_us: None,
                });
            },
            "set: Cut touched person 0",
        ),
        (
            |desk| {
                desk.may_say(GateMaySay {
                    may: MaySay::Nothing,
                    ends_before_us: Some(S + 1),
                });
            },
            "set: Cut shut person 0",
        ),
        (
            |desk| {
                desk.cancel("set");
            },
            "set: Cut",
        ),
    ];
    for ring in [Ring::Timer, Ring::WakeUp] {
        for (end, told) in &ends {
            let mut room = Room::new();
            room.desk.ask(set(ring), line("t")).unwrap();
            room.steps(20);
            end(&mut room.desk);
            let heard = room.heard();
            let last = room.steps(100).last().unwrap().clone();
            assert!(last.starts_with(told), "{last}");
            assert!(room.heard() <= heard + 480, "it rang on");
        }
    }
}

/// A ring whose words can't be made has told nobody anything: it failed, and none of it was heard.
#[test]
fn a_ring_without_its_words_is_nothing_said() {
    let mut room = Room::new();
    room.desk.ask(set(Ring::Timer), line("t")).unwrap();
    let (nth, _) = room.desk.words("set").unwrap().to_ask().unwrap();
    room.steps(10);
    room.desk.words("set").unwrap().lost(nth);
    let told = room.steps(100);
    assert_eq!(told, ["set: begun", "set: Failed unavailable - 0"]);
}

/// Asleep it rings; with nobody awake it grows to the full and then says why, once.
#[test]
fn a_wake_up_call_rings_on_and_then_says_its_words() {
    let mut room = Room::new();
    room.desk.may_say(GateMaySay::of(MaySay::Set));
    room.desk.ask(set(Ring::WakeUp), line("t")).unwrap();
    assert_eq!(room.steps(2_500), ["set: begun", "set: Did - - 8"]);
    assert!(rang_for(&room) > 30 * 24_000);
}

/// A word of theirs and the words come as soon as the telling that sounds is over, also when it is read late; a chair
/// moved changes nothing, nor does a radio that was on already, nor what was said before the first sound of the ring, whenever it is read.
#[test]
fn a_wake_up_call_says_its_words_once_somebody_speaks() {
    let (over_it, radio) = (Some(TurnState::Speaking), Some(TurnState::GoesOn));
    let before = None;
    for (begins, read_after, words, soon) in [
        (over_it, 0, Some(true), true),
        (over_it, 100, Some(true), true),
        (over_it, 0, Some(false), false),
        (over_it, 0, None, false),
        (radio, 0, Some(true), false),
        (before, 0, Some(true), false),
        (before, 100, Some(true), false),
    ] {
        let mut room = Room::new();
        let says = |room: &mut Room, state, words| {
            let mut turn = of_line("l-1", state, words).unwrap();
            turn.since_us = room.now;
            room.desk.talks(Some(turn));
        };
        if begins.is_none() {
            says(&mut room, TurnState::Speaking, None);
            says(&mut room, TurnState::Ended, None);
        }
        room.desk.ask(set(Ring::WakeUp), line("t")).unwrap();
        room.desk.judged(&verdict("l-1", false));
        room.steps(300);
        if let Some(state) = begins {
            says(&mut room, state, None);
            says(&mut room, TurnState::Ended, None);
            room.desk.judged(&verdict("l-1", false));
        }
        room.steps(read_after);
        says(&mut room, TurnState::Ended, words);
        room.steps(2_500);
        let case = (begins, read_after, words);
        let rang_s = rang_for(&room) as f64 / 24_000.0;
        assert_eq!(rang_s < 14.0, soon, "{case:?}: {rang_s}");
        assert!(
            room.told.last().unwrap().starts_with("set: Did"),
            "{case:?}"
        );
    }
}

/// Whoever sits up without a word is awake: seen to stir since the ring began, its words come once the telling that sounds is over. What was
/// seen before that tells nothing.
#[test]
fn a_wake_up_call_says_its_words_once_somebody_stirs() {
    for (since_it_began, soon) in [(true, true), (false, false)] {
        let mut room = Room::new();
        let before_us = room.now;
        assert!(!room.desk.rings_on());
        room.desk.ask(set(Ring::WakeUp), line("t")).unwrap();
        room.steps(300);
        assert!(room.desk.rings_on());
        let at_us = if since_it_began { room.now } else { before_us };
        room.desk.stirred(at_us);
        assert_eq!(room.desk.rings_on(), !soon);
        assert_eq!(room.steps(2_500), ["set: begun", "set: Did - - 8"]);
        let rang_s = rang_for(&room) as f64 / 24_000.0;
        assert_eq!(rang_s < 14.0, soon, "{rang_s}");
    }
}

/// Two people talk with each other, and pause for a moment. The lamp's own remark, asked as the mind asks it, doesn't begin
/// into that, and is over if they go on; a warning begins, and so does what somebody set.
#[test]
fn a_remark_never_begins_into_a_talk_between_others() {
    for (own, warns, rings, begins) in [
        (true, false, false, false),
        (true, true, false, true),
        (false, false, true, true),
    ] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.so_far(&so_far("l-1", Some(true)));
        room.desk
            .talks(of_line("l-1", TurnState::Pausing, Some(true)));
        let ask = Ask {
            own,
            warns,
            rings,
            whose: if rings { ActFor::Person } else { ActFor::Owed },
            ..waits("r")
        };
        room.desk.ask(ask, line("t-r")).unwrap();
        let told = room.steps(400);
        let first = if begins {
            "r: begun"
        } else {
            "r: Dropped others_are_talking - 0"
        };
        assert_eq!(told[0], first, "{own} {warns} {rings}");
    }
}

/// Smoke, and somebody talks on without a pause: the warning is said at once, whoever they talk to, and nobody has to
/// have judged that. A skill's other line waits for them.
#[test]
fn a_warning_waits_for_nobody_who_talks() {
    for (warns, said) in [(true, &["w: begun", "w: Did - - 8"][..]), (false, &[][..])] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        let ask = Ask {
            warns,
            rings: warns,
            whose: ActFor::Owed,
            by_us: 31 * S,
            ..waits("w")
        };
        room.desk.ask(ask, line("t-w")).unwrap();
        assert_eq!(room.steps(500), said, "{warns}");
    }
}

/// Into an answer of the lamp's too, in the middle of its sentence, played by the real player: it is heard within a third of
/// a second, whole, and that sentence is said once more. A remark of the lamp's own is over by it.
#[test]
fn a_warning_goes_before_what_the_lamp_says() {
    use pai_msgs::SpeakerPlay;
    let long =
        "Once upon a winter morning the old owl woke up in the snow and wondered. Then it slept.";
    for (remark, due) in [(false, 40), (false, 133), (false, 300), (true, 133)] {
        let mut desk = Desk::default();
        let mut player = pai_sound::player::Player::default();
        let story = Ask {
            own: remark,
            answers_nobody: remark,
            by_us: 90 * S,
            ..answer("story")
        };
        let words = piece("t-story", 1, long, Some(AnswerEnd::Whole));
        desk.ask(story, words).unwrap();
        let (mut heard, mut ends) = (Vec::new(), Vec::new());
        for tick in 0..4_000 {
            let now = S + tick * 10_000;
            if tick == due {
                let warning = Ask {
                    warns: true,
                    rings: true,
                    whose: ActFor::Owed,
                    by_us: now + 9 * S,
                    ..waits("smoke")
                };
                desk.ask(warning, line("t-smoke")).unwrap();
            }
            // What stands for its sound: each part its own number.
            for (id, first) in [("story", 1), ("smoke", 99)] {
                let Some(words) = desk.words(id) else {
                    continue;
                };
                while let Some((nth, text)) = words.to_ask() {
                    words.sound(nth, &vec![first + nth as i16; text.len() * 1_600]);
                    words.sounded(nth);
                }
            }
            if let Some(talk) = desk.sounding() {
                while let Some(block) = talk.way.due() {
                    let payload = block.header.block(&block.samples).unwrap();
                    let (play, samples) = SpeakerPlay::split(&payload).unwrap();
                    let samples = samples.chunks_exact(2);
                    let samples = samples.map(|s| i16::from_le_bytes([s[0], s[1]])).collect();
                    player.take(play, samples);
                    talk.way.taken(block);
                }
            }
            let mut block = [0; 240];
            player.fill(&mut block);
            player.given(block.len(), now);
            heard.extend(block);
            for played in player.sounded(0, now + 10_000) {
                desk.played(&played);
            }
            for event in desk.tell(now) {
                if let Tell::Over(end) = event {
                    ends.push((end.ask.id, end.outcome, end.why));
                }
            }
            if ends.len() == 2 {
                break;
            }
        }
        let first = heard.iter().position(|v| *v == 99).unwrap();
        let ms = first as u64 / 24 - due * 10;
        assert!(ms < 333, "{remark} {due}: {ms} ms");
        let its = "Hi there.".len() * 1_600;
        assert!(heard[first..first + its].iter().all(|v| *v == 99), "whole");
        let after: usize = heard[first + its..].iter().filter(|v| **v != 0).count();
        if remark {
            assert_eq!(ends[0], ("story".into(), Went::Cut, Some("outranked")));
            assert_eq!(after, 0);
        } else {
            let whole = |id: &str| (id.to_owned(), Went::Did, None);
            assert_eq!(ends, [whole("smoke"), whole("story")]);
            let before = heard[..first].iter().filter(|v| **v != 0).count();
            // All of it was heard, and where a sentence was broken, that once more.
            assert!(before + after > long.len() * 1_600, "{before} + {after}");
        }
        println!("due at {} ms: heard after {ms} ms", due * 10);
    }
}

/// Somebody talks on for 25 s: a skill's line isn't said over them, and is once they are done.
#[test]
fn a_skills_line_waits_for_whoever_is_talking() {
    let mut room = Room::new();
    room.desk.talks(of_line("l-1", TurnState::Speaking, None));
    let stuffy = Ask {
        whose: ActFor::Owed,
        by_us: 31 * S,
        ..waits("stuffy")
    };
    room.desk.ask(stuffy, line("t-stuffy")).unwrap();
    assert_eq!(room.steps(1_250), [""; 0], "over them");
    room.desk
        .talks(of_line("l-1", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-1", false));
    assert_eq!(room.steps(400)[0], "stuffy: begun");
}

/// A radio that was on already, or a noise with no word, keeps back no hello, and stops none that has begun.
#[test]
fn a_remark_waits_for_no_radio_and_no_noise() {
    for radio in [true, false] {
        for begun in [true, false] {
            let mut room = Room::new();
            let noise = |room: &mut Room| {
                let state = if radio {
                    TurnState::GoesOn
                } else {
                    TurnState::Speaking
                };
                room.desk
                    .talks(of_line("l-9", state, (!radio).then_some(false)));
            };
            if !begun {
                noise(&mut room);
            }
            let hello = Ask {
                own: true,
                whose: ActFor::Owed,
                ..waits("r")
            };
            room.desk.ask(hello, line("t-r")).unwrap();
            room.steps(4);
            if begun {
                noise(&mut room);
            }
            let told = room.steps(400);
            assert_eq!(told, ["r: begun", "r: Did - - 8"], "{radio} {begun}");
        }
    }
}

/// A timer rings while the lamp tells somebody a story, and others talk beside it: each time the story stands still, so its
/// sentence takes longer than the timer's words may wait for their beginning. They were given up four times over, 38 s long
/// (the lamp, 27 Dec, 21:40). They come at the end of that sentence, or once the story is over, whichever is first, and the
/// clock counts only from there.
#[test]
fn what_is_due_waits_for_the_end_of_the_sentence_and_no_clock_gives_it_up() {
    let sentence = "And so the old lamp went down to the harbour every evening to look at the boats and the birds there.";
    for (story, begins) in [
        ([sentence, sentence, sentence].join(" "), "in it"),
        (sentence.to_owned(), "behind it"),
    ] {
        let mut room = Room::new();
        let words = piece("t-story", 1, &story, Some(AnswerEnd::Whole));
        room.desk.ask(answer("story"), words).unwrap();
        room.steps(50);
        let due_us = room.now;
        let timer = Ask {
            asked_us: due_us,
            by_us: due_us + 8 * S,
            answers_nobody: true,
            rings: true,
            between: true,
            whose: ActFor::Person,
            ..answer("timer")
        };
        room.desk.ask(timer, line("t-timer")).unwrap();
        // Its sound is made while the story still sounds.
        let words = room.desk.words("timer").unwrap();
        while let Some((nth, text)) = words.to_ask() {
            words.sound(nth, &vec![9; text.len() * 1_600]);
            words.sounded(nth);
        }
        // Two seconds of theirs in every four, as long as the timer hasn't sounded.
        for n in 0..20 {
            let id = format!("l-other-{n}");
            room.desk.talks(of_line(&id, TurnState::Speaking, None));
            room.steps(100);
            room.desk.talks(of_line(&id, TurnState::Ended, Some(true)));
            room.desk.judged(&verdict(&id, false));
            if room
                .steps(100)
                .iter()
                .any(|told| told.starts_with("timer: "))
            {
                break;
            }
        }
        let told: Vec<_> = room.told.iter().map(String::as_str).collect();
        assert!(told.contains(&"timer: begun"), "{begins}: {told:?}");
        let over = told.iter().any(|told| told.starts_with("story: Did"));
        assert_eq!(over, begins == "behind it", "{told:?}");
    }
}

/// "Can you hear me?", and behind it lines of other voices, each for the lamp by its words (27 Dec, #13006): with no more
/// said of them they took the answer along three times. Left alone by them it begins once the first of them is over, before
/// that is judged, stands still for the next, which is known to be another's, and is said to its end.
#[test]
fn an_answer_that_a_line_leaves_alone_is_said_to_its_end() {
    let leaves = |line: &str, stays: &str| CallPause {
        leaves: Some(stays.to_owned()),
        ..so_far(line, None)
    };
    for (stays, said) in [(Some("l-1"), true), (Some("l-0"), false), (None, false)] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-2", TurnState::Speaking, None));
        room.desk.ask(for_somebody("a"), line("t-a")).unwrap();
        room.steps(10);
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        if let Some(stays) = stays {
            room.desk.so_far(&leaves("l-2", stays));
        }
        room.steps(4);
        assert_eq!(room.heard() > 0, said, "{stays:?}: before it is judged");
        if said {
            room.desk.talks(of_line("l-3", TurnState::Speaking, None));
            room.steps(20);
            let heard = room.heard();
            room.steps(20);
            assert_eq!(room.heard(), heard, "somebody speaks");
            room.desk
                .talks(of_line("l-3", TurnState::Ended, Some(true)));
            room.desk.so_far(&leaves("l-3", "l-1"));
            room.desk.judged(&verdict("l-3", true));
        }
        room.desk.judged(&verdict("l-2", true));
        let told = room.steps(400).join(", ");
        assert_eq!(told.contains("a: Did"), said, "{stays:?}: {told}");
        assert_eq!(told.contains("user_interrupted"), !said, "{told}");
    }
}

/// The lamp is put to sleep in the very moment in which a line begins: the speaker has its first sound, and nobody has told
/// the desk yet that it is heard. It is said to its end, as one that began a moment before. One that hasn't gone out isn't said.
#[test]
fn a_line_whose_first_sound_is_out_is_said_to_its_end() {
    let sleeps = GateMaySay {
        may: MaySay::Set,
        ends_before_us: None,
    };
    for (out, told) in [
        (true, vec!["a: begun", "a: Did - - 8"]),
        (false, vec!["a: Dropped shut pai-gate 0"]),
    ] {
        let mut room = Room::new();
        room.desk.ask(waits("a"), line("t-a")).unwrap();
        let words = room.desk.sounding().unwrap();
        while let Some((nth, text)) = words.to_ask() {
            words.sound(nth, &vec![9; text.len() * 1_600]);
            words.sounded(nth);
        }
        if out {
            let block = words.way.due().unwrap();
            room.speaker.comes(&block);
            words.way.taken(block);
        }
        room.desk.may_say(sleeps.clone());
        assert_eq!(room.steps(300), told);
    }
}

/// The caller goes on, and it isn't known yet whom that was for. However many lines another voice says behind it, the answer waits
/// for the caller's, and for none of theirs.
#[test]
fn the_callers_open_line_is_waited_for_behind_anothers_lines() {
    for others in 0..4 {
        let mut room = Room::new();
        for line in ["l-1", "l-2"] {
            room.desk.talks(of_line(line, TurnState::Speaking, None));
            room.desk.talks(of_line(line, TurnState::Ended, Some(true)));
        }
        room.desk.judged(&verdict("l-1", true));
        for n in 0..others {
            let id = format!("o-{n}");
            room.desk.talks(of_line(&id, TurnState::Speaking, None));
            room.desk.talks(of_line(&id, TurnState::GoesOn, Some(true)));
            room.desk.talks(of_line(&id, TurnState::Ended, Some(true)));
        }
        let ask = Ask {
            whose: ActFor::Person,
            ..answer("a")
        };
        room.desk.ask(ask, line("t-a")).unwrap();
        assert!(room.steps(40).is_empty(), "{others} lines of another");
        room.desk.judged(&verdict("l-2", false));
        assert!(!room.steps(40).is_empty(), "{others} lines of another");
    }
}

/// Somebody was in need, and that is over in a way that brings no word of that very line behind the verdict: things ring again.
#[test]
fn what_rings_is_let_go_however_that_answer_ended() {
    let due = Ask {
        answers_nobody: true,
        rings: true,
        cause: Some("due-1".to_owned()),
        ..answer("d")
    };
    let care = |line: &str, open: bool| CallVerdict {
        care: true,
        ..verdict(line, open)
    };
    let over = |line: &str| {
        let over =
            json!({"id": "d-1", "cause": "line", "cause_id": line, "said": true, "over": "whole"});
        serde_json::from_value::<MindDecision>(over).unwrap()
    };
    let mut held = Vec::new();
    for how in ["answered before the verdict", "stopped", "a newer line"] {
        let mut room = Room::new();
        let said = |room: &mut Room, line: &str| {
            room.desk.talks(of_line(line, TurnState::Speaking, None));
            room.desk.talks(of_line(line, TurnState::Ended, Some(true)));
        };
        said(&mut room, "l-1");
        match how {
            // Words of harm are answered at once, and the judge of a line said to somebody else may take longer than that answer.
            "answered before the verdict" => {
                room.desk.ask(answer("a"), line("t-a")).unwrap();
                assert_eq!(room.steps(300), ["a: begun", "a: Did - - 8"]);
                room.desk.decided(&over("l-1"));
                room.desk.judged(&care("l-1", false));
            }
            // Before any of the answer was here.
            "stopped" => {
                room.desk.judged(&care("l-1", true));
                said(&mut room, "l-2");
                room.desk.judged(&CallVerdict {
                    kind: Some(CallKind::Stop),
                    ..verdict("l-2", false)
                });
            }
            // The mind answers the newer one, and doesn't name the older.
            _ => {
                room.desk.judged(&care("l-1", true));
                said(&mut room, "l-2");
                room.desk.judged(&verdict("l-2", true));
                let cause = Some("l-2".to_owned());
                let ask = Ask {
                    cause,
                    ..answer("b")
                };
                room.desk.ask(ask, line("t-b")).unwrap();
                room.steps(300);
                room.desk.decided(&over("l-2"));
            }
        }
        room.steps(3000);
        if room.desk.ask(due.clone(), line("t-d")).is_err() {
            held.push(how);
        }
    }
    assert!(held.is_empty(), "it never rings again: {held:?}");
}

/// The same, and the other line is judged before the one that was answered at once; or that one is somebody else's by its
/// verdict, as words of need are answered whoever they were said to.
#[test]
fn an_answer_begun_before_its_verdict_stays_named_whichever_line_is_judged_first() {
    let decision = |over: bool| -> MindDecision {
        let mut told: MindDecision = serde_json::from_value(
            json!({"id": "l-1", "cause": "line", "cause_id": "l-1", "said": true}),
        )
        .unwrap();
        told.over = over.then_some(pai_msgs::AnswerOver::Whole);
        told
    };
    for to_the_lamp in [true, false] {
        let mut room = Room::new();
        room.desk.decided(&decision(false));
        for (line, ended_us, open) in [("l-2", 2 * S, true), ("l-1", S, to_the_lamp)] {
            room.desk.judged(&CallVerdict {
                ended_us: Some(ended_us),
                ..verdict(line, open)
            });
            assert_eq!(room.desk.answers(), Some(("l-1", true)), "{line}");
        }
        room.desk.decided(&decision(true));
        assert_eq!(room.desk.answers(), Some(("l-2", true)));
    }
}

/// "Careful, the cup!", as `pai-mind` asks for it. A "stop" they began to say before they had heard any of it was for something
/// else, however late it is judged, and whoever says it first, the gate or the mind; so was a press. No line said to the lamp
/// ends it, before it begins or into it. A stop said into it was for it.
#[test]
fn a_warning_is_heard_whole_unless_they_stop_it() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum By {
        Gate,
        Mind,
        Wait,
        NoMind,
        Press,
        /// No stop: a line to the lamp.
        Line,
    }
    let ends = |room: &mut Room, by: By| {
        let said = room.now;
        let line = "l-2";
        if by == By::Line {
            room.desk.talks(of_line(line, TurnState::Ended, Some(true)));
            room.desk.judged(&verdict(line, true));
            return;
        }
        if by == By::Mind {
            // The line is open still: it is judged as of now.
            room.desk.judged(&CallVerdict {
                kind: Some(CallKind::Stop),
                at_us: said,
                ..verdict(line, false)
            });
        }
        let (id, by) = match by {
            By::Wait => (format!("wait-{line}"), StopBy::Wait),
            By::NoMind => (format!("heard-{said}"), StopBy::Said),
            By::Press => ("touch-1".to_owned(), StopBy::Touch),
            _ => (line.to_owned(), StopBy::Said),
        };
        room.desk.stop(&GateStop {
            id,
            by,
            at_us: said,
            said_us: Some(said),
        });
    };
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Begins {
        /// What they do is over before its first sound.
        Behind,
        /// While they say it.
        During,
        Before,
    }
    let whole = ["w: begun", "w: Did - - 8"];
    for warns in [true, false] {
        for by in [
            By::Gate,
            By::Mind,
            By::Wait,
            By::NoMind,
            By::Press,
            By::Line,
        ] {
            for begins in [Begins::Behind, Begins::During, Begins::Before] {
                let mut room = Room::new();
                let its = Ask {
                    own: true,
                    answers_nobody: true,
                    whose: ActFor::Owed,
                    asked_us: room.now,
                    by_us: room.now + 3 * S,
                    warns,
                    ..waits("w")
                };
                let talks = |room: &mut Room| {
                    let mut turn = of_line("l-2", TurnState::Speaking, None).unwrap();
                    turn.since_us = room.now;
                    room.desk.talks(Some(turn));
                };
                room.steps(2);
                if begins != Begins::Before {
                    talks(&mut room);
                }
                room.steps(2);
                room.desk.ask(its, line("t-w")).unwrap();
                if begins != Begins::Behind {
                    room.steps(4);
                }
                if begins == Begins::Before {
                    talks(&mut room);
                    room.steps(1);
                }
                ends(&mut room, by);
                let told = room.steps(400).to_vec();
                // One moment and no line: whatever of it they had by then they had heard.
                let at_once = [By::NoMind, By::Press].contains(&by) && begins != Begins::Behind;
                let its_stop = by != By::Line && begins == Begins::Before;
                let goes_on = warns && !at_once && !its_stop;
                assert_eq!(
                    told == whole,
                    goes_on,
                    "{by:?}, {begins:?}, {warns}: {told:?}"
                );
            }
        }
    }
}

/// The same remark, let in by the mind beside people who talk to each other: a hello to whoever has just come. It waits for no line that is known to be
/// said to others; for one that nobody can tell of yet, and for a call, it waits as any remark.
#[test]
fn a_hello_let_in_waits_for_no_line_said_to_others_but_for_all_that_may_be_for_the_lamp() {
    for (beside_talk, others, called, begins) in [
        (true, Some(true), false, true),
        (false, Some(true), false, false),
        (true, None, false, false),
        (true, Some(false), false, false),
        (true, Some(true), true, false),
    ] {
        let mut room = Room::new();
        room.desk.talks(of_line("l-1", TurnState::Speaking, None));
        room.desk.so_far(&so_far("l-1", others));
        if called {
            room.desk.judged(&early("l-1"));
        }
        let hello = Ask {
            own: true,
            whose: ActFor::Owed,
            beside_talk,
            ..waits("r")
        };
        room.desk.ask(hello, line("t-r")).unwrap();
        let first = if begins {
            "r: begun"
        } else {
            "r: Dropped others_are_talking - 0"
        };
        let what = format!("{beside_talk} {others:?} {called}");
        assert_eq!(room.steps(400)[0], first, "{what}");
    }
}

/// A long answer to `l-1`, begun on `desk`: twenty seconds and more of sound.
fn lite_room(desk: Desk) -> Room {
    let long = "The first train leaves at seven, the next one an hour later, and the last one just before midnight. \
                On Sundays the first one leaves at nine, and there is no last one at all, so plan the trip home early. \
                On holidays they run as on Sundays, and in the summer there is one more train at ten at night.";
    let mut room = Room {
        desk,
        ..Room::new()
    };
    let words = piece("t-a", 1, long, Some(AnswerEnd::Whole));
    room.desk.ask(for_somebody("a"), words).unwrap();
    assert_eq!(room.steps(4), ["a: begun"]);
    room
}

/// `line` begun over the answer, now.
fn over_it(room: &Room, line: &str, state: TurnState, words: Option<bool>) -> Option<HearingTurn> {
    Some(HearingTurn {
        line: line.to_owned(),
        words,
        ..turn(state, room.now)
    })
}

/// Whether the answer goes on over `n` steps.
fn goes_on(room: &mut Room, n: usize) -> bool {
    let heard = room.heard();
    room.steps(n);
    room.heard() > heard
}

/// The gate holds for a word that may be a stop.
fn maybe_stop() -> GateHold {
    GateHold {
        scopes: vec!["move".to_owned()],
        why: Some(GateHold::MAYBE_STOP.to_owned()),
        word_us: Some(2 * S),
        told_to_wait: None,
    }
}

/// On the ReSpeaker Lite (#13224) a line with no word yet, begun over the lamp's own voice, is what is left of that voice:
/// the answer plays on through it, and through its end with no word. Off the Lite the same line stands it still, as ever
/// (`an_answer_goes_on_once_the_sound_beside_it_is_known_to_have_no_word`).
#[test]
fn on_the_lite_a_wordless_line_over_its_voice_stands_nothing_still() {
    for lite in [true, false] {
        let desk = if lite {
            Desk::on_a_lite()
        } else {
            Desk::default()
        };
        let mut room = lite_room(desk);
        let turn = over_it(&room, "l-2", TurnState::Speaking, None);
        room.desk.talks(turn);
        room.steps(10);
        assert_eq!(goes_on(&mut room, 10), lite, "speaking, lite {lite}");
        for state in [TurnState::Pausing, TurnState::Resumed, TurnState::Ended] {
            room.desk.talks(of_line("l-2", state, None));
            room.steps(10);
            assert_eq!(goes_on(&mut room, 10), lite, "{state:?}, lite {lite}");
        }
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(false)));
        assert!(goes_on(&mut room, 20), "no word: it goes on, lite {lite}");
        assert!(!room.desk.asks[0].spoken_over, "nobody spoke over it");
        let told = room.steps(3_000);
        assert!(told[1].starts_with("a: Did"), "{told:?}");
    }
}

/// On the Lite a word in that line stands the answer still at once and marks it spoken over: its sentence is begun once
/// more if the line was for somebody else, and the line ends it if it was for the lamp, as off the Lite.
#[test]
fn on_the_lite_a_word_over_its_voice_stands_it_still_and_cuts_it_as_before() {
    for for_it in [false, true] {
        let mut room = lite_room(Desk::on_a_lite());
        let turn = over_it(&room, "l-2", TurnState::Speaking, None);
        room.desk.talks(turn);
        assert!(goes_on(&mut room, 20), "no word yet");
        room.desk
            .talks(of_line("l-2", TurnState::Speaking, Some(true)));
        assert!(room.desk.asks[0].spoken_over, "a word was said over it");
        room.steps(10);
        assert!(!goes_on(&mut room, 20), "it stands still at the word");
        room.desk
            .talks(of_line("l-2", TurnState::Ended, Some(true)));
        assert!(!goes_on(&mut room, 20), "until the line is judged");
        room.desk.judged(&verdict("l-2", for_it));
        let told = room.steps(3_000);
        let end = if for_it {
            "a: Cut user_interrupted person"
        } else {
            "a: Did"
        };
        assert!(told[1].starts_with(end), "{for_it} {told:?}");
    }
}

/// On the Lite a line over its voice that may have called the lamp ("nearly had its name", Jerry's 175 and 176) stands
/// it still only once it has a word.
#[test]
fn on_the_lite_a_line_that_may_have_called_it_stands_it_still_at_a_word() {
    let mut room = lite_room(Desk::on_a_lite());
    let turn = over_it(&room, "l-2", TurnState::Speaking, None);
    room.desk.talks(turn);
    room.desk.judged(&early("l-2"));
    assert!(goes_on(&mut room, 20), "no word yet");
    room.desk
        .talks(of_line("l-2", TurnState::Pausing, Some(true)));
    room.steps(10);
    assert!(!goes_on(&mut room, 20), "a word: it waits for the verdict");
}

/// "Lamp, stop." over its voice on the Lite: the gate's stop ends the answer while it plays on, with no stand-still
/// before it.
#[test]
fn on_the_lite_a_stop_over_the_lamps_voice_stops_it_with_no_yield() {
    let mut room = lite_room(Desk::on_a_lite());
    let turn = over_it(&room, "l-2", TurnState::Speaking, None);
    room.desk.talks(turn);
    assert!(goes_on(&mut room, 20), "no yield");
    let now = room.now;
    room.desk.stop(&GateStop {
        id: "l-2".to_owned(),
        by: StopBy::Said,
        at_us: now,
        said_us: Some(now),
    });
    let heard = room.heard();
    let told = room.steps(40).to_vec();
    assert!(told[1].starts_with("a: Cut stopped person"), "{told:?}");
    assert!(
        room.heard() - heard <= 2 * crate::way::BLOCK as u64,
        "what the speaker had only"
    );
    // The stop model heard it first: the line stands the answer still as ever, and the mind's stop verdict ends it.
    let mut room = lite_room(Desk::on_a_lite());
    room.desk.hold(Some(maybe_stop()));
    let turn = over_it(&room, "l-2", TurnState::Speaking, None);
    room.desk.talks(turn);
    room.steps(10);
    assert!(!goes_on(&mut room, 20), "a stop may be in it");
    room.desk
        .talks(of_line("l-2", TurnState::Ended, Some(false)));
    assert!(!goes_on(&mut room, 20), "it waits for the verdict");
    room.desk.judged(&CallVerdict {
        kind: Some(CallKind::Stop),
        ended_us: Some(room.now),
        ..verdict("l-2", false)
    });
    let told = room.steps(20);
    assert!(told[1].starts_with("a: Cut stopped person"), "{told:?}");
}

/// After a stop over its voice on the Lite, the next ask, said with the lamp quiet, is judged and owed its answer as ever.
#[test]
fn on_the_lite_the_ask_after_a_stop_over_the_lamps_voice_is_judged() {
    let mut room = lite_room(Desk::on_a_lite());
    let turn = over_it(&room, "l-2", TurnState::Speaking, None);
    room.desk.talks(turn);
    room.steps(10);
    let now = room.now;
    room.desk.stop(&GateStop {
        id: "l-2".to_owned(),
        by: StopBy::Said,
        at_us: now,
        said_us: Some(now),
    });
    room.steps(40);
    assert_eq!(room.desk.sounds(), None);
    room.desk.talks(None);
    let turn = over_it(&room, "l-3", TurnState::Speaking, Some(true));
    room.desk.talks(turn);
    room.desk
        .talks(of_line("l-3", TurnState::Ended, Some(true)));
    room.desk.judged(&verdict("l-3", true));
    assert_eq!(room.desk.answers(), Some(("l-3", true)));
    assert_eq!(room.desk.state(), Voice::Thinking);
}

/// On the Lite a line the stop model held for, and that was no stop, lets the answer go on to its end.
#[test]
fn on_the_lite_a_line_over_the_lamps_voice_that_is_no_stop_leaves_it_playing() {
    let mut room = lite_room(Desk::on_a_lite());
    room.desk.hold(Some(maybe_stop()));
    let turn = over_it(&room, "l-2", TurnState::Speaking, None);
    room.desk.talks(turn);
    room.steps(10);
    room.desk
        .talks(of_line("l-2", TurnState::Ended, Some(false)));
    room.desk.judged(&CallVerdict {
        settled: false,
        ..verdict("l-2", false)
    });
    room.desk.hold(None);
    assert!(goes_on(&mut room, 20), "no stop: it goes on");
    let told = room.steps(3_000);
    assert!(told[1].starts_with("a: Did"), "{told:?}");
}

/// lamp-9e5f (Jerry, a Lite) at 14:34:22 on 31 Dec: one answer stood still in the lines 172 to 178, each begun over its
/// voice and settled with no word ("not called"). Each is open as long as the journal has it, with a second between.
/// How long the answer stands still, by the old rule and on the Lite.
#[test]
fn jerrys_wordless_lines_at_14_34_stand_the_answer_still_on_the_lite_no_more() {
    const OPEN_MS: [u64; 7] = [740, 2_730, 300, 440, 2_760, 670, 1_710];
    let still_ms = |desk: Desk| {
        let mut room = lite_room(desk);
        let mut still = 0;
        for (n, open_ms) in OPEN_MS.into_iter().enumerate() {
            let line = format!("l-{}", 172 + n);
            let turn = over_it(&room, &line, TurnState::Speaking, None);
            room.desk.talks(turn);
            for _ in 0..open_ms / 20 {
                room.step();
                still += u64::from(room.desk.stands_still()) * 20;
            }
            room.desk
                .talks(of_line(&line, TurnState::Ended, Some(false)));
            room.desk.judged(&verdict(&line, false));
            room.steps(50);
            room.desk.talks(None);
        }
        assert_eq!(room.desk.sounds(), Some("a"), "it isn't over");
        still
    };
    let (before, after) = (still_ms(Desk::default()), still_ms(Desk::on_a_lite()));
    println!(
        "Jerry 14:34, 7 wordless lines over its voice: stood still {before} ms before, {after} ms on the Lite"
    );
    assert_eq!(before, OPEN_MS.iter().map(|ms| ms / 20 * 20).sum::<u64>());
    assert_eq!(after, 0);
}

/// Any lamp (contract 0.616, #13224): a line over its voice that may be what is left of that voice stands nothing still, from
/// its beginning to its settling with no word, also where it may have called the lamp. One that is surely somebody does.
#[test]
fn a_faint_line_over_its_voice_stands_nothing_still_until_a_word() {
    for faint in [true, false] {
        let as_told = |turn: Option<HearingTurn>| turn.map(|turn| HearingTurn { faint, ..turn });
        let mut room = lite_room(Desk::default());
        let turn = over_it(&room, "l-2", TurnState::Speaking, None);
        room.desk.talks(as_told(turn));
        room.steps(10);
        assert_eq!(goes_on(&mut room, 10), faint, "speaking, faint {faint}");
        room.desk.judged(&early("l-2"));
        room.steps(10);
        assert_eq!(goes_on(&mut room, 10), faint, "called, faint {faint}");
        for (state, words) in [
            (TurnState::Pausing, None),
            (TurnState::Resumed, None),
            (TurnState::Ended, None),
        ] {
            room.desk.talks(as_told(of_line("l-2", state, words)));
            room.steps(10);
            assert_eq!(goes_on(&mut room, 10), faint, "{state:?}, faint {faint}");
        }
        let end = of_line("l-2", TurnState::Ended, Some(false));
        room.desk.talks(as_told(end));
        room.desk.judged(&verdict("l-2", false));
        assert!(goes_on(&mut room, 20), "no word: it goes on");
        let told = room.steps(3_000);
        assert!(told[1].starts_with("a: Did"), "{told:?}");
    }
}

/// Whoever begins faintly and then speaks up, or says a word, is given way to at once; and a stop that may be in it is waited
/// for as ever, however faint.
#[test]
fn a_faint_line_that_turns_out_to_be_somebody_stands_it_still_at_once() {
    let faint = |state, words| {
        of_line("l-2", state, words).map(|turn| HearingTurn {
            faint: true,
            ..turn
        })
    };
    for speaks_up in [true, false] {
        let mut room = lite_room(Desk::default());
        let turn = over_it(&room, "l-2", TurnState::Speaking, None);
        room.desk.talks(turn.map(|turn| HearingTurn {
            faint: true,
            ..turn
        }));
        assert!(goes_on(&mut room, 20), "nobody yet");
        room.desk.talks(if speaks_up {
            of_line("l-2", TurnState::Speaking, None)
        } else {
            faint(TurnState::Speaking, Some(true))
        });
        room.steps(10);
        assert!(!goes_on(&mut room, 20), "speaks up {speaks_up}");
        room.desk.talks(faint(TurnState::Ended, Some(true)));
        room.desk.judged(&verdict("l-2", true));
        let told = room.steps(3_000);
        assert!(
            told[1].starts_with("a: Cut user_interrupted person"),
            "{told:?}"
        );
    }
    let mut room = lite_room(Desk::default());
    room.desk.hold(Some(maybe_stop()));
    let turn = over_it(&room, "l-2", TurnState::Speaking, None);
    room.desk.talks(turn.map(|turn| HearingTurn {
        faint: true,
        ..turn
    }));
    room.steps(10);
    assert!(!goes_on(&mut room, 20), "a stop may be in it");
}
