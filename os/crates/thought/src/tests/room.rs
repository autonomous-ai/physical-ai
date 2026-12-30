//! What it wished to say and found no room for goes out with the room, once, and no thought begins for it: 45 of the 119 thoughts of an hour that the
//! end of something of its own had begun came of a remark let go as others were talking (30 December, #13196).
use super::*;

/// What came of a remark that was refused at 6 s, looked at ten times a second for the `script`: (how many seconds, whether somebody speaks). `pai-mind` finds no
/// room for it, a second after it was asked, until `room_from` s. The seconds from 6 s on at which it was asked, and how many thoughts began.
async fn asks(script: &[(u64, bool)], room_from: u64) -> (Vec<u64>, usize) {
    asks_seen(script, room_from, 0).await
}

/// The same where the eyes see them on the phone until `call_until` s.
async fn asks_seen(script: &[(u64, bool)], room_from: u64, call_until: u64) -> (Vec<u64>, usize) {
    let mut turns = vec![Turn::says(&[WONDERS])];
    turns.extend((0..60).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_for_what_it_waits_for();
    stream.poll(1_000_000, &among(true), Fresh::default());
    until_said(&mut stream, 2_000_000, &among(true)).await;
    stream.poll(6_000_000, &among(script[0].1), no_room("1-0"));
    // Whether it is still so is asked as there is room, and is no thought.
    let thought = || {
        let asked = model.asked().into_iter();
        asked
            .filter(|one| !one.words.starts_with("What came to your mind to say"))
            .count()
    };
    let thoughts = thought();
    let speaks = script
        .iter()
        .flat_map(|(s, speaks)| std::iter::repeat_n(*speaks, 10 * *s as usize));
    let (mut at, mut refused_at) = (Vec::new(), None);
    for (tenth, speaks) in speaks.enumerate() {
        let tenth = tenth as u64 + 1;
        let fresh = match refused_at.take_if(|at| tenth >= *at) {
            Some(_) => no_room(&format!("1-0-again-{}", at.len())),
            None => Fresh::default(),
        };
        let view = View {
            on_a_call: tenth < 10 * call_until,
            ..among(speaks)
        };
        let out = stream.poll(6_000_000 + tenth * 100_000, &view, fresh);
        if !said(&out).is_empty() {
            at.push(tenth / 10);
            refused_at = (tenth < 10 * room_from).then_some(tenth + 10);
        }
        tokio::time::sleep(Duration::from_micros(200)).await;
    }
    (at, thought() - thoughts)
}

/// Two take turns for two minutes, with so many seconds between their sentences, and stop. No gap of theirs is room: it's asked for once, behind them.
#[tokio::test]
async fn a_gap_between_two_sentences_is_no_room() {
    for gap_s in [1, 3, 6] {
        let turns = 120 / (3 + gap_s);
        let mut script = [(3, true), (gap_s, false)].repeat(turns as usize);
        script.push((60, false));
        let over = turns * (3 + gap_s) - gap_s;
        let (at, thoughts) = asks(&script, over).await;
        assert_eq!((at.len(), thoughts), (1, 0), "{gap_s}: {at:?}");
        assert!(at[0].abs_diff(over + 10) <= 1, "{gap_s}: {at:?}");
    }
}

/// On the phone they say something, listen for so long, and say goodbye. While they listen it's asked for ever more seldom, and behind the call it's said as soon as after
/// any other talk, however long they had listened.
#[tokio::test]
async fn behind_a_call_it_is_said_however_long_they_had_listened() {
    for (listens_s, meanwhile) in [(5, 0), (40, 2), (180, 4)] {
        let goodbye = 5 + listens_s + 3;
        let script = [(5, true), (listens_s, false), (3, true), (60, false)];
        let (at, thoughts) = asks(&script, goodbye).await;
        assert_eq!(
            (at.len(), thoughts),
            (1 + meanwhile, 0),
            "{listens_s}: {at:?}"
        );
        assert!(
            at.last().unwrap().abs_diff(goodbye + 10) <= 1,
            "{listens_s}: {at:?}"
        );
    }
}

/// The eyes see that they are on the phone: what the call had no room for isn't asked for while it goes on, however quiet they are, and once behind it (`door-phone`).
#[tokio::test]
async fn while_the_eyes_see_a_call_nothing_is_asked_for() {
    for listens_s in [40, 180] {
        let goodbye = 5 + listens_s + 3;
        let script = [(5, true), (listens_s, false), (3, true), (60, false)];
        let (at, thoughts) = asks_seen(&script, goodbye, goodbye + 2).await;
        assert_eq!((at.len(), thoughts), (1, 0), "{listens_s}: {at:?}");
        assert!(at[0].abs_diff(goodbye + 12) <= 1, "{listens_s}: {at:?}");
    }
}

/// It was refused just as they had said their last word: the same silence, once they have rested, is where it goes out.
#[tokio::test]
async fn refused_at_their_last_word_it_goes_out_once_they_have_rested() {
    let (at, thoughts) = asks(&[(300, false)], 0).await;
    assert_eq!((at.len(), thoughts), (1, 0), "{at:?}");
    assert!(at[0] <= 10, "{at:?}");
}

/// They have said their last word, and `pai-mind` still says that others are talking when it is asked at 10 s: it's asked again in the same silence, and not only
/// once somebody speaks.
#[tokio::test]
async fn refused_behind_their_last_word_it_is_asked_for_again() {
    let (at, thoughts) = asks(&[(300, false)], 15).await;
    assert_eq!((at.len(), thoughts), (2, 0), "{at:?}");
    assert!(at[0] < 15 && (15..=25).contains(&at[1]), "{at:?}");
}
