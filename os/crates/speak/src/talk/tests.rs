use super::*;
use crate::stand_in::Sound;

fn piece(n: u32, text: &str, ended: Option<AnswerEnd>) -> TalkPiece {
    TalkPiece {
        whole_so_far: false,
        unbroken: false,
        talk: "t-1".to_owned(),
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

fn mark(id: &str, at: u32, voice: Option<&str>) -> WordMark {
    WordMark {
        id: id.to_owned(),
        at,
        voice: voice.map(str::to_owned),
        holds: false,
    }
}

const WHOLE: Option<AnswerEnd> = Some(AnswerEnd::Whole);
const FAILED: Option<AnswerEnd> = Some(AnswerEnd::Failed);
/// How long each character of an asked part sounds here, in samples.
const LONG: usize = 1_601;

/// A talk, its service and the speaker, a step of 20 ms at a time.
struct Scene {
    talk: Talk,
    speaker: Sound,
    /// The parts asked and not sounded, the newest answered first.
    asked: Vec<(usize, String)>,
    /// Every part asked, as it was asked.
    all: Vec<String>,
    begun: Vec<String>,
    now: u64,
}

impl Scene {
    fn new() -> Self {
        Self {
            talk: Talk::new("say-1"),
            speaker: Sound::default(),
            asked: Vec::new(),
            all: Vec::new(),
            begun: Vec::new(),
            now: 0,
        }
    }

    fn ask(&mut self) {
        while let Some((nth, words)) = self.talk.to_ask() {
            self.all.push(words.clone());
            self.asked.push((nth, words));
        }
    }

    /// The service answers all it was asked, the last first: each part a value of its own.
    fn sound(&mut self) {
        self.ask();
        while let Some((nth, words)) = self.asked.pop() {
            let sound = vec![nth as i16 + 1; letters(&words) * LONG];
            sound
                .chunks(700)
                .for_each(|some| self.talk.sound(nth, some));
            self.talk.sounded(nth);
            // What it may ask now that this one is made.
            if self.asked.is_empty() {
                self.ask();
            }
        }
    }

    fn step(&mut self) {
        let mut before = None;
        while let Some(block) = self
            .talk
            .way
            .due()
            .filter(|due| Some(due) != before.as_ref())
        {
            let told = self.speaker.comes(&block);
            self.talk.way.taken(block.clone());
            before = Some(block);
            told.iter().for_each(|told| self.told(told));
        }
        let told = self.speaker.plays();
        told.iter().for_each(|told| self.told(told));
        self.now += 1;
    }

    fn told(&mut self, played: &SpeakerPlayed) {
        self.begun
            .extend(self.talk.played(played).into_iter().map(|(id, _)| id));
    }

    fn end(&mut self) -> End {
        for _ in 0..5_000 {
            if let Some(end) = self.talk.ended() {
                return end;
            }
            self.step();
        }
        panic!("it never ended: {:?}", self.talk);
    }

    /// Which part each sample heard was of, without repeats.
    fn heard(&self) -> Vec<i16> {
        let mut parts: Vec<i16> = self
            .speaker
            .have
            .chunks(2)
            .map(|two| i16::from_le_bytes([two[0], two[1]]))
            .collect();
        parts.dedup();
        parts
    }
}

/// The parts are asked two at a time, answered in any order, and heard in theirs, each word once.
#[test]
fn a_talk_is_heard_in_order_whatever_the_service_answers_first() {
    let mut scene = Scene::new();
    let text = "It is warm and sunny. Take a hat! Bye.";
    for (n, c) in text.split_inclusive(' ').enumerate() {
        let n = n as u32 + 1;
        assert_eq!(scene.talk.take(piece(n, c, None)), Ok(()));
        // The same one again: its asker didn't hear that it was taken.
        assert_eq!(scene.talk.take(piece(n, c, None)), Ok(()));
    }
    let next = text.split(' ').count() as u32 + 1;
    assert_eq!(
        scene.talk.take(piece(next + 1, "x", None)),
        Err(Refused::Missing)
    );
    assert_eq!(scene.talk.take(piece(next, "", WHOLE)), Ok(()));
    assert_eq!(
        scene.talk.take(piece(next + 1, "x", None)),
        Err(Refused::Over)
    );
    scene.sound();
    assert_eq!(
        scene.all,
        ["It is warm and ", "sunny. ", "Take a hat! ", "Bye."]
    );
    let end = scene.end();
    let heard = letters(text) as u32;
    assert_eq!(
        end,
        End {
            how: How::Whole,
            heard
        }
    );
    assert_eq!(scene.heard(), [1, 2, 3, 4]);
}

/// Words with no sentence's end are held for more, until the writer says they are whole for now: then they are asked at
/// once, and the talk stays open for more.
#[test]
fn words_whole_for_now_are_said_before_the_talk_ends() {
    let mut scene = Scene::new();
    scene.talk.take(piece(1, "Done", None)).unwrap();
    scene.talk.take(piece(2, " ", None)).unwrap();
    scene.ask();
    assert!(scene.all.is_empty(), "held for more: {:?}", scene.all);
    let whole = TalkPiece {
        whole_so_far: true,
        ..piece(3, "", None)
    };
    whole.check().unwrap();
    scene.talk.take(whole).unwrap();
    scene.ask();
    assert_eq!(scene.all, ["Done "]);
    scene.talk.take(piece(4, "It's on.", WHOLE)).unwrap();
    scene.ask();
    assert_eq!(scene.all, ["Done ", "It's on."]);
}

/// Words come as they are written: it is quiet between them, and it isn't over.
/// A blank line stands before the look back, and what comes after it has a mark: its place is counted over all that was written.
#[test]
fn a_mark_behind_a_blank_line_keeps_its_place() {
    let mut scene = Scene::new();
    scene.talk.take(piece(1, "Done.\n\n", None)).unwrap();
    let whole = TalkPiece {
        whole_so_far: true,
        ..piece(2, "", None)
    };
    scene.talk.take(whole).unwrap();
    let marked = TalkPiece {
        marks: vec![mark("m-1", 7, Some("happy"))],
        ..piece(3, "It is on.", WHOLE)
    };
    scene.talk.take(marked).unwrap();
    scene.ask();
    assert_eq!(scene.all.concat(), "Done.\n\n[happy] It is on.");
}

#[test]
fn a_talk_still_being_written_is_not_over() {
    let mut scene = Scene::new();
    scene
        .talk
        .take(piece(1, "One two three four ", None))
        .unwrap();
    scene.sound();
    for _ in 0..2_000 {
        scene.step();
    }
    assert_eq!(scene.talk.ended(), None);
    // To its very end, though nothing follows yet.
    assert_eq!(scene.talk.way.heard() as usize, 15 * LONG);
    scene.talk.take(piece(2, "five.", WHOLE)).unwrap();
    scene.sound();
    assert_eq!(
        scene.end(),
        End {
            how: How::Whole,
            heard: 20
        }
    );
}

/// Stopped inside a part: what was heard ends with the last whole word, and nothing more is asked.
#[test]
fn a_stopped_talk_says_how_far_it_was_heard() {
    let mut scene = Scene::new();
    scene
        .talk
        .take(piece(
            1,
            "One two three four five six seven eight. Nine.",
            None,
        ))
        .unwrap();
    scene.sound();
    // Past the first part's 15 letters and into the second's.
    while scene.talk.way.heard() < (15 * LONG + 10 * LONG) as u64 {
        scene.step();
    }
    scene.talk.stop();
    let end = scene.end();
    assert_eq!(end.how, How::Cut);
    assert_eq!(end.heard as usize, letters("One two three four five six"));
    assert_eq!(scene.talk.to_ask(), None);
    assert_eq!(scene.talk.take(piece(2, "x", None)), Err(Refused::Over));
    assert_eq!(scene.talk.left(), (vec![], PhrasesEnd::Cut));
}

/// The writer went, or a part can't be made into sound: what was whole before it is said, and the
/// talk has failed. No sentence is left out in the middle.
#[test]
fn a_talk_that_fails_says_what_came_before() {
    let mut gone = Scene::new();
    gone.talk
        .take(piece(1, "Here it is. And then I", None))
        .unwrap();
    gone.talk.take(piece(2, "", FAILED)).unwrap();
    gone.sound();
    assert_eq!(
        gone.end(),
        End {
            how: How::Failed,
            heard: 9
        }
    );
    assert_eq!(gone.all, ["Here it is. "]);

    let mut lost = Scene::new();
    lost.talk.take(piece(1, "One. Two. Three.", WHOLE)).unwrap();
    lost.ask();
    lost.talk.lost(1);
    for nth in [2, 0] {
        lost.talk.sound(nth, &[7; 20_000]);
        lost.talk.sounded(nth);
    }
    assert_eq!(
        lost.end(),
        End {
            how: How::Failed,
            heard: 4
        }
    );
    assert_eq!(lost.heard(), [7]);

    // Not one word of it: it still ends.
    let mut none = Scene::new();
    none.talk.take(piece(1, "", FAILED)).unwrap();
    assert_eq!(
        none.end(),
        End {
            how: How::Failed,
            heard: 0
        }
    );
}

/// The service breaks off within a sentence (Rebrand, 30 Dec, #13196): the words of it that were heard were heard, as they are
/// where the speaker fails there. Nothing of it is asked again, and nothing of it is begun once more.
#[test]
fn what_was_heard_of_a_part_that_broke_off_counts() {
    for (text, first) in [("Hi there. Bye.", 0), ("One. Hi there. Bye.", 4)] {
        let nth = usize::from(first > 0);
        let mut scene = Scene::new();
        scene.talk.take(piece(1, text, WHOLE)).unwrap();
        scene.ask();
        if nth > 0 {
            scene.talk.sound(0, &[1; 4 * LONG]);
            scene.talk.sounded(0);
        }
        // "Hi", and some of what follows it.
        scene.talk.sound(nth, &[2; 4 * LONG]);
        scene.talk.lost(nth);
        scene.ask();
        assert_eq!(scene.all.len(), 2, "asked again");
        let how = How::Failed;
        let heard = first + 2;
        assert_eq!(scene.end(), End { how, heard }, "{text}");
        let sounds: &[i16] = if nth > 0 { &[1, 2] } else { &[2] };
        assert_eq!(scene.heard(), sounds);
    }

    // Ahead of its turn nobody has heard any of it.
    let mut ahead = Scene::new();
    ahead.talk.take(piece(1, "One. Two.", WHOLE)).unwrap();
    ahead.ask();
    ahead.talk.sound(1, &[2; LONG]);
    ahead.talk.lost(1);
    ahead.talk.sound(0, &[1; 4 * LONG]);
    ahead.talk.sounded(0);
    let how = How::Failed;
    assert_eq!(ahead.end(), End { how, heard: 4 });
    assert_eq!(ahead.heard(), [1]);
}

/// A phrase is told as it begins to sound, at most a quarter of a second before, and how it is said
/// stands in brackets in its own sentence alone.
#[test]
fn a_marked_phrase_is_told_as_it_sounds() {
    let mut scene = Scene::new();
    let words = "Lean in now please. I have a secret. All day.";
    let mut first = piece(1, words, WHOLE);
    let at = |phrase| words.find(phrase).unwrap() as u32;
    first.marks = vec![
        mark("late", at("All"), None),
        mark("hush", at("I have"), Some("whispers")),
        mark("start", 0, None),
        mark("after", 900, None),
    ];
    scene.talk.take(first).unwrap();
    scene.sound();
    assert_eq!(scene.all[1], "[whispers] I have a secret. ");
    let secret = letters("Lean in now please. ") * LONG;
    while scene.begun.len() < 2 {
        scene.step();
    }
    assert_eq!(scene.begun, ["start", "hush"]);
    let ahead = secret as u64 - scene.talk.way.heard();
    assert!(ahead <= 6_000, "told {ahead} samples before");
    let end = scene.end();
    assert_eq!(end.heard as usize, letters(words));
    assert_eq!(scene.begun, ["start", "hush", "late"]);
    assert_eq!(
        scene.talk.left(),
        (vec!["after".to_owned()], PhrasesEnd::Done)
    );
}

/// A service counts what it is asked at once: the part whose sound comes, and the next.
#[test]
fn a_long_story_is_asked_for_as_its_sound_comes() {
    let mut talk = Talk::new("a");
    let text = "One is here now. Two is here now. Three is here now. Four is here now.";
    let piece = serde_json::json!({"talk": "t", "n": 1, "text": text, "ended": "whole"});
    talk.take(serde_json::from_value(piece).unwrap()).unwrap();
    let asked = |talk: &mut Talk| std::iter::from_fn(|| talk.to_ask()).count();
    assert_eq!(asked(&mut talk), 2);
    assert_eq!(asked(&mut talk), 0);
    // The next one's is all there before the first's: still two that aren't done with.
    talk.sounded(1);
    assert_eq!(asked(&mut talk), 0);
    talk.sounded(0);
    assert_eq!(asked(&mut talk), 2);
}

/// Whoever listens for a word knows when the lamp says it itself: each part is told before any of it
/// is heard, and with its end once all its sound is there.
#[test]
fn what_it_says_is_told_with_its_place_before_it_sounds() {
    let mut talk = Talk::new("say-1");
    let text = "The owl said stop. Then it slept.";
    talk.take(piece(1, text, WHOLE)).unwrap();
    assert!(talk.saying("say-1").is_empty());
    let mut parts = Vec::new();
    while let Some((nth, words)) = talk.to_ask() {
        talk.sound(nth, &[1; 480]);
        parts.push((nth, words));
    }
    let told = talk.saying("say-1");
    assert_eq!(told.len(), 1, "where the second begins isn't known yet");
    assert_eq!((told[0].from, told[0].to), (0, None));
    assert_eq!(talk.way.heard(), 0);
    for (nth, _) in &parts {
        talk.sounded(*nth);
    }
    let told = talk.saying("say-1");
    let places: Vec<_> = told.iter().map(|one| (one.from, one.to)).collect();
    assert_eq!(places, [(0, Some(480)), (480, Some(960))]);
    let words: String = told.iter().map(|one| one.words.as_str()).collect();
    assert_eq!(words, text);
    assert_eq!(told[1].at as usize, told[0].words.chars().count());
    assert!(talk.saying("say-1").is_empty(), "nothing is told twice");
}

/// A feeling is told to the voice with every sentence, as each is made into sound by itself: from its mark up to the next
/// one, in the middle of a sentence too, whatever else a phrase is said like. Calm is told by nothing.
#[test]
fn a_feeling_is_in_every_sentence_up_to_the_next() {
    let feels = |id: &str, at: u32, voice: Option<&str>| WordMark {
        holds: true,
        ..mark(id, at, voice)
    };
    let words = "Oh no. I am sorry. Come here. Shall I tell you a joke? It is late.";
    let place = |of: &str| u32::try_from(words.find(of).unwrap()).unwrap();
    let marks = vec![
        feels("f1", 0, Some("softly, sadly")),
        mark("m1", place("Come"), Some("whispers")),
        feels("f2", place("tell"), Some("playfully")),
        feels("f3", place("It is"), None),
    ];
    let said = |marks: Vec<WordMark>| {
        let mut scene = Scene::new();
        scene
            .talk
            .take(TalkPiece {
                marks,
                ..piece(1, words, WHOLE)
            })
            .unwrap();
        scene.sound();
        scene.all.concat()
    };
    assert_eq!(
        said(marks),
        "[softly, sadly] Oh no. [softly, sadly] I am sorry. [softly, sadly] [whispers] Come here. \
         [softly, sadly] Shall I [playfully] tell you a joke? It is late."
    );
    assert_eq!(said(Vec::new()), words);
}

/// A ring sounds before the words: what is said once more is the sentence, and not the ring.
#[test]
fn a_ring_is_not_said_once_more() {
    let mut talk = Talk::new("t");
    talk.part(String::new());
    talk.part("The tea is ready. ".to_owned());
    talk.part("Mind the cup.".to_owned());
    (talk.asked, talk.written) = (3, Some(true));
    for nth in 0..3 {
        talk.sound(nth, &[nth as i16 + 1; 4_800]);
        talk.sounded(nth);
    }
    let mut heard = Vec::new();
    let mut plays = |talk: &mut Talk, to: u64| {
        while talk.way.sent < to
            && let Some(block) = talk.way.due()
        {
            let samples = block.samples.chunks_exact(2);
            heard.extend(samples.map(|s| i16::from_le_bytes([s[0], s[1]])));
            talk.way.taken(block);
            let sent = talk.way.sent;
            talk.played(&SpeakerPlayed {
                of: Some("t".to_owned()),
                from: 0,
                to: sent,
                start_us: 0,
                end_us: 1,
                level: 0.0,
                coming: Vec::new(),
                ended: None,
            });
        }
    };
    plays(&mut talk, 7_200);
    talk.once_more();
    plays(&mut talk, u64::MAX);
    let count = |of: i16| heard.iter().filter(|v| **v == of).count();
    assert_eq!((count(1), count(2), count(3)), (4_800, 7_200, 4_800));
}

/// The first four words go at once. The fifth is held for a sentence's end, until its writer says that these are whole: it is asked
/// for then, and heard behind the four with nothing between them, while the writer looks something up.
#[test]
fn the_fifth_word_is_said_while_its_writer_looks() {
    let mut scene = Scene::new();
    scene
        .talk
        .take(piece(1, "Let me check the weather", None))
        .unwrap();
    scene.talk.take(piece(2, " ", None)).unwrap();
    scene.sound();
    (0..400).for_each(|_| scene.step());
    assert_eq!(
        (scene.heard(), scene.all.clone()),
        (vec![1], vec!["Let me check the ".to_owned()]),
        "held"
    );
    let whole = TalkPiece {
        whole_so_far: true,
        ..piece(3, "", None)
    };
    scene.talk.take(whole).unwrap();
    scene.sound();
    (0..400).for_each(|_| scene.step());
    assert_eq!(
        (scene.heard(), scene.all.clone()),
        (
            vec![1, 2],
            vec!["Let me check the ".to_owned(), "weather ".to_owned()]
        )
    );
}

/// Somebody speaks into a sentence whose sound broke off (Rebrand, 30 Dec, #13196). It isn't begun once more, also where its first
/// words were a part of their own: it would break off at the same place. Interrupted before that part, it is, as any sentence.
#[test]
fn a_sentence_whose_sound_broke_off_is_not_begun_once_more() {
    for (first, stands, heard) in [
        ("Here is the blue ", 14_400, 9_600 + 24_000),
        ("Here it is. ", 14_400, 9_600 + 24_000),
        ("Here is the blue ", 4_800, 4_800 + 9_600 + 24_000),
    ] {
        let mut talk = Talk::new("t");
        talk.part(first.to_owned());
        talk.part("notebook you wanted.".to_owned());
        (talk.asked, talk.written) = (2, Some(true));
        talk.sound(0, &[1; 9_600]);
        talk.sounded(0);
        talk.sound(1, &[2; 24_000]);
        talk.lost(1);
        let mut all = 0;
        let mut plays = |talk: &mut Talk, to: u64| {
            while talk.way.sent < to
                && let Some(block) = talk.way.due()
            {
                all += block.samples.len() / 2;
                talk.way.taken(block);
                let sent = talk.way.sent;
                talk.played(&SpeakerPlayed {
                    of: Some("t".to_owned()),
                    from: 0,
                    to: sent,
                    start_us: 0,
                    end_us: 1,
                    level: 0.3,
                    coming: Vec::new(),
                    ended: None,
                });
            }
        };
        plays(&mut talk, stands);
        talk.once_more();
        plays(&mut talk, u64::MAX);
        assert_eq!(all, heard, "{first}, {stands}");
    }
}
